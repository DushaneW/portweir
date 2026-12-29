#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -gt 2 ]; then
    echo "usage: sh deploy/install.sh [binary [profile]]" >&2
    exit 2
fi
bin=${1:-target/release/portweir}
profile=${2:-examples/all.toml}
root=${DESTDIR:-}
if [ ! -f "$bin" ]; then
    echo "Missing Portweir binary: $bin" >&2
    exit 1
fi
if [ ! -e "$root/etc/portweir/host.toml" ]; then
    "$bin" validate "$profile"
fi
if [ -z "$root" ]; then
    test "$(id -u)" = 0
    test -x /usr/sbin/nft
    /usr/bin/python3 -c 'import sqlite3'
    getent group portweir >/dev/null || groupadd --system portweir
    id portweir >/dev/null 2>&1 || useradd --system -g portweir -M -s /usr/sbin/nologin portweir
fi
install -Dm755 "$bin" "$root/usr/local/bin/portweir"
install -d -m755 "$root/usr/local/lib/portweir" "$root/etc/systemd/system"
install -m644 monitor/alerts.py monitor/collect.py monitor/server.py monitor/export.py \
    monitor/index.html monitor/app.js monitor/events.js monitor/style.css "$root/usr/local/lib/portweir/"
install -m644 deploy/portweir.service deploy/portweir-collect.service \
    deploy/portweir-panel.service deploy/portweir-alerts.service "$root/etc/systemd/system/"
install -d -m750 "$root/etc/portweir"
if [ ! -e "$root/etc/portweir/host.toml" ]; then
    install -m640 "$profile" "$root/etc/portweir/host.toml"
else
    echo "Keeping existing host.toml"
fi
if [ ! -e "$root/etc/portweir/mode" ]; then
    printf 'FLAGS=\n' > "$root/etc/portweir/mode"
fi
if [ -z "$root" ]; then
    systemctl daemon-reload
    printf 'Review /etc/portweir/host.toml before starting Portweir.\n'
fi
