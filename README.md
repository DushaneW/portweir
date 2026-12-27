# Portweir

Portweir installs per-service packet limits on a Linux host using nftables.
The CLI exits after applying the rules. The kernel handles packets and keeps
counters. No listening socket, background process or external service is required.

## Try it in observe mode

Use a recent Linux host with nftables at `/usr/sbin/nft`, support for
`destroy table` and dynamic sets, and permission to administer the network
namespace. The example covers TCP ports 80 and 443 on **all** interfaces
except `lo`. Reserve the entire `inet portweir` table for this tool.
Applying a profile replaces that table and resets its counters and limits.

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

Observe during normal peak traffic. In each service chain, the first counter
counts packets over the shared budget. The next two count packets over the
IPv4 and IPv6 source budgets. The final counter counts the remainder.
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

Changes are runtime-only. A reboot or firewall reload may clear them.
The CLI checks the batch with `nft -c` before submitting it in one transaction.

## Budgeting

Each `[[service]]` selects one protocol and destination port. Combine entries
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

The input hook covers local sockets after connection tracking. Forwarded
container traffic, HTTP requests inside established connections and upstream
link saturation are outside its scope. Keep your existing access rules.
Arrange upstream filtering with your provider for volumetric attacks.

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
sudo sh tests/netns.sh
```

The last command needs Linux, iproute2, util-linux, Python 3 and nftables.
It creates a temporary network namespace and renames its loopback interface
to exercise the input hook. It checks TCP, dual-stack UDP, both modes,
replacement and cleanup. These are functional tests. No throughput benchmark
has been published.

[Apache-2.0](LICENSE) · [nftables reference](https://netfilter.org/projects/nftables/manpage.html)
