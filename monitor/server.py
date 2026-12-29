"""Loopback-only status API. No firewall privileges or writable routes."""

import json
import os
import sqlite3
import time
from contextlib import closing
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ROOT = Path(__file__).parent
STATE = Path(os.environ.get("STATE_DIRECTORY", "/var/lib/portweir"))
ASSETS = {
    "/": ("index.html", "text/html"),
    "/app.js": ("app.js", "text/javascript"),
    "/events.js": ("events.js", "text/javascript"),
    "/style.css": ("style.css", "text/css"),
}


def history(limit=180):
    uri = (STATE / "history.db").resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        rows = db.execute(
            "SELECT payload FROM samples WHERE ts <= ? ORDER BY ts DESC LIMIT ?",
            (int(time.time()), limit),
        )
        data = [json.loads(row[0]) for row in rows]
    if not data or not 0 <= time.time() - data[0]["time"] <= 20:
        raise ValueError("collector offline")
    return data[::-1]


def metrics(current):
    yield "# TYPE portweir_enforcing gauge"
    yield f"portweir_enforcing {int(current['mode'] == 'enforce')}"
    yield "# TYPE portweir_sample_timestamp_seconds gauge"
    yield f"portweir_sample_timestamp_seconds {current['time']}"
    for field in ("matched", "excess", "dropped"):
        name = f"portweir_{field}_packets_total"
        yield f"# TYPE {name} counter"
        for service, row in current["services"].items():
            yield f'{name}{{service="{service}"}} {row[field]}'
        name = f"portweir_{field}_bytes_total"
        yield f"# TYPE {name} counter"
        for service, row in current["services"].items():
            if field + "_bytes" in row:
                yield f'{name}{{service="{service}"}} {row[field + "_bytes"]}'
    yield "# TYPE portweir_limit_packets_total counter"
    for service, row in current["services"].items():
        for reason, count in row.get("reasons", {}).items():
            yield f'portweir_limit_packets_total{{service="{service}",reason="{reason}"}} {count}'


class Handler(BaseHTTPRequestHandler):
    timeout = 3

    def do_GET(self):
        if self.headers.get("Host") not in ("127.0.0.1:9187", "localhost:9187"):
            return self.send_error(403)
        status = 200
        if self.path == "/healthz":
            mime = "application/json"
            try:
                latest = history(1)[0]
                body = json.dumps(
                    {"ready": True, "time": latest["time"], "mode": latest["mode"]}
                ).encode()
            except (ValueError, sqlite3.Error):
                status = 503
                body = b'{"ready":false}'
        elif self.path in ASSETS:
            file, mime = ASSETS[self.path]
            body = (ROOT / file).read_bytes()
        elif self.path in ("/api/status", "/api/history", "/metrics"):
            try:
                data = history(180 if self.path == "/api/history" else 1)
            except (ValueError, sqlite3.Error):
                return self.send_error(503, "Collector offline")
            if self.path == "/metrics":
                mime = "text/plain; version=0.0.4"
                body = ("\n".join(metrics(data[-1])) + "\n").encode()
            else:
                mime = "application/json"
                body = json.dumps(
                    data[-1] if self.path == "/api/status" else data
                ).encode()
        else:
            return self.send_error(404)
        self.send_response(status)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header(
            "Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'"
        )
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    HTTPServer(("127.0.0.1", 9187), Handler).serve_forever()
