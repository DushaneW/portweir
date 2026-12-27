#!/bin/sh
set -eu

exec unshare --net sh -eu <<'TEST'
ip link set lo name testlo
ip link set testlo up
nft add table inet unrelated
bin=${PORTWEIR_BIN:-target/debug/portweir}
"$bin" check examples/web.toml --enforce
"$bin" check examples/game.toml
"$bin" apply tests/limits.toml
python3 tests/traffic.py observe
"$bin" apply tests/limits.toml --enforce
python3 tests/traffic.py enforce
"$bin" status
"$bin" remove
nft list table inet unrelated
if nft list table inet portweir 2>/dev/null; then exit 1; fi
TEST
