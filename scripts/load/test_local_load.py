#!/usr/bin/env python3
"""Unit tests for the pure helpers in local_load.py (#123).

Run: python3 -m unittest discover -s scripts/load -v
"""

import unittest

from local_load import (
    Stats,
    auto_command,
    contention_report,
    extrapolate_per_table_hour,
    idle_report,
    is_loopback,
    percentile,
    summarize,
    tally_contention,
)


class PercentileTest(unittest.TestCase):
    def test_empty(self):
        self.assertIsNone(percentile([], 95))

    def test_nearest_rank(self):
        values = [float(n) for n in range(1, 101)]
        self.assertEqual(percentile(values, 50), 50.0)
        self.assertEqual(percentile(values, 95), 95.0)
        self.assertEqual(percentile(values, 99), 99.0)
        self.assertEqual(percentile(values, 100), 100.0)

    def test_single_value(self):
        self.assertEqual(percentile([7.5], 95), 7.5)


class SummarizeTest(unittest.TestCase):
    def test_empty(self):
        self.assertEqual(summarize([]), {"count": 0})

    def test_fields(self):
        summary = summarize([1.0, 2.0, 3.0, 4.0])
        self.assertEqual(summary["count"], 4)
        self.assertEqual(summary["mean_ms"], 2.5)
        self.assertEqual(summary["max_ms"], 4.0)


class StatsTest(unittest.TestCase):
    def test_error_accounting(self):
        stats = Stats()
        stats.record("ApplyCommand", 1.0, None)
        stats.record("ApplyCommand", 3.0, "failed_precondition")
        stats.record("GetSession", 0.5, None)
        report = stats.report()
        self.assertEqual(report["total_calls"], 3)
        self.assertEqual(report["total_errors"], 1)
        self.assertEqual(
            report["errors_by_code"], {"ApplyCommand:failed_precondition": 1}
        )
        self.assertEqual(report["methods"]["ApplyCommand"]["errors"], 1)
        self.assertEqual(report["methods"]["GetSession"]["error_rate"], 0.0)


class AutoCommandTest(unittest.TestCase):
    def view(self, legal, acting="2", viewer="2"):
        return {
            "viewerMemberId": viewer,
            "activeHand": {
                "handId": "hand-1",
                "actingMemberId": acting,
                "legalActions": legal,
            },
        }

    def test_not_acting(self):
        legal = [{"playCards": {"eligibleCards": [{"rank": 2}]}}]
        self.assertIsNone(auto_command(self.view(legal, acting="3")))
        self.assertIsNone(auto_command({"viewerMemberId": "2"}))

    def test_pass_takes_min_cards(self):
        cards = [{"rank": n} for n in range(5)]
        legal = [
            {"passCards": {"eligibleCards": cards, "minCards": 3,
                           "maxCards": 3}}
        ]
        command = auto_command(self.view(legal))
        self.assertEqual(
            command["act"]["hearts"]["passCards"]["cards"], cards[:3]
        )

    def test_play_takes_first_card(self):
        card = {"rank": "RANK_TWO", "suit": "SUIT_CLUBS"}
        legal = [{"playCards": {"eligibleCards": [card]}}]
        command = auto_command(self.view(legal))
        self.assertEqual(command["act"]["hearts"]["playCard"], card)
        self.assertEqual(command["act"]["handId"], "hand-1")


class ContentionTest(unittest.TestCase):
    def test_tally_one_winner(self):
        tally = tally_contention(
            [None, "failed_precondition", "failed_precondition", "aborted"]
        )
        self.assertEqual(tally["attempts"], 4)
        self.assertEqual(tally["winners"], 1)
        self.assertEqual(tally["rejected"], 3)
        self.assertEqual(
            tally["errors_by_code"],
            {"aborted": 1, "failed_precondition": 2},
        )

    def test_tally_empty_and_all_rejected(self):
        self.assertEqual(tally_contention([])["winners"], 0)
        self.assertEqual(tally_contention(["aborted"])["rejected"], 1)

    def test_report_counts_exactly_one_winner_rounds(self):
        rounds = [
            [None, "failed_precondition"],
            [None, None],  # two winners: unhealthy
            ["aborted", "aborted"],  # no winner: unhealthy
        ]
        report = contention_report(rounds, [1.0, 2.0, 3.0], threads=2)
        self.assertEqual(report["threads"], 2)
        self.assertEqual(report["rounds"], 3)
        self.assertEqual(report["attempts"], 6)
        self.assertEqual(report["winners"], 3)
        self.assertEqual(report["rounds_with_exactly_one_winner"], 1)
        self.assertEqual(report["attempt_latency"]["count"], 3)


class IdleTest(unittest.TestCase):
    def test_extrapolation(self):
        # 80 requests over 4 tables in 10 s = 2/table/s = 7200/table-hour.
        self.assertEqual(extrapolate_per_table_hour(80, 4, 10.0), 7200.0)
        # One poller at 1 s intervals for an hour is 3600 requests.
        self.assertEqual(extrapolate_per_table_hour(3600, 1, 3600.0), 3600.0)

    def test_extrapolation_degenerate(self):
        self.assertIsNone(extrapolate_per_table_hour(10, 0, 10.0))
        self.assertIsNone(extrapolate_per_table_hour(10, 2, 0.0))

    def test_idle_report(self):
        report = idle_report(
            total_requests=80,
            errors=2,
            tables=4,
            pollers_per_table=1,
            duration_s=10.0,
            latencies_ms=[1.0, 2.0, 3.0],
        )
        self.assertEqual(report["requests_per_table_per_s"], 2.0)
        self.assertEqual(report["requests_per_idle_table_hour"], 7200.0)
        self.assertEqual(report["error_rate"], 0.025)
        self.assertEqual(report["latency"]["p50_ms"], 2.0)

    def test_idle_report_no_requests(self):
        report = idle_report(0, 0, 2, 1, 5.0, [])
        self.assertEqual(report["error_rate"], 0.0)
        self.assertEqual(report["requests_per_idle_table_hour"], 0.0)
        self.assertEqual(report["latency"], {"count": 0})


class LoopbackTest(unittest.TestCase):
    def test_loopback_hosts(self):
        self.assertTrue(is_loopback("http://127.0.0.1:8080"))
        self.assertTrue(is_loopback("http://localhost:8080"))
        self.assertFalse(is_loopback("https://staging.example.com"))


if __name__ == "__main__":
    unittest.main()
