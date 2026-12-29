"""Send an optional summary only when the configured threshold is crossed."""

import json
import logging
import os
import re
import time
from dataclasses import dataclass
from pathlib import Path
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

logger = logging.getLogger(__name__)


@dataclass
class AlertState:
    threshold: int
    recovery: int | None = None
    hold_seconds: int = 0
    active: bool = False
    retry_at: float = 0
    pending_since: float | None = None
    last_seen: float | None = None

    def __post_init__(self):
        if self.recovery is None:
            self.recovery = self.threshold
        if not 0 < self.recovery <= self.threshold or self.hold_seconds < 0:
            raise ValueError("Require 0 < recovery <= threshold and a nonnegative hold")

    def update(self, sample, now, send):
        excess = sample["excess_pps"]
        if self.last_seen is not None and now - self.last_seen > 20:
            self.pending_since = None
        self.last_seen = now
        if excess is None:
            self.pending_since = None
            return
        high = excess >= (self.recovery if self.active else self.threshold)
        if high == self.active:
            self.pending_since = None
            return
        if self.pending_since is None:
            self.pending_since = now
        if now < self.retry_at or now - self.pending_since < self.hold_seconds:
            return
        event = "Threshold exceeded" if high else "Recovered"
        self.retry_at = now + 30
        send(f"Portweir ({sample['mode']}) · {event} · {excess} packets/s over limit")
        self.active = high
        self.pending_since = None
        self.retry_at = now + 300


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def main():
    webhook = (
        (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "discord").read_text().strip()
    )
    if not re.fullmatch(r"https://discord\.com/api/webhooks/\d+/[\w.-]+", webhook):
        raise SystemExit("Expected a Discord webhook URL")
    threshold = int(os.environ.get("ALERT_PPS", "100"))
    if threshold <= 0:
        raise SystemExit("ALERT_PPS must be positive")
    state = AlertState(
        threshold,
        int(os.getenv("RECOVERY_PPS", threshold)),
        int(os.getenv("ALERT_HOLD_SECONDS", "0")),
    )
    http = build_opener(ProxyHandler({}), NoRedirect)

    def send(message):
        data = json.dumps(
            {"content": message, "allowed_mentions": {"parse": []}}
        ).encode()
        request = Request(webhook, data, {"Content-Type": "application/json"})
        with http.open(request, timeout=5):
            pass

    while True:
        try:
            with http.open("http://127.0.0.1:9187/api/status", timeout=3) as response:
                sample = json.load(response)
            state.update(sample, time.monotonic(), send)
        except (OSError, ValueError, KeyError, TypeError):
            logger.warning("Alert service unavailable")
        time.sleep(5)


if __name__ == "__main__":
    main()
