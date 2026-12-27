#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
ip link set lo name testlo
ip link set testlo up
bin=${PORTWEIR_BIN:-target/debug/portweir}
file=$(mktemp)
trap 'rm -f "$file"' EXIT
cat > "$file" <<'CONFIG'
[[service]]
protocol = "tcp"
port = 8443
connections = 1
per_ip = 10
burst = 20
total = 100
total_burst = 200

[[service]]
protocol = "echo"
all = true
per_ip = 1
burst = 1
total = 10
total_burst = 20
CONFIG
"$bin" apply "$file" --enforce
python3 - <<'PY'
import socket
for family, address in [(socket.AF_INET,"127.0.0.1"), (socket.AF_INET6,"::1")]:
    with socket.create_server((address,8443),family=family) as server:
        with socket.create_connection(server.getsockname()[:2],timeout=.5) as first:
            conn, _ = server.accept()
            with conn:
                try:
                    socket.create_connection(server.getsockname()[:2],timeout=.2).close()
                    raise AssertionError("connection count mismatch")
                except TimeoutError:
                    pass
                first.sendall(b"ok")
                assert conn.recv(2)==b"ok"
PY
for address in 127.0.0.1 ::1; do
    ping -n -c 2 -i 0.1 -W 1 "$address" >/dev/null
done
for family in ip ip6; do
    nft list chain inet portweir tcp_8443 | grep "counter packets 1 .*connections_$family\""
    nft list chain inet portweir echo_all | grep "counter packets 1 .* \"$family\""
done
TEST
