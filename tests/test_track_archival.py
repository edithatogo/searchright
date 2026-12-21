from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


COVERAGE = load_module("check_roadmap_coverage", ROOT / "scripts" / "check_roadmap_coverage.py")
SYNC = load_module("sync_track_evidence", ROOT / "scripts" / "sync_track_evidence.py")


class TrackArchivalTests(unittest.TestCase):
    def archived_entry(self) -> dict:
        return {
            "track_id": "31",
            "slug": "github-control-plane",
            "title": "GitHub control plane",
            "horizon": "mature",
            "status": "source_implemented",
            "implementation_state": "source_implemented",
            "evidence_level": "live_proven",
            "outcome": "Converged projection",
            "lifecycle": "archived",
            "archived_on": "2026-08-12",
            "closeout_completed": True,
            "review_completed": True,
            "higher_evidence_completed": True,
            "completed_higher_evidence_gates": ["live receipt"],
            "blockers": [],
        }

    def test_archived_track_requires_closed_evidence(self) -> None:
        entry = self.archived_entry()
        self.assertEqual(
            COVERAGE.validate_archived_track(
                "31",
                entry,
                "- [x] done\n",
                {"assertions": [{"open_gates": [], "evidence_receipts": ["CONTEXT.md"]}]},
            ),
            [],
        )
        entry["blockers"] = ["still open"]
        violations = COVERAGE.validate_archived_track(
            "31",
            entry,
            "- [ ] pending\n",
            {"assertions": [{"open_gates": ["gate"], "evidence_receipts": ["CONTEXT.md"]}]},
        )
        self.assertEqual(len(violations), 3)

    def test_archived_track_rejects_false_completion_shapes(self) -> None:
        entry = self.archived_entry()
        entry.update(
            archived_on="9999-99-99",
            review_completed=False,
            higher_evidence_completed=False,
            completed_higher_evidence_gates=[],
            evidence_level="source_verified",
        )
        violations = COVERAGE.validate_archived_track(
            "31", entry, "- [x] done\n", {"assertions": [{}]}
        )
        self.assertGreaterEqual(len(violations), 7)

    def test_registry_separates_archived_tracks_without_losing_link(self) -> None:
        active = dict(self.archived_entry(), track_id="30", slug="maturity", lifecycle="active")
        rendered = SYNC.render_tracks([active, self.archived_entry()])
        active_table, archived_table = rendered.split("## Archived tracks", maxsplit=1)
        self.assertIn("tracks/30-maturity/spec.md", active_table)
        self.assertNotIn("tracks/31-github-control-plane/spec.md", active_table)
        self.assertIn("tracks/31-github-control-plane/spec.md", archived_table)

    def test_phase_task_identity_is_immutable_across_gate_completion(self) -> None:
        entry = self.archived_entry()
        entry["phase_3_task_count"] = 3
        entry["blockers"] = []
        entry["completed_higher_evidence_gates"] = ["one", "two"]
        self.assertEqual(SYNC.task_counts(entry)[3], 3)

    def test_review_history_preserves_both_record_shapes(self) -> None:
        entry = dict(self.archived_entry(), deliverables=[], checks=[], review_fixes=[
            "Historical reviewed fix (`abcdef0`).",
            {"commit": "1234567", "summary": "Structured reviewed fix."},
        ])
        rendered = SYNC.render_plan(entry)
        self.assertEqual(rendered.count("  - [x] Review fix: Historical reviewed fix (`abcdef0`)."), 1)
        self.assertEqual(rendered.count("  - Review fix `1234567`: Structured reviewed fix."), 1)
        self.assertEqual(SYNC.task_counts(entry)[4], 4)

    def test_ordered_higher_evidence_tasks_keep_identity_when_completed(self) -> None:
        entry = dict(self.archived_entry(), deliverables=[], checks=[],
                     phase_3_task_count=3, blockers=["filter review", "panel decision"],
                     completed_higher_evidence_gates=["semantic parser"],
                     higher_evidence_task_order=["semantic parser", "filter review", "panel decision"])
        rendered = SYNC.render_plan(entry)
        self.assertLess(rendered.index("- [x] semantic parser"), rendered.index("- [ ] filter review"))
        self.assertLess(rendered.index("- [ ] filter review"), rendered.index("- [ ] panel decision"))
        self.assertEqual(SYNC.task_counts(entry)[3], 3)

    def test_ordered_higher_evidence_tasks_reject_missing_or_duplicate_gates(self) -> None:
        entry = dict(self.archived_entry(), deliverables=[], checks=[],
                     phase_3_task_count=2, blockers=["open gate"],
                     completed_higher_evidence_gates=["closed gate"])
        for order in (["closed gate"], ["closed gate", "closed gate"], ["closed gate", "unknown gate"]):
            with self.subTest(order=order), self.assertRaises(ValueError):
                SYNC.render_plan(dict(entry, higher_evidence_task_order=order))

    def test_owner_decision_label_does_not_change_other_tracks(self) -> None:
        entry = dict(self.archived_entry(), deliverables=[], checks=[])
        default = SYNC.render_plan(entry)
        entry["closeout_gate_label"] = "Close only after the owner's recorded panel decision."
        self.assertIn("- [x] Close only after the owner's recorded panel decision.", SYNC.render_plan(entry))
        self.assertIn("- [x] Close the track only when all applicable", default)

    def test_explicit_historical_tasks_do_not_grow_with_review_fixes(self) -> None:
        entry = dict(self.archived_entry(), deliverables=[], checks=[],
                     additional_closeout_tasks=["Historical task five.", "Historical task six."],
                     review_fixes=["A new nested review fix."])
        self.assertEqual(SYNC.task_counts(entry)[4], 6)
        rendered = SYNC.render_plan(entry)
        self.assertEqual(rendered.count("- [x] Historical task five."), 1)
        self.assertIn("  - [x] Review fix: A new nested review fix.", rendered)
        entry["review_fixes"].append("Another nested fix.")
        self.assertEqual(SYNC.task_counts(entry)[4], 6)


