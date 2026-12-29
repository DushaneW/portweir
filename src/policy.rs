use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::net::IpAddr;
use std::num::NonZeroU32;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    #[serde(default)]
    trusted: BTreeSet<IpAddr>,
    #[serde(default)]
    blocked: BTreeSet<IpAddr>,
    service: Vec<Service>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    protocol: Protocol,
    port: Option<u16>,
    #[serde(default)]
    all: bool,
    per_ip: u32,
    burst: u32,
    total: u32,
    total_burst: u32,
    #[serde(default)]
    adaptive: bool,
    connections: Option<u32>,
    bandwidth: Option<Bandwidth>,
    bandwidth_per_ip: Option<Bandwidth>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bandwidth {
    bytes_per_second: NonZeroU32,
    burst_bytes: NonZeroU32,
}

#[derive(Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Protocol {
    Tcp,
    Udp,
    Echo,
}

// Both deletions must succeed in the same transaction. An unmarked table survives.
pub const REMOVE: &str =
    "delete chain inet portweir managed_by_portweir\ndelete table inet portweir\n";
const FAMILIES: [(&str, &str); 2] = [("ip", "ipv4_addr"), ("ip6", "ipv6_addr")];

impl Service {
    fn binding(&self) -> Result<(String, String), String> {
        if self.all == self.port.is_some() || self.port == Some(0) {
            return Err("select one nonzero port or all = true".into());
        }
        let proto = match self.protocol {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
            Protocol::Echo if self.all => "echo",
            Protocol::Echo => return Err("echo requires all = true".into()),
        };
        let (id, mut selector) = match self.port {
            Some(port) => (format!("{proto}_{port}"), format!("{proto} dport {port}")),
            None => (format!("{proto}_all"), format!("meta l4proto {proto}")),
        };
        if self.per_ip == 0
            || self.burst == 0
            || self.total < self.per_ip
            || self.total_burst < self.burst
        {
            return Err(format!(
                "{id}: use positive values and totals >= per-IP limits"
            ));
        }
        if self.connections.is_some()
            && (self.protocol != Protocol::Tcp || self.connections == Some(0))
        {
            return Err(format!(
                "{id}: connections requires TCP and a positive limit"
            ));
        }
        if self.protocol == Protocol::Tcp {
            selector.push_str(" tcp flags & (fin | syn | rst | ack) == syn");
        }
        if (self.bandwidth.is_some() || self.bandwidth_per_ip.is_some())
            && self.protocol != Protocol::Udp
        {
            return Err(format!("{id}: bandwidth is supported only for UDP"));
        }
        Ok((id, selector))
    }

