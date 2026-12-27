"""Sample the dedicated table. Never serve HTTP with CAP_NET_ADMIN."""
import json
import logging
import os
import re
import sqlite3
import subprocess
import time
from pathlib import Path

STATE = Path(os.environ.get("STATE_DIRECTORY", "/var/lib/portweir"))


def snapshot(document):
    services = {}
    enforce = False
    for item in document["nftables"]:
        rule = item.get("rule", {})
        label = rule.get("comment")
        if not label:
            continue
        name = rule["chain"]
        if not re.fullmatch(r"[a-z0-9_]+", name + label):
            continue
        row = services.setdefault(name, {"matched": 0, "excess": 0, "dropped": 0})
        packets = next(e["counter"]["packets"] for e in rule["expr"] if "counter" in e)
        row["matched"] += packets
        if label not in ("within", "trusted"):
            row["excess"] += packets
        if any("drop" in e for e in rule["expr"]):
            enforce = True
            row["dropped"] += packets
    if not services:
        raise ValueError("no Portweir counters")
    return {"time": int(time.time()), "mode": "enforce" if enforce else "observe",
            "services": services}


def sample():
    data = subprocess.check_output(
        ["/usr/sbin/nft", "-j", "-t", "list", "table", "inet", "portweir"], timeout=4)
    return snapshot(json.loads(data))


def record(db, current, previous):
    now = current["time"]
    for field in ("matched", "excess", "dropped"):
        current[field] = sum(row[field] for row in current["services"].values())
    comparable = previous and previous["mode"] == current["mode"]
    elapsed = now - previous["time"] if comparable else 0
    for key in ("matched", "excess"):
        delta = current[key] - previous[key] if elapsed > 0 else 0
        current[key + "_pps"] = round(max(delta, 0) / max(elapsed, 1), 2)
    with db:
        db.execute("INSERT OR REPLACE INTO samples VALUES (?, ?)", (now, json.dumps(current)))
        db.execute("DELETE FROM samples WHERE ts < ?", (now - 86400,))


def main():
    db = sqlite3.connect(STATE / "history.db")
    db.execute("CREATE TABLE IF NOT EXISTS samples(ts INTEGER PRIMARY KEY, payload TEXT)")
    previous = None
    while True:
        try:
            current = sample()
            record(db, current, previous)
            previous = current
        except (OSError, ValueError, subprocess.SubprocessError, sqlite3.Error) as error:
            logging.warning("sample unavailable: %s", error)
            previous = None
        time.sleep(5)


if __name__ == "__main__":
    main()
