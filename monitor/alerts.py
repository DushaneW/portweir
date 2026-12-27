"""Send an optional summary only when the configured threshold is crossed."""
import json
import logging
import os
import re
import time
from pathlib import Path
from urllib.request import HTTPRedirectHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def main():
    webhook = (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "discord").read_text().strip()
    if not re.fullmatch(r"https://discord\.com/api/webhooks/\d+/[\w.-]+", webhook):
        raise SystemExit("Expected a Discord webhook URL")
    threshold = int(os.environ.get("ALERT_PPS", "100"))
    active = False
    last = -300.0
    http = build_opener(NoRedirect)
    while True:
        try:
            with http.open("http://127.0.0.1:9187/api/status", timeout=3) as response:
                sample = json.load(response)
            excess = sample["excess_pps"]
            high = excess >= threshold
            if high != active and time.monotonic() - last >= 300:
                message = f"Portweir ({sample['mode']}) · {excess} packets/s over limit"
                data = json.dumps({"content": message, "allowed_mentions": {"parse": []}}).encode()
                last = time.monotonic()
                request = Request(webhook, data, {"Content-Type": "application/json"})
                with http.open(request, timeout=5):
                    active = high
        except (OSError, ValueError):
            logging.warning("Alert service unavailable")
        time.sleep(5)


if __name__ == "__main__":
    main()
