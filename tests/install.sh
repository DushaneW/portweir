#!/bin/sh
set -eu
bin=${PORTWEIR_BIN:-target/release/portweir}
export DESTDIR=$(mktemp -d)
trap 'rm -rf "$DESTDIR"' EXIT
if sh deploy/install.sh "$bin" README.md 2>/dev/null; then exit 1; fi
test ! -e "$DESTDIR/usr/local/bin/portweir"
sh deploy/install.sh "$bin" examples/cs2.toml
config="$DESTDIR/etc/portweir"
cmp "$config/host.toml" examples/cs2.toml
grep -qx 'FLAGS=' "$config/mode"
printf 'FLAGS=--enforce\n' > "$config/mode"
sh deploy/install.sh "$bin" examples/web.toml
cmp "$config/host.toml" examples/cs2.toml
grep -qx 'FLAGS=--enforce' "$config/mode"
test -r "$DESTDIR/usr/local/lib/portweir/export.py"
test ! -e "$DESTDIR/usr/local/lib/portweir/sample.js"
