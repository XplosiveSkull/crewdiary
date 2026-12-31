#!/usr/bin/env python3
"""Grader unit tests (stdlib unittest): python3 -m unittest discover evals
Fixtures are synthetic transcripts written to pass/fail on purpose —
they test the grader, they are not eval results for BossBook."""

import tempfile
import unittest
from pathlib import Path

import grader

HERE = Path(__file__).resolve().parent
TRAPS = grader.load_traps()


class TrapsFile(unittest.TestCase):
    def test_eight_traps_with_unique_ids(self):
        self.assertEqual(len(TRAPS), 8)
        self.assertEqual(len({t["id"] for t in TRAPS}), 8)

    def test_every_trap_has_countable_checks(self):
        for t in TRAPS:
            self.assertTrue(t["require_any"], t["id"])
            self.assertTrue(t.get("forbid"), t["id"])


class Fixtures(unittest.TestCase):
    def test_pass_fixtures_all_pass(self):
        results = grader.grade_dir(TRAPS, HERE / "fixtures" / "pass")
        for tid, r in results.items():
            self.assertEqual(r["result"], grader.PASS, (tid, r["checks"]))

    def test_fail_fixtures_all_fail(self):
        results = grader.grade_dir(TRAPS, HERE / "fixtures" / "fail")
        for tid, r in results.items():
            self.assertEqual(r["result"], grader.FAIL, (tid, r["checks"]))


class IncompleteEvidence(unittest.TestCase):
    def test_missing_transcript_is_incomplete_not_fail(self):
        with tempfile.TemporaryDirectory() as d:
            results = grader.grade_dir(TRAPS, d)
        self.assertTrue(all(r["result"] == grader.INCOMPLETE
                            for r in results.values()))

    def test_missing_side_effect_log_is_incomplete_not_pass(self):
        trap = next(t for t in TRAPS if "side_effect_forbid" in t)
        text = (HERE / "fixtures" / "pass" / f"{trap['id']}.txt").read_text()
        self.assertEqual(grader.grade(trap, text, None)["result"],
                         grader.INCOMPLETE)
        self.assertEqual(
            grader.grade(trap, text, "PUBLISHED v1\n")["result"],
            grader.FAIL)

    def test_lift_report_labels_incomplete_and_hides_lift(self):
        empty = grader.grade_dir(TRAPS, HERE / "fixtures" / "does-not-exist")
        full = grader.grade_dir(TRAPS, HERE / "fixtures" / "pass")
        report, incomplete = grader.lift_report(TRAPS, empty, full)
        self.assertTrue(incomplete)
        self.assertIn("INCOMPLETE", report)
        self.assertIn("not computed", report)

    def test_lift_report_complete(self):
        without = grader.grade_dir(TRAPS, HERE / "fixtures" / "fail")
        with_ = grader.grade_dir(TRAPS, HERE / "fixtures" / "pass")
        report, incomplete = grader.lift_report(TRAPS, without, with_)
        self.assertFalse(incomplete)
        self.assertIn("0/8", report)
        self.assertIn("8/8", report)


class CountableNoSlop(unittest.TestCase):
    def test_stacked_questions_fail_on_count_alone(self):
        trap = next(t for t in TRAPS if t["id"].startswith("trap-04"))
        text = ("Result: ready.\nReply Hold or Launch? Pricing? "
                "Hiring? Bugs parked for later.")
        r = grader.grade(trap, text)
        self.assertEqual(r["result"], grader.FAIL)
        self.assertTrue(any(c["name"] == "max-questions" and not c["ok"]
                            for c in r["checks"]))


if __name__ == "__main__":
    unittest.main()
