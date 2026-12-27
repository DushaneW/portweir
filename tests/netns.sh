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
"$bin" check examples/all.toml
nft list chain inet portweir udp_9999 | grep -q 'counter packets 2 .*drop'
"$bin" status
"$bin" remove
"$bin" remove
nft list table inet unrelated
if nft list table inet portweir 2>/dev/null; then exit 1; fi
nft add table inet portweir
nft add chain inet portweir existing
if "$bin" apply examples/web.toml 2>/dev/null; then exit 1; fi
if "$bin" remove 2>/dev/null; then exit 1; fi
nft list chain inet portweir existing
TEST
