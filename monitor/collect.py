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
logger = logging.getLogger(__name__)


def snapshot(document):
    services = {}
    enforce = False
    generation = None
    managed = False
    for item in document["nftables"]:
        if "table" in item:
            generation = item["table"].get("handle")
        if item.get("chain", {}).get("name") == "managed_by_portweir":
            managed = True
        rule = item.get("rule", {})
        label = rule.get("comment")
        if not label:
            continue
        name = rule["chain"]
        if not re.fullmatch(r"[a-z0-9_]+", name + label):
            continue
        row = services.setdefault(
            name, {"matched": 0, "excess": 0, "dropped": 0, "reasons": {}}
        )
        counter = next((e["counter"] for e in rule["expr"] if "counter" in e), None)
        if not counter or "bytes" not in counter or "packets" not in counter:
            raise ValueError(f"missing counter for {name}")
        fields = ["matched"]
        packets = counter["packets"]
        if label not in ("within", "trusted"):
            fields.append("excess")
            if packets:
                reasons = row["reasons"]
                reasons[label] = reasons.get(label, 0) + packets
        if any("drop" in e for e in rule["expr"]):
            enforce = True
            fields.append("dropped")
        for field in ("matched", "excess", "dropped"):
            row.setdefault(field + "_bytes", 0)
        for field in fields:
            row[field] += packets
            row[field + "_bytes"] += counter["bytes"]
    if not services or not managed or generation is None:
        raise ValueError("no Portweir counters")
    return {
        "time": int(time.time()),
        "generation": generation,
        "mode": "enforce" if enforce else "observe",
        "services": services,
    }


def sample():
    data = subprocess.check_output(
        ["/usr/sbin/nft", "-j", "-t", "list", "table", "inet", "portweir"], timeout=4
    )
    return snapshot(json.loads(data))


def retention_seconds():
    hours = int(os.getenv("RETENTION_HOURS", "24"))
    if not 1 <= hours <= 168:
        raise ValueError("RETENTION_HOURS must be between 1 and 168")
    return hours * 3600


def record(db, current, previous, retention=86400):
    now = current["time"]
    for field in ("matched", "excess", "dropped"):
        current[field] = sum(row[field] for row in current["services"].values())
        key = field + "_bytes"
        current[key] = sum(row.get(key, 0) for row in current["services"].values())
    comparable = (
        previous
        and previous["generation"] == current["generation"]
        and previous["mode"] == current["mode"]
    )
    elapsed = now - previous["time"] if comparable else 0
    for key in ("matched", "excess"):
        rate = None
        if 0 < elapsed <= 20 and current[key] >= previous[key]:
            rate = round((current[key] - previous[key]) / elapsed, 2)
        current[key + "_pps"] = rate
        field = key + "_bytes"
        current[key + "_bps"] = None
        if (
            0 < elapsed <= 20
            and field in previous
            and current[field] >= previous[field]
        ):
            current[key + "_bps"] = round(
                8 * (current[field] - previous[field]) / elapsed, 2
            )
    with db:
        db.execute(
            "INSERT OR REPLACE INTO samples VALUES (?, ?)", (now, json.dumps(current))
        )
        db.execute("DELETE FROM samples WHERE ts < ?", (now - retention,))


def main():
    retention = retention_seconds()
    db = sqlite3.connect(STATE / "history.db")
    db.execute(
        "CREATE TABLE IF NOT EXISTS samples(ts INTEGER PRIMARY KEY, payload TEXT)"
    )
    previous = None
    while True:
        try:
            current = sample()
            record(db, current, previous, retention)
            previous = current
        except (
            OSError,
            ValueError,
            subprocess.SubprocessError,
            sqlite3.Error,
        ) as error:
            logger.warning("sample unavailable: %s", error)
            previous = None
        time.sleep(5)


if __name__ == "__main__":
    main()