    fn chain(&self, id: &str, verdict: &str) -> String {
        let mut sets = String::new();
        let mut rules = format!("  chain {id} {{\n");
        if self.adaptive {
            writeln!(
                sets,
                "  set {id}_busy {{ type inet_proto; flags dynamic,timeout; timeout 10s; size 4; }}"
            )
            .unwrap();
            let threshold = self.total - self.total / 5;
            writeln!(
                rules,
                "    limit rate over {threshold}/second burst {} packets \
                 update @{id}_busy {{ meta l4proto }}",
                self.total_burst
            )
            .unwrap();
        }
        writeln!(
            rules,
            "    limit rate over {}/second burst {} packets counter {verdict} comment \"total\"",
            self.total, self.total_burst
        )
        .unwrap();

        if let Some(budget) = &self.bandwidth {
            writeln!(
                rules,
                "    limit rate over {} bytes/second burst {} bytes \
                 counter {verdict} comment \"bandwidth\"",
                budget.bytes_per_second, budget.burst_bytes
            )
            .unwrap();
        }

        for (family, kind) in FAMILIES {
            if let Some(budget) = &self.bandwidth_per_ip {
                let name = format!("{id}_{family}_bytes");
                meter(&mut sets, &name, kind);
                writeln!(
                    rules,
                    "    update @{name} {{ {family} saddr limit rate over {} bytes/second \
                     burst {} bytes }} counter {verdict} comment \"source_bytes_{family}\"",
                    budget.bytes_per_second, budget.burst_bytes
                )
                .unwrap();
            }
            if let Some(max) = self.connections {
                writeln!(
                    sets,
                    "  set {id}_{family}_conn {{ type {kind}; flags dynamic; size 16384; }}"
                )
                .unwrap();
                writeln!(
                    rules,
                    "    add @{id}_{family}_conn {{ {family} saddr ct count over {max} }} \
                     counter {verdict} comment \"connections_{family}\""
                )
                .unwrap();
            }
            if self.adaptive {
                let name = format!("{id}_{family}_tight");
                meter(&mut sets, &name, kind);
                let rate = self.per_ip.div_ceil(2);
                let burst = self.burst.div_ceil(2);
                writeln!(
                    rules,
                    "    meta l4proto @{id}_busy update @{name} {{ {family} saddr \
                     limit rate over {rate}/second burst {burst} packets }} \
                     counter {verdict} comment \"pressure_{family}\""
                )
                .unwrap();
            }
            meter(&mut sets, &format!("{id}_{family}"), kind);
            writeln!(
                rules,
                "    update @{id}_{family} {{ {family} saddr limit rate over {}/second \
                 burst {} packets }} counter {verdict} comment \"{family}\"",
                self.per_ip, self.burst
            )
            .unwrap();
        }
        rules.push_str("    counter return comment \"within\"\n  }\n");
        sets + &rules
    }
}

fn meter(sets: &mut String, name: &str, kind: &str) {
    writeln!(
        sets,
        "  set {name} {{ type {kind}; flags dynamic,timeout; timeout 30s; size 16384; }}"
    )
    .unwrap();
}

fn parse(config: &str) -> Result<Policy, String> {
    let mut policy: Policy = toml::from_str(config).map_err(|e| e.to_string())?;
    if !(1..=64).contains(&policy.service.len()) {
        return Err("configure between 1 and 64 services".into());
    }
    if !policy.trusted.is_disjoint(&policy.blocked) {
        return Err("an address cannot be both trusted and blocked".into());
    }
    // A goto ends dispatch, so specific ports must precede fallback rules.
    policy.service.sort_by_key(|s| s.all);
    let mut seen = BTreeSet::new();
    for service in &policy.service {
        let (id, _) = service.binding()?;
        if !seen.insert(id.clone()) {
            return Err(format!("duplicate service {id}"));
        }
    }
    Ok(policy)
}

fn budgets(policy: &Policy) -> Result<BTreeMap<String, String>, String> {
    let mut result = BTreeMap::new();
    for service in &policy.service {
        let (id, _) = service.binding()?;
        let mut line = format!(
            "ip={}/{} total={}/{} adaptive={}",
            service.per_ip, service.burst, service.total, service.total_burst, service.adaptive
        );
        if let Some(max) = service.connections {
            write!(line, " connections={max}").unwrap();
        }
        if let Some(b) = &service.bandwidth {
            write!(line, " bytes={}/{}", b.bytes_per_second, b.burst_bytes).unwrap();
        }
        if let Some(b) = &service.bandwidth_per_ip {
            write!(
                line,
                " bytes_per_ip={}/{}",
                b.bytes_per_second, b.burst_bytes
            )
            .unwrap();
        }
        result.insert(id, line);
    }
    Ok(result)
}

pub fn lookup(config: &str, protocol: &str, port: u16) -> Result<String, String> {
    let proto = match protocol {
        "tcp" => Protocol::Tcp,
        "udp" => Protocol::Udp,
        _ => return Err("select tcp or udp".into()),
    };
    if port == 0 {
        return Err("port must be 1..65535".into());
    }
    let policy = parse(config)?;
    let matched = policy
        .service
        .iter()
        .find(|s| s.protocol == proto && (s.all || s.port == Some(port)));
    let Some(service) = matched else {
        return Ok(format!("{protocol}/{port}: no matching service"));
    };
    let (id, _) = service.binding()?;
    let kind = if service.all { "fallback" } else { "explicit" };
    Ok(format!(
        "{protocol}/{port}: {id} ({kind}) {}",
        budgets(&policy)?[&id]
    ))
}

