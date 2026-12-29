#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
ip link set lo name testlo
ip link set testlo up
bin=${PORTWEIR_BIN:-target/debug/portweir}
export STATE_DIRECTORY=$(mktemp -d)
trap 'kill ${sampler:-} ${panel:-} 2>/dev/null || true; rm -rf "$STATE_DIRECTORY"' EXIT
install -m644 monitor/collect.py monitor/server.py monitor/index.html monitor/style.css monitor/app.js monitor/events.js "$STATE_DIRECTORY/"
"$bin" apply tests/limits.toml --enforce
python3 tests/traffic.py enforce
chmod 750 "$STATE_DIRECTORY"
chown nobody:nogroup "$STATE_DIRECTORY"
umask 027
setpriv --reuid=nobody --regid=nogroup --clear-groups --inh-caps=-all,+net_admin \
    --ambient-caps=+net_admin python3 -IB "$STATE_DIRECTORY/collect.py" &
sampler=$!
setpriv --reuid=daemon --regid=nogroup --clear-groups --bounding-set=-all python3 -IB "$STATE_DIRECTORY/server.py" &
panel=$!
sleep 1
url=http://127.0.0.1:9187
curl -fsS "$url/healthz" | python3 -c 'import json,sys; assert json.load(sys.stdin)["ready"]'
curl -fsS "$url/api/status" | python3 -c 'import json,sys; s=json.load(sys.stdin); assert s["dropped"]==5 and s["matched"]==11'
curl -fsS "$url/metrics" | grep 'portweir_dropped_packets_total{service="udp_9999"} 4'
curl -fsS "$url/metrics" | grep '^portweir_enforcing 1$'
curl -fsS "$url/metrics" | grep 'portweir_dropped_bytes_total{service="udp_9999"} [1-9]'
curl -fsS "$url/metrics" | grep 'portweir_limit_packets_total{service="udp_9999",reason="total"} 2'
curl -fsS "$url/" | grep -q 'Portweir'
curl -fsS "$url/api/history" | grep -q 'enforce'
curl -fsS "$url/app.js" | grep -q 'refresh'
curl -fsS "$url/events.js" | grep -q 'limitEvents'
curl -fsS "$url/style.css" | grep -q '#traffic'
kill "$sampler"
wait "$sampler" 2>/dev/null || true
sampler=
python3 - <<'PY'
import os
import sqlite3
with sqlite3.connect(os.environ["STATE_DIRECTORY"] + "/history.db") as db:
    db.execute("DELETE FROM samples")
PY
test "$(curl -s -o /dev/null -w '%{http_code}' "$url/api/status")" = 503
test "$(curl -s -o /dev/null -w '%{http_code}' "$url/healthz")" = 503
TEST
