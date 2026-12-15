"""Verify beta aggregation without treating missing diary responses as inactivity."""

import unittest

from beta_report import COUNTS, summarize


def diary(participant, week, **counts):
    return {"participant": participant, "week": week, **dict.fromkeys(COUNTS, 0), **counts}


class BetaReportTest(unittest.TestCase):
    def setUp(self):
        self.data = {
            "cohort_start": "2026-12-01", "through": "2026-12-15", "participants": ["p01", "p02", "p03"],
            "diaries": [
                diary("p01", 0, visits=2, searches=2, useful_searches=1, spec_saves=1),
                diary("p02", 0, visits=1), diary("p03", 0, visits=1),
                diary("p01", 1, visits=1, repeat_matches=1, corrections=1, notifications_seen=2, notifications_useful=1),
                diary("p03", 1), diary("p01", 2, visits=1),
            ],
        }

    def test_excludes_partial_week_and_reports_missing_followups(self):
        report = summarize(self.data)
        self.assertTrue(report["partial_week_excluded"])
        baseline, followup = report["weeks"]
        self.assertEqual(baseline["totals"]["spec_saves"], 1)
        self.assertEqual(followup["totals"]["notifications_useful"], 1)
        self.assertEqual(followup["return"], {
            "active_in_week_zero": 3, "observed_returned": 1, "reported_no_visit": 1, "missing_followups": 1,
        })

    def test_rejects_duplicates_and_impossible_counts(self):
        self.data["diaries"].append(self.data["diaries"][0])
        with self.assertRaises(ValueError):
            summarize(self.data)
        self.data["diaries"].pop()
        self.data["diaries"][0]["useful_searches"] = 10
        with self.assertRaises(ValueError):
            summarize(self.data)


if __name__ == "__main__":
    unittest.main()
