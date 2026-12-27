#!/bin/sh
set -eu

exec unshare -n sh -eu <<'TEST'
dir=$(mktemp -d)
unshare -n sleep 30 &
peer=$!
trap 'kill ${pid:-} "$peer" 2>/dev/null || true; rm -rf "$dir"' EXIT
ip link add pw0 type veth peer name pw1
ip link set pw1 netns "$peer"
ip address add 192.0.2.1/30 dev pw0
ip address add 2001:db8::1/64 dev pw0 nodad
ip link set pw0 up
nsenter -t "$peer" -n ip addr add 192.0.2.2/30 dev pw1
nsenter -t "$peer" -n ip addr add 2001:db8::2/64 dev pw1 nodad
nsenter -t "$peer" -n ip link set pw1 up

for mode in observe enforce; do
    xdp/portweir-xdp xdp/filter.bpf.o pw0 "$mode" udp 9999 2 tcp 8443 1 > "$dir/log" &
    pid=$!
    sleep 1
    grep attached "$dir/log"
    python3 tests/link.py "$peer" "$mode"
    kill "$pid"
    wait "$pid"
    pid=
    grep 'udp/9999 excess=4$' "$dir/log"
    grep 'tcp/8443 excess=2$' "$dir/log"
done
TEST
