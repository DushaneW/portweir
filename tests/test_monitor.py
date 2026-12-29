import csv
import io
import sqlite3
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

from monitor.alerts import AlertState
from monitor.collect import record, retention_seconds, snapshot
from monitor.export import export
from monitor.server import history


def sample(ts, packets, generation=1):
    return {
        "time": ts,
        "mode": "enforce",
        "generation": generation,
        "services": {"tcp_443": {"matched": packets, "excess": 0, "dropped": 0}},
    }


class HistoryTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.execute("CREATE TABLE samples(ts INTEGER PRIMARY KEY, payload TEXT)")

    def test_rate_needs_two_samples(self):
        first, second = sample(10, 100), sample(15, 120)
        record(self.db, first, None)
        record(self.db, second, first)
        self.assertIsNone(first["matched_pps"])
        self.assertEqual(second["matched_pps"], 4)
        self.assertEqual(second["excess_pps"], 0)

    def test_discontinuous_samples(self):
        first = sample(10, 100)
        record(self.db, first, None)
        for current in [
            sample(15, 130, 2),
            sample(15, 2),
            sample(50, 150),
            sample(5, 130),
        ]:
            record(self.db, current, first)
            self.assertIsNone(current["matched_pps"])

    def test_byte_totals_and_bits_per_second(self):
        data = {
            "nftables": [
                {"table": {"handle": 1}},
                {"chain": {"name": "managed_by_portweir"}},
                {
                    "rule": {
                        "chain": "udp_27015",
                        "comment": "bandwidth",
                        "expr": [
                            {"counter": {"packets": 2, "bytes": 800}},
                            {"drop": None},
                        ],
                    }
                },
            ]
        }
        first = snapshot(data)
        first["time"] = 10
        record(self.db, first, None)
        self.assertEqual(first["dropped_bytes"], 800)
        self.assertIsNone(first["matched_bps"])
        second = snapshot(data)
        second["time"] = 15
        second["services"]["udp_27015"]["matched_bytes"] += 500
        record(self.db, second, first)
        self.assertEqual(second["matched_bps"], 800)
        self.assertEqual(second["excess_bps"], 0)

    def test_custom_retention(self):
        with patch.dict("os.environ", RETENTION_HOURS="1"):
            record(self.db, sample(1, 1), None)
            record(self.db, sample(3602, 2), None, retention_seconds())
            self.assertEqual(
                self.db.execute("SELECT ts FROM samples").fetchall(), [(3602,)]
            )
        with (
            patch.dict("os.environ", RETENTION_HOURS="0"),
            self.assertRaises(ValueError),
        ):
            retention_seconds()

    def test_export_filters_time_and_service(self):
        record(self.db, sample(5, 1), None)
        record(self.db, sample(10, 4), None)
        out = io.StringIO()
        export(self.db, out, 7, 11, "tcp_443")
        rows = list(csv.DictReader(io.StringIO(out.getvalue())))
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["matched"], "4")
        self.assertEqual(rows[0]["matched_bytes"], "")
        out = io.StringIO()
        export(self.db, out, 0, 10, "udp_27015")
        self.assertEqual(len(out.getvalue().splitlines()), 1)

    def test_retention(self):
        record(self.db, sample(1, 1), None)
        record(self.db, sample(86402, 2), None)
        self.assertEqual(
            self.db.execute("SELECT ts FROM samples").fetchall(), [(86402,)]
        )

    def test_unmanaged_table_is_not_a_sample(self):
        with self.assertRaises(ValueError):
            snapshot({"nftables": [{"table": {"handle": 1}}]})


class PanelTests(unittest.TestCase):
    def test_future_row_does_not_hide_recent_data(self):
        with (
            tempfile.TemporaryDirectory() as folder,
            patch("monitor.server.STATE", Path(folder)),
        ):
            db = sqlite3.connect(Path(folder) / "history.db")
            try:
                db.execute("CREATE TABLE samples(ts INTEGER PRIMARY KEY, payload TEXT)")
                now = int(time.time())
                record(db, sample(now + 900, 2), None)
                record(db, sample(now, 1), None)
                self.assertEqual(history(1)[0]["matched"], 1)
            finally:
                db.close()


class AlertTests(unittest.TestCase):
    def test_sustained_alert_and_lower_recovery(self):
        state = AlertState(100, recovery=60, hold_seconds=10)
        messages = []
        for now, rate in [
            (0, 120),
            (5, 30),
            (10, 140),
            (15, 125),
            (20, 110),
            (325, 80),
            (335, 75),
        ]:
            state.update({"mode": "observe", "excess_pps": rate}, now, messages.append)
        self.assertEqual(len(messages), 1)
        for now in [340, 345, 350]:
            state.update({"mode": "observe", "excess_pps": 55}, now, messages.append)
        self.assertEqual(len(messages), 2)

    def test_invalid_recovery(self):
        with self.assertRaises(ValueError):
            AlertState(100, recovery=110)

    def test_threshold_cooldown_and_recovery(self):
        state = AlertState(100)
        events = []
        for now, rate in [
            (0, None),
            (1, 99),
            (2, 100),
            (3, 150),
            (10, 0),
            (305, None),
            (310, 0),
        ]:
            state.update({"mode": "observe", "excess_pps": rate}, now, events.append)
        self.assertEqual(len(events), 2)
        self.assertIn("Threshold exceeded", events[0])
        self.assertIn("Recovered", events[1])

    def test_retry_after_delivery_error(self):
        state = AlertState(10)
        data = {"mode": "enforce", "excess_pps": 14}
        delivery = Mock(side_effect=[OSError(), None])
        with self.assertRaises(OSError):
            state.update(data, 0, delivery)
        self.assertFalse(state.active)
        state.update(data, 10, delivery)
        state.update(data, 31, delivery)
        self.assertEqual(delivery.call_count, 2)
        self.assertTrue(state.active)
