# Portweir

Traffic limits for Linux servers running games, websites and APIs. Rust compiles
a TOML profile into a single nftables transaction. The firewall continues
working when the CLI exits. The optional XDP filter and NGINX proxy have
their own policies and lifecycles.

| Layer | What it measures | Where to configure it |
| --- | --- | --- |
| Host | TCP SYN, UDP, ICMP echo, concurrent TCP connections | [Combined profile](examples/all.toml) |
| Games | Port budgets for Minecraft Java/Bedrock, FiveM and CS2 | [Game profiles](examples/games.toml) |
| HTTP | Requests, concurrency, body size and timeouts | [NGINX](nginx/portweir.conf) |
| NIC | Early aggregate TCP SYN and UDP caps | [XDP](#xdp) |
| Monitoring | nftables counters, rates and history | [Local dashboard](#local-dashboard) |

The numbers in the examples are starting points. Measure peak usage and
shared-IP traffic before enabling drops. Port limits do not validate game
protocols or distinguish legitimate players from bots.

## Install on a systemd host

Use a recent Linux distribution with nftables, Python 3.10+ and systemd.
The installer reserves the system user and group `portweir`. It preserves
existing configuration and leaves services stopped on first installation.

```sh
# From the Linux binary archive
sudo sh deploy/install.sh ./portweir

# Or build from the repository with current stable Rust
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
and reload to resume observation. To stop the host layer and monitoring,
run `sudo systemctl disable --now portweir-panel portweir-collect portweir`.
Stop the optional alerts, XDP process and NGINX configuration separately.
Reload after an external firewall manager clears the table.

## Local dashboard

Open http://127.0.0.1:9187 on the host or use
`ssh -N -L 9187:127.0.0.1:9187 user@server`. All local users can read
the dashboard. Keep it off public interfaces. The panel runs without
firewall capabilities. The sampler reads nftables every five seconds,
keeping one day in SQLite. The chart and API show the last 180 samples.

- `GET /api/status` gives the latest sample. An offline sampler yields HTTP 503.
- `GET /api/history` gives the chart data.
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

## Web and API proxy

Bind the application to 127.0.0.1:8080. Adapt the hostname, upstream,
certificate paths, login routes and body size in [the NGINX template](nginx/portweir.conf).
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
The BPF program is GPL-2.0-only, see [COPYING](xdp/COPYING).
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

## Try it in observe mode

Use a recent Linux host with nftables at `/usr/sbin/nft`, support for
dynamic sets and permission to administer the network
namespace. The example covers TCP ports 80 and 443 on **all** interfaces
except `lo`. Reserve the entire `inet portweir` table for this tool.
Applying a profile replaces that table and resets its counters and limits.
The standalone render command emits a create-only batch. The CLI will only
replace or remove a table containing the empty `managed_by_portweir` chain.
If upgrading from an earlier build, inspect the existing table and use the
old binary to remove it only after confirming that Portweir created it.

Build with stable Rust, or skip the build and use the Linux x86_64 archive.

```sh
cargo build --release --locked
sudo install -m 0755 target/release/portweir /usr/local/bin/portweir
```

From the binary archive, run `sudo install -m 0755 ./portweir /usr/local/bin/portweir` instead.

```sh
cp examples/web.toml host.toml
portweir render host.toml
sudo /usr/local/bin/portweir check host.toml
sudo /usr/local/bin/portweir apply host.toml
sudo /usr/local/bin/portweir status
```

Observe during normal peak traffic. Read counter comments by name.
`total` tracks excess shared traffic, `ip` and `ip6` track excess per source,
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
in one file for up to 64 bindings. See [web](examples/web.toml) and
[game](examples/game.toml) for illustrative values.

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

## Scope

The nftables input hook covers local sockets after connection tracking. Forwarded
container traffic, HTTP requests inside established connections and upstream
link saturation are outside this hook's scope. Keep your existing access rules.
Arrange upstream filtering with your provider for volumetric attacks.

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 -m unittest discover -s tests
sudo sh tests/netns.sh
```

The last command needs Linux, iproute2, util-linux, Python 3 and nftables.
It creates a temporary network namespace and renames its loopback interface
to exercise the input hook. It checks TCP, dual-stack UDP, both modes,
replacement and cleanup. These are functional tests. No throughput benchmark
has been published.


Additional isolated tests use `sudo sh tests/host.sh` (iputils-ping),
`sudo sh tests/profiles.sh`,
`sudo sh tests/panel.sh`, `sudo sh tests/http.sh` (NGINX, OpenSSL and curl),
and `sudo sh tests/xdp.sh` (after building XDP, with veth support).
See [verification notes](TESTING.md) for measurements and limitations.

[Apache-2.0](LICENSE) except where indicated · [nftables reference](https://netfilter.org/projects/nftables/manpage.html)
