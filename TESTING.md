# Local verification

The Linux x86_64 musl release build ran under Ubuntu in WSL2, kernel
6.18.58.1, with nftables 1.1.6. Tests ran inside disposable network namespaces.

| Check | Observation |
| --- | --- |
| TCP | Two connections exchanged data. The third timed out under enforcement. |
| UDP | Four of eight packets passed. Two exceeded per-address limits and two exceeded the aggregate limit. |
| UDP byte budget | The separate byte budget counted three drops during a five-datagram local check. |
| Adaptive | A fresh source received two packets of burst capacity instead of four after pressure activated. |
| Host | Concurrent TCP and echo limits applied independently to IPv4 and IPv6. Existing TCP sessions still exchanged data. |
| XDP | On veth, both modes counted four excess UDP packets and two excess SYNs across IPv4 and IPv6. Only enforcement dropped them. |
| HTTPS | Login returned 200 then 429. A separate API request still returned 200. |
| Shop example | A temporary NGINX server with the README snippets returned 200 for both cart and checkout. Login stayed at 200 in dry run and reached 429 with limits enabled. The upstream served test files, with no payment integration. |
| Profiles | All ten TOML files passed the kernel check. The combined website, FiveM and CS2 profile installed five service chains in observation mode. |
| Panel | Status reported 11 matches and 5 drops. Prometheus recorded 4 UDP drops. |
| Cleanup | An unrelated table survived removal. Apply and remove both refused a same-name table without the management chain. |
| Monitoring | The collector and panel ran under separate non-root accounts. With no samples the status endpoint returned 503. |
| Alerts | Local tests simulated threshold transitions, cooldown and a delivery error. No webhook was contacted. |

## Policy update time

Reproduce with `sudo unshare -n python3 tests/bench.py` after building in release mode.
The test uses the combined observe profile, discards one warmup, and measures 30
separate process invocations, including startup. The workspace was on a mounted
Windows volume. The apply operation includes a separate nftables check.

| Operation | Median | p95 |
| --- | ---: | ---: |
| Render | 14.01 ms | 15.81 ms |
| Check | 110.86 ms | 136.72 ms |
| Apply | 184.16 ms | 200.14 ms |

These figures do not establish a packets-per-second or bandwidth rating.
The tests did not involve an external target, physical NIC, production game
server, upstream filtering provider or live Discord webhook.
Systemd unit verification and staged installation do not exercise boot or
service restart on a production host. No security audit or production
capacity certification is implied.

## Verification

The staged installation test checks a rejected input, a first install with
the CS2 profile and a second install that must preserve the selected profile
and operating mode. It uses a temporary directory and needs no root access.

```sh
cargo build --release --locked
target/release/portweir validate examples/*.toml
sh tests/install.sh
```

Run the profile checks with Python 3.11+ for the standard TOML parser.
The CLI suite compares every profile in observe and enforce mode. The
documentation tests compare both guides, the CS2 example and game budgets.
Use Node.js 20+ for the limit history and CSV tests.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
node --test tests/events.test.js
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
