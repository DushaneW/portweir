use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt::Write;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    service: Vec<Service>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    protocol: Protocol,
    port: u16,
    per_ip: u32,
    burst: u32,
    total: u32,
    total_burst: u32,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Protocol {
    Tcp,
    Udp,
}

pub const REMOVE: &str = "destroy table inet portweir\n";

pub fn render(config: &str, enforce: bool) -> Result<String, String> {
    let policy: Policy = toml::from_str(config).map_err(|e| e.to_string())?;
    if !(1..=64).contains(&policy.service.len()) {
        return Err("configure between 1 and 64 services".into());
    }
    let mut seen = BTreeSet::new();
    let mut rules = format!("{REMOVE}table inet portweir {{\n");
    let mut dispatch = String::new();
    let verdict = if enforce { "drop" } else { "return" };

    for s in policy.service {
        let (proto, flags) = match s.protocol {
            Protocol::Tcp => ("tcp", " tcp flags & (fin | syn | rst | ack) == syn"),
            Protocol::Udp => ("udp", ""),
        };
        let id = format!("{proto}_{}", s.port);
        if !seen.insert(id.clone()) {
            return Err(format!("duplicate service {id}"));
        }
        if s.port == 0
            || s.per_ip == 0
            || s.burst == 0
            || s.total < s.per_ip
            || s.total_burst < s.burst
        {
            return Err(format!(
                "{id}: use positive values and totals >= per-IP limits"
            ));
        }
        writeln!(dispatch, "    {proto} dport {}{flags} jump {id}", s.port).unwrap();
        for (family, kind) in [("ip", "ipv4_addr"), ("ip6", "ipv6_addr")] {
            writeln!(rules, "  set {id}_{family} {{ type {kind}; flags dynamic,timeout; timeout 30s; size 16384; }}").unwrap();
        }
        writeln!(rules, "  chain {id} {{").unwrap();
        // Bound traffic before allocating state for a previously unseen address.
        writeln!(
            rules,
            "    limit rate over {}/second burst {} packets counter {verdict} comment \"total\"",
            s.total, s.total_burst
        )
        .unwrap();
        for family in ["ip", "ip6"] {
            writeln!(rules, "    update @{id}_{family} {{ {family} saddr limit rate over {}/second burst {} packets }} counter {verdict} comment \"{family}\"", s.per_ip, s.burst).unwrap();
        }
        rules.push_str("    counter return\n  }\n");
    }
    rules.push_str("  chain ingress_local {\n    type filter hook input priority -10; policy accept;\n    iifname \"lo\" return\n");
    rules.push_str(&dispatch);
    rules.push_str("  }\n}\n");
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = include_str!("../examples/game.toml");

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
