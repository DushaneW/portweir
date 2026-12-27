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
        packets = next(
            (e["counter"]["packets"] for e in rule["expr"] if "counter" in e), None
        )
        if packets is None:
            raise ValueError(f"missing counter for {name}")
        row["matched"] += packets
        if label not in ("within", "trusted"):
            row["excess"] += packets
            if packets:
                reasons = row["reasons"]
                reasons[label] = reasons.get(label, 0) + packets
        if any("drop" in e for e in rule["expr"]):
            enforce = True
            row["dropped"] += packets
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


def record(db, current, previous):
    now = current["time"]
    for field in ("matched", "excess", "dropped"):
        current[field] = sum(row[field] for row in current["services"].values())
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
    with db:
        db.execute(
            "INSERT OR REPLACE INTO samples VALUES (?, ?)", (now, json.dumps(current))
        )
        db.execute("DELETE FROM samples WHERE ts < ?", (now - 86400,))


def main():
    db = sqlite3.connect(STATE / "history.db")
    db.execute(
        "CREATE TABLE IF NOT EXISTS samples(ts INTEGER PRIMARY KEY, payload TEXT)"
    )
    previous = None
    while True:
        try:
            current = sample()
            record(db, current, previous)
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
