#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
bin=${PORTWEIR_BIN:-target/debug/portweir}
ip link set lo name testlo
ip link set testlo up
for file in examples/*.toml; do "$bin" check "$file" --enforce; done
file=$(mktemp)
trap 'rm -f "$file"' EXIT
for profile in examples/web.toml examples/fivem.toml examples/cs2.toml; do
    cat "$profile" >> "$file"
    printf '\n' >> "$file"
done
"$bin" check "$file" --enforce
cat > "$file" <<'CONFIG'
trusted = ["127.0.0.2"]
blocked = ["127.0.0.3", "2001:db8::1"]
[[service]]
protocol = "udp"
all = true
per_ip = 1
burst = 1
total = 1
total_burst = 1
[[service]]
protocol = "udp"
port = 9999
per_ip = 2
burst = 4
total = 10
total_burst = 4
adaptive = true

[[service]]
protocol = "udp"
port = 9998
per_ip = 100
burst = 100
total = 200
total_burst = 200
bandwidth = { bytes_per_second = 1024, burst_bytes = 1024 }
CONFIG
"$bin" apply "$file" --enforce
python3 - <<'PY'
import socket, time
server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
server.bind(("127.0.0.1",9999))
server.settimeout(.05)
def received(source, count):
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
        client.bind((source,0))
        for _ in range(count):
            client.sendto(b"ok",server.getsockname())
    got = 0
    try:
        while True:
            server.recv(2)
            got += 1
    except TimeoutError:
        return got
assert received("127.0.0.2",6) == 6
assert received("127.0.0.3",1) == 0
assert received("127.0.0.4",5) == 4
time.sleep(.6)
assert received("127.0.0.5",4) == 2
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as receiver:
    receiver.bind(("127.0.0.1",9998))
    receiver.settimeout(.1)
    for _ in range(5):
        server.sendto(b"x"*900,receiver.getsockname())
    assert len(receiver.recv(1024)) == 900
    try:
        while receiver.recv(1024):
            pass
    except TimeoutError:
        pass
PY
nft list chain inet portweir udp_9998 | grep 'counter packets [1-4] .*bandwidth"'
nft list chain inet portweir udp_9999 | grep 'counter packets 2 .*pressure_ip"'
nft list chain inet portweir udp_all | grep 'counter packets 0 .*within"'
TEST