pub fn diff(old: &str, new: &str) -> Result<String, String> {
    let old = parse(old).map_err(|e| format!("old profile: {e}"))?;
    let new = parse(new).map_err(|e| format!("new profile: {e}"))?;
    let mut output = String::new();
    for (name, a, b) in [
        ("trusted", &old.trusted, &new.trusted),
        ("blocked", &old.blocked, &new.blocked),
    ] {
        if a != b {
            writeln!(
                output,
                "{name}: +{} -{}",
                b.difference(a).count(),
                a.difference(b).count()
            )
            .unwrap();
        }
    }
    let before = budgets(&old)?;
    let after = budgets(&new)?;
    for id in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
        if before.get(id) == after.get(id) {
            continue;
        }
        if let Some(value) = before.get(id) {
            writeln!(output, "- {id} {value}").unwrap();
        }
        if let Some(value) = after.get(id) {
            writeln!(output, "+ {id} {value}").unwrap();
        }
    }
    if output.is_empty() {
        output.push_str("No policy changes\n");
    }
    Ok(output)
}

pub fn validate(config: &str) -> Result<usize, String> {
    Ok(parse(config)?.service.len())
}

pub fn summary(config: &str) -> Result<String, String> {
    let policy = parse(config)?;
    let mut output = format!(
        "Rules: {} | Trusted: {} | Blocked: {}\n\n",
        policy.service.len(),
        policy.trusted.len(),
        policy.blocked.len()
    );
    output.push_str("RULE          IP PPS    IP BURST    TOTAL PPS    TOTAL BURST    OPTIONS\n");
    for service in &policy.service {
        let (id, _) = service.binding()?;
        let mut options = Vec::new();
        if let Some(b) = &service.bandwidth_per_ip {
            options.push(format!(
                "{} B/s per IP + {} B burst",
                b.bytes_per_second, b.burst_bytes
            ));
        }
        if service.adaptive {
            options.push("adaptive".to_owned());
        }
        if let Some(max) = service.connections {
            options.push(format!("{max} connections/IP"));
        }
        if let Some(b) = &service.bandwidth {
            options.push(format!(
                "{} B/s + {} B burst",
                b.bytes_per_second, b.burst_bytes
            ));
        }
        writeln!(
            output,
            "{id:<12}{:>8}{:>12}{:>13}{:>15}    {}",
            service.per_ip,
            service.burst,
            service.total,
            service.total_burst,
            if options.is_empty() {
                "-".to_owned()
            } else {
                options.join(", ")
            }
        )
        .unwrap();
    }
    if policy
        .service
        .iter()
        .any(|s| s.all && s.protocol != Protocol::Echo)
    {
        output.push_str("\nFallback rules also cover unlisted ports. Check management access.\n");
    }
    if policy.service.iter().any(|s| s.protocol == Protocol::Tcp) {
        output.push_str("\nTCP rates count initial SYN packets, including retries.\n");
    }
    Ok(output)
}

