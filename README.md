# Portweir

[Polski](README.pl.md) · [Profiles](#pick-a-profile) · [Install](#installation) · [Tune limits](#tuning) · [Enforce](#enable-enforcement) · [Rollback](#rollback) · [Test results](TESTING.md)

**Traffic limits for Linux game servers, shops and APIs.** Portweir turns a TOML file into nftables rules. The kernel keeps filtering when the CLI exits. Run it in observation mode first to see which limits your own users would hit.

![Portweir · UDP 27015, TCP 443, FiveM, Minecraft](docs/dashboard.png)

*Sample data · [Mobile screenshot](docs/mobile.png) · [Open the interactive preview locally](monitor/index.html)*

Open `monitor/index.html` in a browser after downloading the project. Select **UDP 27015** to isolate its history. Point at a red bar to see the excess packet rate. The installed dashboard uses live nftables counters.

## Pick a profile

| Workload | Example listeners | Start with | What to measure |
| --- | --- | --- | --- |
| [Shop](#storefront) | TCP 80, 443 | [web.toml](examples/web.toml) + NGINX | Checkout, login and payment callbacks |
| [Website or WordPress](#websites) | TCP 80, 443 | [web.toml](examples/web.toml) | First page load, media and uploads |
| [HTTPS API](#api) | TCP 443 | [api.toml](examples/api.toml) | Client bursts, retries and slow calls |
| [FiveM](#fivem) | TCP + UDP 30120 | [fivem.toml](examples/fivem.toml) | Joins, reconnects and a busy session |
| [CS2](#cs2) | UDP 27015 | [cs2.toml](examples/cs2.toml) | Full match and map change |
| [Minecraft Java](#minecraft) | TCP 25565 | [minecraft-java.toml](examples/minecraft-java.toml) | Logins and players sharing an IP |
| [Minecraft Bedrock](#minecraft) | UDP 19132, 19133 | [minecraft-bedrock.toml](examples/minecraft-bedrock.toml) | IPv4 and IPv6 sessions |
| [Mixed VPS](#multiple-services) | Local input | [host.toml](examples/host.toml) or [all.toml](examples/all.toml) | SSH, DNS replies and every public service |

> [!IMPORTANT]
> Match the ports to your server. These profiles set limits on traffic reaching local sockets. They do not open ports, authenticate players or replace your firewall. The example numbers are starting points, not capacity ratings. If your uplink fills, you need mitigation at the provider.

## Installation

**Requirements** — Linux with nftables at `/usr/sbin/nft`, a current stable Rust toolchain, and permission to manage the host network namespace. The service installer also needs systemd and Python 3.10+ with SQLite. Use a host where you control the firewall. The dashboard, NGINX and XDP are optional.

### 1. Check the host

Run these commands from the repository root. On Debian or Ubuntu, install any missing runtime packages with `sudo apt install nftables iproute2 python3`. Install Rust separately using [rustup](https://rustup.rs/). Build as a normal user.

```sh
sudo ss -lntup
sudo /usr/sbin/nft --version
cargo build --release --locked
```

Check the local address, port and protocol for each service. A container published through forwarding may use the forward path. Confirm that the expected counters move during a real connection before relying on a host profile.

### 2. Choose one file

This example uses FiveM. Change only the first line for another profile. Edit the copy, then inspect the generated rules and run a kernel check. These commands do not install rules.

```sh
profile=examples/fivem.toml
cp -i "$profile" host.toml
nano host.toml
./target/release/portweir summary host.toml
./target/release/portweir render host.toml
sudo ./target/release/portweir check host.toml
```

The offline summary lists rules in dispatch order, shows packet and byte budgets and flags fallback rules. It prints address counts only. Use \`check\` for kernel validation.

Before installing, validate every profile and compare your configuration with the FiveM example. The last command shows the rule for the game port. All three commands run without root and leave the firewall untouched.

```sh
./target/release/portweir validate examples/*.toml
./target/release/portweir diff examples/fivem.toml host.toml
./target/release/portweir lookup host.toml udp 30120
```

For a first install, select your profile with `sudo sh deploy/install.sh target/release/portweir host.toml`. The installer preserves an existing `/etc/portweir/host.toml`.

### 3. Start in observe mode

The following steps assume a fresh installation. The installer writes the combined example if no profile exists. Replace it with the file you checked **before starting the service**. On a working host, back up your current configuration first and use the reload procedure below.

```sh
sudo sh deploy/install.sh
sudo install -m 0640 host.toml /etc/portweir/host.toml
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode
sudo systemctl enable --now portweir portweir-collect portweir-panel
sudo /usr/local/bin/portweir status
```

Open [the dashboard](http://127.0.0.1:9187) locally. On a remote VPS, run the following command on your computer, replacing the SSH destination, and leave the terminal open. Keep port 9187 private.

```sh
ssh -N -L 9187:127.0.0.1:9187 user@server
```

**Observe** counts excess traffic. **Enforce** drops it. The host mode controls nftables only. NGINX and XDP must be configured separately. For a CLI-only setup, see [Standalone CLI](docs/operations.md#standalone-cli).

## HTTP and HTTPS

The web profile counts TCP SYN packets, including retries. One connection can carry many HTTP requests. Use [the NGINX template](nginx/portweir.conf) for request limits. The example uses a local application on `127.0.0.1:8080`.

1. Replace every occurrence of `example.org`, both certificate paths and each upstream URL. Keep the application listener private. If you already have a virtual host, merge the relevant directives into it. Keep existing PHP-FPM, static file and application routing.
2. Define the shared zones once inside `http {}`. Put request limits in the corresponding locations. The example redirects HTTP to HTTPS. Its request limits are on the TLS server.
3. **The template enforces immediately.** For a trial, put these two lines inside the TLS `server {}` before reloading. They put request and connection limits into dry run. The body size limit and timeouts still apply.

```nginx
limit_req_dry_run on;
limit_conn_dry_run on;
```

4. Verify the configuration, then reload. Review the error log during representative use. Remove the dry-run directives and repeat the check only after confirming normal journeys work.

```sh
sudo nginx -t && sudo systemctl reload nginx
sudo tail -n 60 /var/log/nginx/error.log
```

| Template route | Per client IP | Burst | Shared budget |
| --- | ---: | ---: | ---: |
| `/login`, `/signin`, `/password-reset`, including `/api/` variants | 10/min | 4 | 1,500/s |
| Other `/api/` routes | 12/s | 24 | 1,500/s |
| Other requests under `/` | 30/s | 60 | 1,500/s |

The shared `pw_origin` budget spans these locations. Behind a CDN, configure [trusted proxy addresses](https://nginx.org/en/docs/http/ngx_http_realip_module.html) from your provider before using client IP limits. The host firewall still sees the connecting proxy. Check [request limits](https://nginx.org/en/docs/http/ngx_http_limit_req_module.html) and [concurrent requests](https://nginx.org/en/docs/http/ngx_http_limit_conn_module.html) separately.

### Storefront

Use `examples/web.toml`. A product gallery, checkout and payment callback have different traffic patterns. The following addition to the template gives cart and checkout their own shared per-address budget. It assumes the application handles `/cart` and `/checkout` behind the local reverse proxy. Match your real paths, including translations and API endpoints.

**Inside `http {}`**, alongside the existing zones

```nginx
limit_req_zone $binary_remote_addr zone=pw_cart:5m rate=8r/s;
```

**Inside the TLS `server {}`**, before the catch-all location

```nginx
location ~* ^/(cart|checkout)/?$ {
    limit_req zone=pw_origin burst=500 nodelay;
    limit_req zone=pw_cart burst=16 nodelay;
    proxy_pass http://127.0.0.1:8080;
}
```

- **WooCommerce or another CMS** — Check actual request paths in your access logs. For a PHP-FPM site, keep the existing application handler. This proxy example assumes an HTTP upstream. The base template does not put `/wp-login.php` in the login zone automatically.
- **Payments** — Keep provider callbacks separate from customer login limits. Check provider signatures in the application and handle duplicate notifications safely. Test in the provider sandbox. Confirm that a completed payment changes the order state once.
- **Acceptance check** — Open a product, add two items, update quantities, sign in, apply a coupon and complete a test order. Compare HTTP 429 responses and checkout errors with normal peak hours before enforcing.

### Websites

Start with `examples/web.toml`. For a static site, retain `root` and `try_files` in your current NGINX server. For WordPress, test an uncached page, login, editor autosave and an ordinary media upload. The sample `client_max_body_size 4m` applies to the whole request. A 413 response points to a size limit. Adjust the upload location and application settings independently of request rate. If the site serves HTTP/3, its UDP listener needs its own rule.

### API

Use `examples/api.toml` for a public HTTPS listener on 443. Change the NGINX location if the API lives under `/v1/` instead of `/api/`. Keep a shared origin budget in that location. Use application-level quotas for accounts or API keys. Clients behind a shared gateway can have one visible IP. Test a normal client sync, a batch request, token refresh and your longest supported operation. The template uses a 30-second upstream read timeout. Streaming and WebSockets need their own proxy configuration.

## Game servers

The profiles below match the destination port and protocol. They do not inspect game messages. Treat the values as examples for observation. Your actual server configuration takes precedence.

| Profile | Binding | Per IP / s | IP burst | Total / s | Total burst | Extra limits |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| FiveM | TCP 30120 | 25 | 50 | 1,000 | 2,000 | 120 concurrent / IP |
| FiveM | UDP 30120 | 500 | 1,000 | 30,000 | 60,000 | 20 MB/s |
| CS2 | UDP 27015 | 300 | 600 | 25,000 | 50,000 | 16 MB/s |
| Java | TCP 25565 | 8 | 16 | 500 | 1,000 | 40 concurrent / IP |
| Bedrock | UDP 19132 / 19133 | 300 | 600 | 20,000 | 40,000 | 12 MB/s per port |

### FiveM

1. Open `server.cfg` and compare `endpoint_add_tcp` and `endpoint_add_udp` with [fivem.toml](examples/fivem.toml). If both listeners use 30125, change **both** port entries to 30125. If they differ, match each one separately. [Cfx.re server commands](https://docs.fivem.net/docs/server-manual/server-commands/)
2. Observe a fresh join, resource download, reconnect and active session. Check both table rows. For ordinary reconnects that trigger `connections_ip`, review the TCP concurrency limit. For in-game UDP spikes, inspect `ip`, `total` and `bandwidth` separately.
3. If you run a proxy or a separate asset host, check the listener on each machine. Keep txAdmin on a restricted management path. The game profile only covers the declared listeners.

### CS2

Use [cs2.toml](examples/cs2.toml) for an instance listening on UDP 27015. Confirm the startup port and `ss` output. For a second instance on 27016, copy the complete `[[service]]` block inside the same file and change the new port. Confirm any additional listeners separately. [Steam port reference](https://help.steampowered.com/en/faqs/view/2EA8-4D75-DA21-31EB)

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

Compare warmup, a full match and the next map load. If only the map change causes a brief per-address excess, try a larger `burst` in observe mode. If `bandwidth` grows throughout the match, measure inbound bytes and revisit the byte budget. Two ports have two separate budgets. Include both when sizing the host.

### Minecraft

- **Java** — Match [the TCP profile](examples/minecraft-java.toml) to `server-port` in [server.properties](https://docs.papermc.io/paper/reference/server-properties/). Test a regular login and a group joining from one network. With Velocity or another proxy, apply client limits at the public listener. Check which source address the backend sees.
- **Bedrock** — Match [the UDP profile](examples/minecraft-bedrock.toml) to `server-port` and `server-portv6` in [the Bedrock settings](https://learn.microsoft.com/en-us/minecraft/creator/documents/bedrockserver/server-properties?view=minecraft-bedrock-stable). Each rule covers both address families. Keep one block per distinct port. The combined game profile includes 19132 only. Add 19133 if it is in use.

## Multiple services

**Example — shop + FiveM + CS2 on one VPS.** Build a single candidate file. The following three examples contain only service blocks. Keep a blank line between files. Each apply replaces the previous Portweir table, so sequential applications do not accumulate.

```sh
(
  for file in examples/web.toml examples/fivem.toml examples/cs2.toml; do
    cat "$file" || exit 1
    printf '\n'
  done
) > combined.toml && sudo ./target/release/portweir check combined.toml
```

Use the checked `combined.toml` in place of `host.toml` during installation. A shop and an API sharing TCP 443 need just one TCP block. Separate their HTTP paths in NGINX. Do not combine `web.toml` and `api.toml` unchanged.

For host-wide rules, start from [host.toml](examples/host.toml) or [all.toml](examples/all.toml). Put `trusted` and `blocked` before the first `[[service]]`. Use exact IP addresses. A trusted address skips all Portweir host rules. A blocked one matches all non-loopback local traffic from that source. Review administrative access before enabling enforcement.

An explicit port takes priority over an `all = true` fallback. The fallback covers the remaining ports, including SSH for TCP and replies to local clients for UDP. It is not a shared ceiling across all services.

## Tuning

Start with the busiest normal period you can observe. Include a campaign launch for a shop or a full session for a game. Record service quality alongside the counters. Change one value, reapply in observe mode and compare another similar period. Reapplying resets the counters.

| Setting | Meaning | Counter to inspect |
| --- | --- | --- |
| `per_ip` / `burst` | Sustained packets/s and short packet allowance for one source | `ip`, `ip6` |
| `total` / `total_burst` | Shared packets/s and burst for one binding across IPv4 and IPv6 | `total` |
| `connections` | Concurrent TCP connections per address | `connections_ip`, `connections_ip6` |
| `bandwidth` | UDP bytes/s and burst bytes across the service | `bandwidth` |
| `bandwidth_per_ip` | UDP bytes/s and burst bytes per address | `source_bytes_ip`, `source_bytes_ip6` |
| `adaptive` | Additional per-address limit under sustained pressure | `pressure_ip`, `pressure_ip6` |

**Example calculation.** If the measured normal peak is 8,000 UDP packets/s and you choose 25% headroom, try `total = 10000` in observation. A two-second packet allowance would be `total_burst = 20000`. Confirm that the application can actually handle this rate. For bytes, 80 Mbit/s divided by eight is 10,000,000 bytes/s. Leave room for other services. Packet counters alone do not measure link capacity.

When adaptive mode is enabled, a second bucket runs at about 80% of the shared packet rate with the same burst capacity. When exhausted, it adds a half-rate, half-burst limit per address for ten seconds after the last trigger. See [rule selection](docs/operations.md#rule-selection) and [memory and budget limits](docs/operations.md#budgeting).

## Enable enforcement

Keep a second administrative session and provider console available. Check the actual installed file, then save an observed configuration you can return to. Keep backups private.

```sh
sudo /usr/local/bin/portweir check /etc/portweir/host.toml --enforce &&
sudo cp -i /etc/portweir/host.toml /etc/portweir/host.toml.observed &&
printf 'FLAGS=--enforce\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
sudo /usr/local/bin/portweir status
```

Confirm the intended mode and repeat the normal application checks. For later edits use `sudoedit /etc/portweir/host.toml`, check the file and reload. If reload fails, inspect the active rules before assuming the change took effect.

## Rollback

**Return to observation** while keeping the counters available for new traffic.

```sh
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
```

**Restore the saved profile** if a later edit caused problems. Verify the backup before copying it back.

```sh
sudo /usr/local/bin/portweir check /etc/portweir/host.toml.observed &&
sudo cp /etc/portweir/host.toml.observed /etc/portweir/host.toml &&
printf 'FLAGS=\n' | sudo tee /etc/portweir/mode &&
sudo systemctl reload portweir
```

**Remove managed host rules** by stopping the service. For a CLI-only installation use `sudo /usr/local/bin/portweir remove`. NGINX and XDP are independent. Restore the previous NGINX configuration and test before reloading. Stop the foreground XDP loader to release its link.

```sh
sudo systemctl disable --now portweir-panel portweir-collect portweir
```

## Troubleshooting

| Symptom | First check |
| --- | --- |
| No counters for a busy port | Verify TCP vs UDP, local vs forwarded traffic, the actual destination port and any trusted source. Loopback is excluded. |
| High excess but zero drops | Check observe mode. Compare host counts with separate NGINX and XDP logs. |
| Panel offline or HTTP 503 | Check the collector and the latest sample. The panel marks data older than 20 seconds as unavailable. |
| Several users hit the same limit | Check shared NAT, proxy addresses and the affected service before changing global limits. |
| A profile is rejected | Check duplicate protocol and port pairs, positive values and totals at least as large as per-IP limits. Keep at most 64 service blocks. |

```sh
sudo systemctl status portweir portweir-collect portweir-panel --no-pager
sudo journalctl -u portweir -u portweir-collect -u portweir-panel -n 60 --no-pager
curl -fsS http://127.0.0.1:9187/api/status
curl -fsS http://127.0.0.1:9187/metrics
```

## Limit history

Switch between pkt/s and Mbit/s to see how packet volume relates to traffic size. Account for players sharing an IP. An optional UDP limit inside `[[service]]` could read `bandwidth_per_ip = { bytes_per_second = 250000, burst_bytes = 125000 }`. Try it in observe mode and tune it from measurements.

To save the last two hours for CS2, run this on the server

```sh
sudo -u portweir python3 /usr/local/lib/portweir/export.py --hours 2 --service udp_27015 > cs2.csv
```

History defaults to 24 hours. Set `RETENTION_HOURS` from 1 to 168 on `portweir-collect`. Increasing retention cannot restore expired samples.

Select a port or filter by protocol. **Limit history** groups consecutive samples with over-budget packets for that service. It shows UTC intervals, peak excess per second and actual drops. Use **Export CSV** to compare the visible 5 or 15 minutes with application logs. Observation records excess without dropping packets. Export runs in the browser.

## Alerts and metrics

The local panel exposes Prometheus counters at `127.0.0.1:9187/metrics`. Use a collector on the same host. Compare changes in `portweir_limit_packets_total` by service and reason. A reload starts new counters.

Discord alerts are optional. Put only your webhook URL in `/etc/portweir/discord`. Keep it out of Git, logs and screenshots. Starting the alert service allows it to send the mode and aggregate excess rate to the configured channel. The default threshold is 100 packets/s, with a five-minute cooldown.

```sh
sudoedit /etc/portweir/discord
sudo chmod 0600 /etc/portweir/discord
sudo systemctl enable --now portweir-alerts
```

To turn off delivery, use `sudo systemctl disable --now portweir-alerts`. Do this before stopping the panel if alerts were enabled.

## Optional XDP

Use this layer only on a compatible Linux network interface. Install Clang, make, a C compiler, Linux headers, libbpf-dev and libelf-dev. Identify the interface receiving public traffic. Replace `eth0` and the example rates before starting.

```sh
ip -br link
make -C xdp
sudo xdp/portweir-xdp xdp/filter.bpf.o eth0 observe tcp 30120 3000 udp 30120 60000
```

This example observes two FiveM bindings. Each group is protocol, destination port and packets per fixed second. Use headroom above the host budget. XDP runs before NAT and sees forwarded packets too. It does not read the TOML trusted list. Compare its terminal counters with normal use, then stop with Ctrl+C. To activate drops, rerun with `enforce` instead of `observe`. If native XDP is unavailable, the nftables service can run independently.

## Further reading

- [Dashboard, Prometheus and optional Discord alerts](docs/operations.md#local-dashboard)
- [XDP installation and interface selection](docs/operations.md#xdp)
- [Local test results and reproduction steps](TESTING.md)
- [Apache 2.0](LICENSE) · [BPF program GPL-2.0-only](xdp/COPYING)
