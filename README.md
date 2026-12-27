# Portweir

**Per-service traffic limits for Linux.** Use one TOML file to set packet, byte and connection budgets for game servers, websites and APIs. Portweir installs the rules in nftables, where they keep running after the CLI exits.

[Installation](docs/operations.md#install-on-a-systemd-host) · [Profiles](examples/all.toml) · [Dashboard](docs/operations.md#local-dashboard) · [Test results](TESTING.md)

![Portweir packet monitor with a timeline and per-service limit breakdown](docs/dashboard.png)

*Offline preview with sample data · [Mobile view](docs/mobile.png)*

Open [monitor/index.html](monitor/index.html) from a local checkout. Select **UDP 27015** to isolate its history, then point at a red bar to read the excess packet rate. The installed dashboard uses only host counters.

## Choose a layer

| Layer | Controls | Configuration |
| --- | --- | --- |
| Linux input | TCP SYN rate, concurrent TCP connections, UDP packets and bytes, ICMP echo | [Host](examples/host.toml) · [All services](examples/all.toml) |
| Game ports | Separate budgets for Minecraft Java and Bedrock, FiveM and CS2 | [Game profiles](examples/games.toml) |
| HTTP and HTTPS | Request limits, concurrency, timeouts and body size | [NGINX template](nginx/portweir.conf) |
| Network interface | Early per-port TCP SYN and UDP limits before connection tracking | [Optional XDP filter](docs/operations.md#xdp) |

The host layer defaults to **observe**. NGINX and XDP are separate deployments. The host profile does not configure either of them.

## Start with a dry run

Use stable Rust on Linux. Rendering needs no elevated privileges. Checking the kernel transaction requires nftables and network administration privileges.

```sh
cargo build --release --locked
./target/release/portweir render examples/all.toml
sudo ./target/release/portweir check examples/all.toml
```

Neither command installs rules. To run the dashboard and preserve the profile across reboots, follow the [systemd guide](docs/operations.md#install-on-a-systemd-host). For temporary rules see [Standalone CLI](docs/operations.md#standalone-cli).

## A UDP service

```toml
[[service]]
protocol = "udp"
port = 27015
per_ip = 300
burst = 600
total = 25000
total_burst = 50000
bandwidth = { bytes_per_second = 16000000, burst_bytes = 4000000 }
adaptive = true
```

The example budgets 300 packets per second per address and 25,000 across all clients. The byte limit is independent of packet count. Under sustained pressure, the adaptive rule temporarily tightens the per-address budget. [How the limits interact](docs/operations.md#rule-selection)

## Before enforcing

1. Measure normal peaks, including players behind shared NAT and clients behind proxies.
2. Keep console access available. Review SSH access and the exact addresses in `trusted`.
3. Check over-limit counters during normal traffic. Tune each service before enabling drops.
4. Keep upstream filtering available. A saturated provider link requires mitigation before the traffic reaches the host.

Game profiles operate on ports. They do not authenticate players or inspect game messages. The host input chain covers local sockets. Check forwarding and NAT separately when using containers. [Scope and limitations](docs/operations.md#scope)

## Development

Run `cargo test --locked` and `python3 -m unittest discover -s tests`. The [Linux integration suite](TESTING.md#verification) uses disposable network namespaces. No external target is needed.

[Apache 2.0](LICENSE) for the application. The [BPF program](xdp/filter.bpf.c) is licensed under [GPL-2.0-only](xdp/COPYING).