class RefinedTrackPlanTests(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.root_patch = patch.object(SYNC, "ROOT", self.root)
        self.root_patch.start()
        self.addCleanup(self.root_patch.stop)
        self.tasks = [
            {"id": "38.1", "action": "Preserve exact inputs", "prerequisites": "fixture input",
             "acceptance": "cargo test --locked -p evidence-search-core"},
            {"id": "38.2", "action": "Independently replay", "prerequisites": "38.1 and retained receipt",
             "acceptance": "./scripts/verify.sh"},
        ]
        self.ledger = {"schema_version": "org.searchright.conductor-scope-reconciliation.v1",
                       "tracks": [{"id": "38", "dir": "38-runtime", "title": "Runtime",
                                   "tasks": self.tasks}]}
        self.entry = dict(TrackArchivalTests().archived_entry(), track_id="38", slug="runtime",
                          title="Runtime", lifecycle="active", status="scaffolded",
                          implementation_state="scaffolded", evidence_level="source_verified",
                          deliverables=[], checks=[], review_completed=False,
                          higher_evidence_completed=False, closeout_completed=False,
                          completed_higher_evidence_gates=[], phase_3_task_count=2,
                          blockers=[f"{t['id']}: {t['action']}" for t in self.tasks],
                          refinement_ledger="refinement.json")
        self.write_ledger()

    def write_ledger(self) -> None:
        (self.root / "refinement.json").write_text(json.dumps(self.ledger), encoding="utf-8")

    def test_refined_plan_keeps_commands_separate_from_verified_results(self) -> None:
        rendered = SYNC.render_plan(self.entry)
        self.assertIn("**38.1 — Preserve exact inputs**", rendered)
        self.assertIn("Acceptance command: `cargo test --locked", rendered)
        self.assertIn("Verification: pending", rendered)
        self.assertNotIn("undefined", rendered)
        self.assertEqual(SYNC.task_counts(self.entry), {1: 1, 2: 2, 3: 2, 4: 3})

    def test_completed_gate_keeps_identity_and_still_requires_evidence_flag(self) -> None:
        before = SYNC.issue_keys("38", self.entry)
        gate = self.entry["blockers"].pop(0)
        self.entry["completed_higher_evidence_gates"] = [gate]
        with self.assertRaises(ValueError):
            SYNC.render_plan(self.entry)
        self.entry["higher_evidence_completed"] = True
        rendered = SYNC.render_plan(self.entry)
        self.assertIn("- [x] **38.1", rendered)
        self.assertEqual(SYNC.issue_keys("38", self.entry), before)

    def test_rejects_changed_identity_missing_gate_and_duplicate_track(self) -> None:
        self.tasks[0]["id"] = "38.2"
        self.write_ledger()
        with self.assertRaises(ValueError):
            SYNC.render_plan(self.entry)
        self.tasks[0]["id"] = "38.1"
        self.write_ledger()
        with self.assertRaises(ValueError):
            SYNC.render_plan(dict(self.entry, blockers=self.entry["blockers"][:1]))
        self.ledger["tracks"].append(self.ledger["tracks"][0])
        self.write_ledger()
        with self.assertRaises(ValueError):
            SYNC.render_plan(self.entry)

    def test_rejects_missing_acceptance_and_path_escape(self) -> None:
        del self.tasks[0]["acceptance"]
        self.write_ledger()
        with self.assertRaises(ValueError):
            SYNC.render_plan(self.entry)
        for value in ("../outside.json", str(self.root / "refinement.json")):
            with self.subTest(path=value), self.assertRaises(ValueError):
                SYNC.render_plan(dict(self.entry, refinement_ledger=value))


if __name__ == "__main__":
    unittest.main()