pub fn render(config: &str, enforce: bool) -> Result<String, String> {
    let policy = parse(config)?;
    let verdict = if enforce { "drop" } else { "return" };
    let mut rules = String::from(
        "create table inet portweir\ntable inet portweir {\n  chain managed_by_portweir {}\n",
    );
    let mut input = String::from(
        "  chain ingress_local {\n    type filter hook input priority -10; policy accept;\n    iifname \"lo\" return\n",
    );
    for (list, action, label) in [
        (&policy.trusted, "return", "trusted"),
        (&policy.blocked, verdict, "blocked"),
    ] {
        for (family, _) in FAMILIES {
            let addresses = list
                .iter()
                .filter(|a| a.is_ipv4() == (family == "ip"))
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            if !addresses.is_empty() {
                writeln!(
                    input,
                    "    {family} saddr {{ {} }} counter {action} comment \"{label}\"",
                    addresses.join(", ")
                )
                .unwrap();
            }
        }
    }

    for s in policy.service {
        let (id, selector) = s.binding()?;
        if s.protocol == Protocol::Echo {
            writeln!(
                input,
                "    icmp type echo-request goto {id}\n    icmpv6 type echo-request goto {id}"
            )
            .unwrap();
        } else {
            writeln!(input, "    {selector} goto {id}").unwrap();
        }
        rules.push_str(&s.chain(&id, verdict));
    }
    Ok(rules + &input + "  }\n}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = include_str!("../examples/game.toml");

    #[test]
    fn source_byte_budget_is_udp_only_and_independent() {
        let config =
            format!("{GAME}\nbandwidth_per_ip = {{ bytes_per_second = 4096, burst_bytes = 2048 }}");
        let rules = render(&config, true).unwrap();
        assert!(rules.contains("source_bytes_ip6"));
        assert!(rules.contains("source_bytes_ip\""));
        assert!(
            diff(GAME, &config)
                .unwrap()
                .contains("bytes_per_ip=4096/2048")
        );
        assert!(render(&config.replace("udp", "tcp"), true).is_err());
    }

    #[test]
    fn lookup_prefers_port_rules() {
        let all = include_str!("../examples/all.toml");
        assert!(lookup(all, "udp", 27015).unwrap().contains("(explicit)"));
        assert!(
            lookup(all, "tcp", 22)
                .unwrap()
                .contains("tcp_all (fallback)")
        );
        assert!(lookup(GAME, "tcp", 27015).unwrap().contains("no matching"));
        assert!(lookup(GAME, "udp", 0).is_err());
    }

    #[test]
    fn diff_ignores_comments_and_redacts_addresses() {
        assert_eq!(
            diff(GAME, &format!("# note\n{GAME}")).unwrap(),
            "No policy changes\n"
        );
        let changed = format!(
            "trusted = [\"192.0.2.1\"]\n{}",
            GAME.replace("27015", "27016")
        );
        let result = diff(GAME, &changed).unwrap();
        assert!(result.contains("trusted: +1 -0"));
        assert!(!result.contains("192.0.2.1"));
        assert!(result.contains("- udp_27015") && result.contains("+ udp_27016"));
    }

    #[test]
    fn bandwidth_requires_a_complete_positive_udp_budget() {
        let config =
            format!("{GAME}\nbandwidth = {{ bytes_per_second = 4096, burst_bytes = 2048 }}");
        assert!(
            render(&config, true)
                .unwrap()
                .contains("4096 bytes/second burst 2048 bytes")
        );
        for invalid in [
            config.replace("udp", "tcp"),
            config.replace("4096", "0"),
            config.replace("2048", "0"),
            config.replace(", burst_bytes = 2048", ""),
        ] {
            assert!(render(&invalid, true).is_err());
        }
    }

    #[test]
    fn rejects_invalid_budgets_and_ports() {
        for (from, to) in [
            ("27015", "0"),
            ("27015", "65536"),
            ("25000", "1"),
            ("50000", "1"),
            ("250", "0"),
            ("500", "0"),
        ] {
            assert!(render(&GAME.replacen(from, to, 1), false).is_err());
        }
    }

    #[test]
    fn rejects_duplicate_bindings_but_allows_shared_port() {
        assert!(render(&format!("{GAME}\n{GAME}"), false).is_err());
        let tcp = GAME.replace("udp", "tcp");
        assert!(render(&format!("{GAME}\n{tcp}"), false).is_ok());
    }

    #[test]
    fn rejects_typos_and_empty_policies() {
        for input in [
            "service = []",
            "",
            &format!("{GAME}\nallow = true"),
            &GAME.replace("udp", "udp; flush ruleset"),
        ] {
            assert!(render(input, false).is_err());
        }
    }
}
