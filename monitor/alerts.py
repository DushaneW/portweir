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
    active: bool = False
    retry_at: float = 0

    def update(self, sample, now, send):
        excess = sample["excess_pps"]
        if excess is None or now < self.retry_at:
            return
        high = excess >= self.threshold
        if high == self.active:
            return
        event = "Threshold exceeded" if high else "Recovered"
        self.retry_at = now + 30
        send(f"Portweir ({sample['mode']}) · {event} · {excess} packets/s over limit")
        self.active = high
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
    state = AlertState(threshold)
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
