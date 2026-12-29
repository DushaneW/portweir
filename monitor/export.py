"""Export per-rule cumulative counters from the local read-only database."""

import argparse
import csv
import json
import sqlite3
import sys
import time
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path


def export(db, out, since, until, service=None):
    writer = csv.writer(out)
    fields = (
        "matched",
        "excess",
        "dropped",
        "matched_bytes",
        "excess_bytes",
        "dropped_bytes",
    )
    writer.writerow(["time_utc", "generation", "mode", "service", *fields])
    rows = db.execute(
        "SELECT ts,payload FROM samples WHERE ts BETWEEN ? AND ? ORDER BY ts",
        (since, until),
    )
    for ts, payload in rows:
        sample = json.loads(payload)
        stamp = datetime.fromtimestamp(ts, timezone.utc).isoformat()
        for name, row in sample["services"].items():
            if service and service != name:
                continue
            writer.writerow(
                [
                    stamp,
                    sample.get("generation"),
                    sample["mode"],
                    name,
                    *(row.get(f) for f in fields),
                ]
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", type=Path, default=Path("/var/lib/portweir/history.db"))
    parser.add_argument("--hours", type=int, default=24)
    parser.add_argument("--service", help="Rule name, for example udp_27015")
    args = parser.parse_args()
    if not 1 <= args.hours <= 168:
        parser.error("--hours must be between 1 and 168")
    now = int(time.time())
    try:
        with closing(
            sqlite3.connect(args.db.resolve().as_uri() + "?mode=ro", uri=True)
        ) as db:
            export(db, sys.stdout, now - args.hours * 3600, now, args.service)
    except sqlite3.Error as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
