#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
unshare -n sleep 15 &
peer=$!
dir=$(mktemp -d)
trap 'kill ${pid:-} "$peer" 2>/dev/null || true; rm -rf "$dir"' EXIT
ip link add pw0 type veth peer name pw1
ip link set pw1 netns "$peer"
ip address add 192.0.2.1/30 dev pw0
ip link set pw0 up
nsenter -t "$peer" -n ip addr add 192.0.2.2/30 dev pw1
nsenter -t "$peer" -n ip link set pw1 up
xdp/portweir-xdp xdp/filter.bpf.o pw0 enforce udp 9999 2 > "$dir/log" &
pid=$!
sleep 1
grep attached "$dir/log"
python3 -c '
import socket, subprocess, sys
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as server:
    server.bind(("192.0.2.1",9999))
    server.settimeout(0.3)
    subprocess.run(["nsenter","-t",sys.argv[1],"-n","python3","-c",
        """import socket,time
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
time.sleep(1.05-time.monotonic()%1)
for _ in range(4): s.sendto(b"ok",("192.0.2.1",9999))"""],check=True)
    assert server.recv(2)==server.recv(2)==b"ok"
    try:
        server.recv(2)
        raise AssertionError("excess packet passed")
    except TimeoutError:
        pass
' "$peer"
kill "$pid"
wait "$pid"
grep 'udp/9999 excess=2' "$dir/log"
TEST
