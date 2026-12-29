# Operating Portweir

[Overview](../README.md) · [Configuration](#rule-selection) · [Rollback](#rollback) · [Checks](../TESTING.md)

## Install on a systemd host

Use a recent Linux distribution with nftables, Python 3.10+ and systemd.
The installer reserves the system user and group `portweir`. It preserves
existing configuration and leaves services stopped on first installation.

```sh
cargo build --locked --release
sudo sh deploy/install.sh
```

Review `/etc/portweir/host.toml` before starting. The default profile includes
fallback rules for other ports, including SSH. Put your exact administrative
address in `trusted` at the top of the file. Keep an out-of-band console
available. The trusted list only bypasses Portweir's nftables chain.

```sh
sudo /usr/local/bin/portweir check /etc/portweir/host.toml
sudo systemctl enable --now portweir portweir-collect portweir-panel
sudo /usr/local/bin/portweir status
```

The default is observation. After tuning, set `FLAGS=--enforce` in
`/etc/portweir/mode` and run `sudo systemctl reload portweir`. Set `FLAGS=`
and reload to resume observation.

## Rollback

To stop the host layer and monitoring,
run `sudo systemctl disable --now portweir-panel portweir-collect portweir`.
Stop the optional alerts, XDP process and NGINX configuration separately.
Reload after an external firewall manager clears the table.

## Local dashboard

Open http://127.0.0.1:9187 on the host or use
`ssh -N -L 9187:127.0.0.1:9187 user@server`. All local users can read
the dashboard. Keep it off public interfaces. The panel runs without
firewall capabilities. The sampler reads nftables every five seconds,
keeping one day in SQLite. The chart and API show the last 180 samples.

Select a port to inspect its history and the reasons for exceeding limits.
Switch between 5 and 15 minutes. Move the pointer across the bars to read
the packet rates at a given UTC time. Blue represents traffic within budget
and red marks excess traffic. Their sum is the matched rate. The chart
tracks nftables only. Pausing the display leaves the rules and sampler running.

Limit history groups consecutive samples with new excess packets on the same
rule. Timestamps are UTC and represent sampling boundaries. Gaps, counter resets
and mode changes break the series. A recorded excess alone does not establish
an attack. The peak is the highest interval average in packets per second.
Export CSV downloads the filtered intervals locally, including their mode and
actual drops. Only complete intervals in the selected window are included.

Filter the table by protocol or search by port. Each miniature chart has
its own scale. The table counts and the limit breakdown cover the period
since the last apply, regardless of the time window. The percentage column
shows the fraction of matched packets over budget for that row.

- `GET /api/status` gives the latest sample. An offline sampler yields HTTP 503.
- `GET /api/history` gives the chart data.
- `GET /healthz` returns HTTP 200 for a current sample or 503 if unavailable.
- `GET /metrics` exposes counters for local Prometheus.
- Administration uses the CLI and systemd. The HTTP API is read-only.

In observe mode, excess packets still pass this layer. In enforce mode they
are dropped. Matched counts include tracked SYNs, selected UDP, echo and
address-list matches. XDP and NGINX have separate counters. Rates are
computed from two consecutive samples of the same table. A dash in the panel
or JSON null indicates a missing measurement, including after a reload.

For optional Discord alerts, store a webhook URL in a root-only file
`/etc/portweir/discord` with mode 0600. Start `portweir-alerts.service`
only if you want to send mode and aggregate excess rate to Discord.
The default threshold is 100 packets/s, with a five-minute cooldown.

To ignore brief spikes, run `sudo systemctl edit portweir-alerts` and add
the following override. Restart the service after saving. This example waits
for 15 seconds at or above 100 excess packets/s. An active alert clears
when the rate falls below 60 packets/s.

```ini
[Service]
Environment=ALERT_PPS=100 ALERT_HOLD_SECONDS=15 RECOVERY_PPS=60
```

## Web and API proxy

Bind the application to 127.0.0.1:8080. Adapt the hostname, upstream,
certificate paths, login routes and body size in [the NGINX template](../nginx/portweir.conf).
Load it once under `http {}`, replacing conflicting virtual hosts.
Run `sudo nginx -t` before reloading. The template enforces immediately,
independently of nftables. For observation add `limit_req_dry_run on;`
and `limit_conn_dry_run on;` inside the TLS server block.
It assumes direct clients. Behind a CDN, configure real IP handling only
for verified proxy ranges and restrict origin access at the provider.
See [NGINX request limits](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html).

## XDP

Build from source with Clang, make, a C compiler, Linux headers, libbpf-dev
and libelf-dev. Use a kernel and driver supporting native XDP and BPF links.
The loader stays in the foreground. Stop it to release the link.

```sh
make -C xdp
sudo xdp/portweir-xdp xdp/filter.bpf.o eth0 observe tcp 443 15000 udp 27015 50000
```

Replace eth0 and the limits. The arguments are protocol, destination port
and packets per fixed monotonic second. Change observe to enforce to drop
excess packets. Use higher ceilings than the host rules. This stage runs
before connection tracking and NAT, includes forwarded traffic, and cannot
see nftables exceptions. It covers plain Ethernet IPv4 and IPv6 with
direct UDP or TCP headers. VLAN tags, fragments and IPv6 extension chains
pass through to later layers. Output reports cumulative excess by binding.
The BPF program is GPL-2.0-only, see [COPYING](../xdp/COPYING).
The loader uses [libbpf](https://github.com/libbpf/libbpf).

## Rule selection

`blocked` and `trusted` take exact IPv4 or IPv6 addresses. Blocked sources
match all local traffic except loopback. Specific port rules take precedence
over `all = true` fallbacks. Echo rules cover echo requests only. Use
`connections` for concurrent TCP limits per source via conntrack.
With `adaptive = true`, a second token bucket runs at roughly 80% of
the aggregate rate, with the same burst capacity. When exhausted, it
activates an extra per-source bucket at half rate and burst for ten seconds
after the last trigger. Integer half limits round up. Each dynamic address
set has a separate memory cost. Inspect the generated batch before applying.

## Standalone CLI

Use a recent Linux host with nftables at `/usr/sbin/nft`, support for
dynamic sets and permission to administer the network
namespace. The example covers TCP ports 80 and 443 on **all** interfaces
except `lo`. Reserve the entire `inet portweir` table for this tool.
Applying a profile replaces that table and resets its counters and limits.
The standalone render command emits a create-only batch. The CLI will only
replace or remove a table containing the empty `managed_by_portweir` chain.
If upgrading from an earlier build, inspect the existing table and use the
old binary to remove it only after confirming that Portweir created it.

Build with stable Rust.

```sh
cargo build --release --locked
sudo install -m 0755 target/release/portweir /usr/local/bin/portweir
```

```sh
cp examples/web.toml host.toml
portweir render host.toml
sudo /usr/local/bin/portweir check host.toml
sudo /usr/local/bin/portweir apply host.toml
sudo /usr/local/bin/portweir status
```

Observe during normal peak traffic. Read counter comments by name.
`bandwidth` counts packets above the UDP byte budget. `total` tracks excess shared traffic, `ip` and `ip6` track excess per source,
`pressure_*` records adaptive limits, and `connections_*` counts connection
limit matches. The final `within` counter counts the remainder.
Observe mode returns all of them to the normal firewall path.

Edit the profile to match your services. Keep management ports out of the
profile and have console access before enforcing. To enable drops, run

```sh
sudo /usr/local/bin/portweir apply host.toml --enforce
```

To stop dropping while retaining visibility, reapply without `--enforce`.
To remove the entire Portweir table, run

```sh
sudo /usr/local/bin/portweir remove
```

Direct CLI changes are runtime-only. A reboot or firewall reload may clear them.
The CLI checks the batch with `nft -c` before submitting it in one transaction.

## Budgeting

Each `[[service]]` selects one protocol with a port or `all = true`. Combine entries
in one file for up to 64 bindings. See [web](../examples/web.toml) and
[game](../examples/game.toml) for illustrative values.

| Field | Unit | Scope |
| --- | --- | --- |
| per_ip | packets per second | one source address |
| burst | packets | source bucket capacity |
| total | packets per second | all addresses, IPv4 and IPv6 combined |
| total_burst | packets | shared bucket capacity |

TCP counts initial SYNs including retries. UDP counts every incoming datagram
on that port, including replies. A shared NAT or proxy can represent many
clients. The shared bucket runs first, so even packets later dropped by a
source limit consume shared capacity. One busy source can crowd out others.
Each service has space for 16,384 addresses per family with a 30-second idle
timeout. If a set fills, new sources can miss per-address enforcement.
The shared cap remains in effect.

For UDP, set `bandwidth = { bytes_per_second = 12000000, burst_bytes = 3000000 }` inside a service. Both numbers are positive bytes in decimal notation. The byte limiter runs after the shared packet budget and before source tracking. It applies to that binding across both IP families. Start in observe mode and compare the `bandwidth` counter with your actual workload. Size the aggregate for the host and reserve capacity for administration.

## Scope

The nftables input hook covers local sockets after connection tracking. Forwarded
container traffic, HTTP requests inside established connections and upstream
link saturation are outside this hook's scope. Keep your existing access rules.
Arrange upstream filtering with your provider for volumetric attacks.
