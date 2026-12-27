#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
ip link set lo name testlo
ip link set testlo up
bin=${PORTWEIR_BIN:-target/debug/portweir}
export STATE_DIRECTORY=$(mktemp -d)
trap 'kill ${sampler:-} ${panel:-} 2>/dev/null || true; rm -rf "$STATE_DIRECTORY"' EXIT
"$bin" apply tests/limits.toml --enforce
python3 tests/traffic.py enforce
python3 -IB monitor/collect.py &
sampler=$!
python3 -IB monitor/server.py &
panel=$!
sleep 1
url=http://127.0.0.1:9187
curl -fsS "$url/api/status" | python3 -c 'import json,sys; s=json.load(sys.stdin); assert s["dropped"]==5 and s["matched"]==11'
curl -fsS "$url/metrics" | grep 'portweir_dropped_packets_total{service="udp_9999"} 4'
curl -fsS "$url/" | grep -q 'Portweir'
curl -fsS "$url/api/history" | grep -q 'enforce'
TEST
