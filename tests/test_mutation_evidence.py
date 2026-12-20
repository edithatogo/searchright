"""Boundary regressions for pinned cargo-mutants JSON and complete CI shards."""

from __future__ import annotations

from contextlib import redirect_stdout
import copy
import io
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock

import yaml

from scripts import check_mutation_evidence as evidence

ROOT = Path(__file__).resolve().parents[1]
COMMIT = "1" * 40


def mutant(index):
    # Native 27.1.0 Mutant serialization; function=None is valid for const expressions.
    return {"name": f"src/lib.rs:{index + 1}:1: replace + with -", "package": "fixture",
            "file": "src/lib.rs", "function": None,
            "span": {"start": {"line": index + 1, "column": 1},
                     "end": {"line": index + 1, "column": 2}},
            "replacement": "-", "genre": "BinaryOperator",
            "diff": f"--- src/lib.rs\n+++ src/lib.rs\n@@\n-const N{index}: i32 = 1 + 1;\n+const N{index}: i32 = 1 - 1;\n"}


def phase(name, status):
    return {"phase": name, "duration": 0.25, "process_status": status,
            "argv": ["cargo", "test", "--package", "fixture"]}


class MutationEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.full = [mutant(i) for i in range(5)]
        self.shard = self.root / "single"
        self.fixture(self.shard)

    def fixture(self, directory, shard=0, shards=2, attempt=1, full=None):
        full = self.full if full is None else full
        selected = full[shard::shards]
        directory.mkdir(parents=True, exist_ok=True)
        evidence.write_json(directory / "all-mutants.json", full)
        evidence.write_json(directory / "shard-mutants.json", selected)
        plan = {"schema_version": evidence.SCHEMA, "shard": shard, "shards": shards,
                "commit": COMMIT, "run_id": "123", "attempt": attempt,
                "cargo_mutants": "cargo-mutants 27.1.0",
                "rustc": "rustc 1.97.1 (fixture 2026-07-14)",
                "cargo": "cargo 1.97.1 (fixture 2026-06-30)",
                "cargo_lock_sha256": "a" * 64, "output_directory": str(directory),
                "command": evidence.command(shard, shards, directory),
                "inventory_sha256": evidence.digest(directory / "all-mutants.json"),
                "shard_sha256": evidence.digest(directory / "shard-mutants.json")}
        evidence.write_json(directory / "plan.json", plan)
        evidence.write_json(directory / "execution.json", {"command": plan["command"], "exit_code": 0})
        native = directory / "mutants.out"
        evidence.write_json(native / "mutants.json", selected)
        outcomes = [{"scenario": "Baseline", "summary": "Success", "log_path": "log/baseline.log",
                     "diff_path": None, "phase_results": [phase("Build", "Success"), phase("Test", "Success")]}]
        for index, item in enumerate(selected):
            outcomes.append({"scenario": {"Mutant": {key: value for key, value in item.items() if key != "diff"}},
                             "summary": "CaughtMutant", "log_path": f"log/{index}.log",
                             "diff_path": f"diff/{index}.diff",
                             "phase_results": [phase("Build", "Success"), phase("Test", {"Failure": 101})]})
        for item in outcomes:
            for key in ("log_path", "diff_path"):
                if item[key]:
                    path = native / item[key]
                    path.parent.mkdir(exist_ok=True)
                    path.write_text("native fixture evidence\n")
        document = {"outcomes": outcomes, "total_mutants": len(selected), "caught": len(selected),
                    "missed": 0, "timeout": 0, "unviable": 0, "success": 0,
                    "start_time": "2026-12-17T00:00:00Z", "end_time": "2026-12-17T00:01:00Z",
                    "cargo_mutants_version": "27.1.0"}
        evidence.write_json(native / "outcomes.json", document)
        return directory

    def read_outcomes(self, directory=None):
        return evidence.read_json((directory or self.shard) / "mutants.out/outcomes.json")

    def write_outcomes(self, value, directory=None):
        evidence.write_json((directory or self.shard) / "mutants.out/outcomes.json", value)

    def failed(self, needle, directory=None):
        result = evidence.assess(directory or self.shard)
        self.assertEqual(result["status"], "failed", result)
        self.assertIn(needle, " ".join(result["errors"]))
        return result

    def bundle(self, shard, attempt=1, full=None):
        result = self.root / f"mutation-result-shard-{shard}-attempt-{attempt}"
        self.fixture(result, shard=shard, attempt=attempt, full=full)
        plan = self.root / f"mutation-plan-shard-{shard}-attempt-{attempt}"
        plan.mkdir()
        for name in ("plan.json", "all-mutants.json", "shard-mutants.json"):
            shutil.copyfile(result / name, plan / name)
        return plan, result

    def aggregate(self, attempt=1, matrix_result="success"):
        return evidence.aggregate(self.root, shards=2, commit=COMMIT, run_id="123",
                                  attempt=attempt, matrix_result=matrix_result)

    def test_complete_native_result_passes(self):
        result = evidence.assess(self.shard)
        self.assertEqual(result["status"], "passed", result)
        self.assertTrue(result["evidence_complete"])
        self.assertEqual(result["completed"], 3)

    def test_command_keeps_workspace_baseline_and_every_mutant(self):
        self.assertEqual(evidence.command(3, 32, Path("target/evidence")),
                         ["cargo", "mutants", "--workspace", "--no-shuffle", "--sharding", "round-robin",
                          "--shard", "3/32", "--baseline=run", "--timeout", "120", "--jobs", "2",
                          "--output", "target/evidence"])

    def test_preparation_lists_full_inventory_before_shard(self):
        directory = self.root / "prepared"
        calls = []

        def capture(argv):
            calls.append(argv)
            if argv == ["git", "rev-parse", "HEAD"]:
                return COMMIT
            if argv == ["cargo", "mutants", "--version"]:
                return "cargo-mutants 27.1.0"
            if argv == ["cargo", "--version"]:
                return "cargo 1.97.1 (fixture 2026-06-30)"
            if argv == ["rustc", "--version"]:
                return "rustc 1.97.1 (fixture 2026-07-14)"
            return json.dumps(self.full[1::2] if "--shard" in argv else self.full)

        with mock.patch.object(evidence, "capture", side_effect=capture):
            evidence.prepare(directory, shard=1, shards=2, commit=COMMIT, run_id="123", attempt=1)
        self.assertEqual(calls[-2], ["cargo", "mutants", "--workspace", "--no-shuffle", "--list", "--json"])
        self.assertEqual(calls[-1], calls[-2] + ["--sharding", "round-robin", "--shard", "1/2"])
        self.assertEqual(len(evidence.inventory(directory / "all-mutants.json")), 5)

    def test_run_preserves_timeout_failure(self):
        plan = evidence.read_json(self.shard / "plan.json")
        plan["cargo_lock_sha256"] = evidence.digest(ROOT / "Cargo.lock")
        evidence.write_json(self.shard / "plan.json", plan)
        with mock.patch.object(evidence, "capture", return_value=COMMIT), \
             mock.patch.object(evidence.subprocess, "run", return_value=subprocess.CompletedProcess([], 124)) as run:
            self.assertEqual(evidence.execute(self.shard), 124)
        self.assertEqual(run.call_args.args[0][:4], ["timeout", "--signal=INT", "--kill-after=30s", "45m"])
        self.assertEqual(evidence.read_json(self.shard / "execution.json")["exit_code"], 124)

    def test_native_nonzero_exit_cannot_be_hidden_by_complete_json(self):
        execution = evidence.read_json(self.shard / "execution.json")
        execution["exit_code"] = 124
        evidence.write_json(self.shard / "execution.json", execution)
        self.assertTrue(self.failed("native command failed")["evidence_complete"])

    def test_missing_outcome_is_not_hidden_by_summary_counts(self):
        document = self.read_outcomes()
        document["outcomes"].pop()
        self.write_outcomes(document)
        self.failed("exactly once")

    def test_duplicate_replacing_missing_outcome_is_rejected(self):
        document = self.read_outcomes()
        document["outcomes"][2] = copy.deepcopy(document["outcomes"][1])
        self.write_outcomes(document)
        self.failed("exactly once")

    def test_no_finish_marker_is_incomplete(self):
        document = self.read_outcomes()
        document["end_time"] = None
        self.write_outcomes(document)
        self.assertFalse(self.failed("did not finish")["evidence_complete"])

    def test_missing_or_duplicate_baseline_is_rejected(self):
        original = self.read_outcomes()
        for mutate in (lambda rows: rows[1:], lambda rows: rows + [copy.deepcopy(rows[0])]):
            with self.subTest(mutate=mutate):
                document = copy.deepcopy(original)
                document["outcomes"] = mutate(document["outcomes"])
                self.write_outcomes(document)
                self.failed("exactly one successful baseline")

    def test_failed_baseline_is_rejected(self):
        document = self.read_outcomes()
        document["outcomes"][0]["summary"] = "Failure"
        document["outcomes"][0]["phase_results"][-1]["process_status"] = {"Failure": 101}
        self.write_outcomes(document)
        self.failed("baseline failed")

    def test_survivors_and_timeouts_fail_even_with_exit_zero(self):
        original = self.read_outcomes()
        for summary, counter, status in (("MissedMutant", "missed", "Success"), ("Timeout", "timeout", "Timeout")):
            with self.subTest(summary=summary):
                document = copy.deepcopy(original)
                document["outcomes"][1]["summary"] = summary
                document["outcomes"][1]["phase_results"][-1]["process_status"] = status
                document["caught"] -= 1
                document[counter] += 1
                self.write_outcomes(document)
                self.assertTrue(self.failed("missed mutants")["evidence_complete"])

    def test_signalled_other_and_unclassified_failures_cannot_pass(self):
        original = self.read_outcomes()
        for status in ({"Signalled": 9}, "Other", {"Failure": 101}):
            with self.subTest(status=status):
                document = copy.deepcopy(original)
                document["outcomes"][1]["summary"] = "Failure"
                document["outcomes"][1]["phase_results"] = [phase("Build", status)]
                self.write_outcomes(document)
                self.failed("termination" if status != {"Failure": 101} else "unclassified")

    def test_caught_requires_a_failing_test(self):
        document = self.read_outcomes()
        document["outcomes"][1]["phase_results"] = [phase("Build", {"Failure": 101})]
        self.write_outcomes(document)
        self.failed("invalid caught outcome")

    def test_unviable_matches_native_build_failure_semantics(self):
        document = self.read_outcomes()
        document["outcomes"][1]["summary"] = "Unviable"
        document["outcomes"][1]["phase_results"] = [phase("Build", {"Failure": 101})]
        document["caught"] -= 1
        document["unviable"] = 1
        self.write_outcomes(document)
        self.assertEqual(evidence.assess(self.shard)["status"], "passed")

    def test_summary_counters_are_recomputed(self):
        document = self.read_outcomes()
        document["caught"] = 0
        self.write_outcomes(document)
        self.failed("inconsistent caught")

    def test_malformed_or_missing_outcomes_fail(self):
        path = self.shard / "mutants.out/outcomes.json"
        path.write_text('{"outcomes":[')
        self.failed("JSONDecodeError")
        path.unlink()
        self.failed("FileNotFoundError")

    def test_duplicate_json_keys_are_rejected(self):
        path = self.shard / "mutants.out/outcomes.json"
        path.write_text('{"missed": 1, "missed": 0}')
        self.failed("duplicate JSON key")

    def test_missing_raw_log_or_diff_is_incomplete(self):
        for name in ("log/0.log", "diff/0.diff"):
            with self.subTest(name=name):
                path = self.shard / "mutants.out" / name
                original = path.read_bytes()
                path.unlink()
                self.failed("missing native evidence")
                path.write_bytes(original)

    def test_native_evidence_path_cannot_leave_output_directory(self):
        document = self.read_outcomes()
        document["outcomes"][1]["log_path"] = "../outside.log"
        self.write_outcomes(document)
        self.failed("invalid native evidence path")

    def test_native_tool_version_is_pinned(self):
        document = self.read_outcomes()
        document["cargo_mutants_version"] = "27.2.0"
        self.write_outcomes(document)
        self.failed("native output version changed")

    def test_shard_cannot_sample_its_inventory(self):
        selected = evidence.read_json(self.shard / "shard-mutants.json")[:1]
        evidence.write_json(self.shard / "shard-mutants.json", selected)
        plan = evidence.read_json(self.shard / "plan.json")
        plan["shard_sha256"] = evidence.digest(self.shard / "shard-mutants.json")
        evidence.write_json(self.shard / "plan.json", plan)
        self.failed("complete round-robin inventory")

    def test_plan_command_cannot_skip_the_baseline(self):
        plan = evidence.read_json(self.shard / "plan.json")
        plan["command"][plan["command"].index("--baseline=run")] = "--baseline=skip"
        evidence.write_json(self.shard / "plan.json", plan)
        self.failed("mutation command drift")

    def test_check_writes_a_failed_receipt_when_plan_is_missing(self):
        missing = self.root / "missing"
        with redirect_stdout(io.StringIO()):
            self.assertEqual(evidence.main(["check", "--directory", str(missing)]), 1)
        self.assertEqual(evidence.read_json(missing / "assessment.json")["status"], "failed")

    def test_aggregate_covers_every_mutant(self):
        self.bundle(0)
        self.bundle(1)
        result = self.aggregate()
        self.assertEqual(result["status"], "passed", result)
        self.assertEqual(result["total_planned"], 5)

    def test_aggregate_requires_result_artifacts_for_every_shard(self):
        self.bundle(0)
        _, result = self.bundle(1)
        shutil.rmtree(result)
        report = self.aggregate()
        self.assertEqual(report["status"], "failed")
        self.assertIn("missing plan or result", " ".join(report["errors"]))

    def test_aggregate_rejects_a_failed_matrix_even_with_all_receipts(self):
        self.bundle(0)
        self.bundle(1)
        self.assertEqual(self.aggregate(matrix_result="failure")["status"], "failed")

    def test_aggregate_requires_same_complete_inventory(self):
        self.bundle(0)
        changed = copy.deepcopy(self.full)
        changed[4]["replacement"] = "*"
        self.bundle(1, full=changed)
        report = self.aggregate()
        self.assertIn("same complete inventory", " ".join(report["errors"]))

    def test_aggregate_rejects_cross_revision_or_run_artifacts(self):
        for field, value in (("commit", "2" * 40), ("run_id", "999")):
            with self.subTest(field=field):
                for path in self.root.glob("mutation-*"):
                    shutil.rmtree(path)
                self.bundle(0)
                plan, result = self.bundle(1)
                for directory in (plan, result):
                    document = evidence.read_json(directory / "plan.json")
                    document[field] = value
                    evidence.write_json(directory / "plan.json", document)
                self.assertIn("another revision or run", " ".join(self.aggregate()["errors"]))

    def test_rerun_selects_latest_same_revision_per_shard(self):
        self.bundle(0)
        self.bundle(1)
        self.bundle(0, attempt=2)
        report = self.aggregate(attempt=2)
        self.assertEqual(report["status"], "passed", report)
        self.assertEqual(report["selected_attempts"], {"0": 2, "1": 1})

    def test_partial_newer_attempt_cannot_fall_back_to_old_pass(self):
        self.bundle(0)
        self.bundle(1)
        _, result = self.bundle(0, attempt=2)
        shutil.rmtree(result)
        report = self.aggregate(attempt=2)
        self.assertIn("shard 0 attempt 2: missing", " ".join(report["errors"]))

    def test_superseded_malformed_earlier_attempt_is_ignored_after_valid_rerun(self):
        bad_dir = self.root / "mutation-result-shard-0-attempt-1"
        bad_dir.mkdir()
        # Simulate inventory discovery failing before plan.json was written.
        self.bundle(1)
        self.bundle(0, attempt=2)
        report = self.aggregate(attempt=2)
        self.assertEqual(report["status"], "passed", report)
        self.assertEqual(report["selected_attempts"], {"0": 2, "1": 1})

    def test_malformed_latest_attempt_fails_without_fallback(self):
        self.bundle(0, attempt=1)
        self.bundle(1, attempt=1)
        bad_plan = self.root / "mutation-plan-shard-0-attempt-2"
        bad_result = self.root / "mutation-result-shard-0-attempt-2"
        bad_plan.mkdir()
        bad_result.mkdir()
        report = self.aggregate(attempt=2)
        self.assertEqual(report["status"], "failed", report)
        self.assertEqual(report["selected_attempts"], {"0": 2, "1": 1})

    def test_aggregate_rechecks_raw_outcomes_instead_of_trusting_assessment(self):
        _, directory = self.bundle(0)
        self.bundle(1)
        document = self.read_outcomes(directory)
        document["end_time"] = None
        self.write_outcomes(document, directory)
        evidence.write_json(directory / "assessment.json", {"status": "passed"})
        self.assertIn("did not finish", " ".join(self.aggregate()["errors"]))


class MutationWorkflowTests(unittest.TestCase):
    def test_matrix_and_aggregate_have_one_complete_denominator(self):
        workflow = yaml.safe_load((ROOT / ".github/workflows/nightly.yml").read_text())
        job = workflow["jobs"]["mutation"]
        self.assertEqual(job["strategy"]["matrix"]["shard"], list(range(32)))
        self.assertEqual(job["env"]["MUTATION_SHARDS"], "32")
        aggregate = workflow["jobs"]["mutation-evidence"]
        self.assertIn("--shards 32", "\n".join(step.get("run", "") for step in aggregate["steps"]))
        self.assertEqual(aggregate["needs"], "mutation")
        self.assertEqual(aggregate["if"], "always()")

    def test_failure_and_artifact_gates_are_retained(self):
        workflow = yaml.safe_load((ROOT / ".github/workflows/nightly.yml").read_text())
        for key in ("mutation", "mutation-evidence"):
            job = workflow["jobs"][key]
            self.assertNotIn("continue-on-error", job)
            for step in job["steps"]:
                self.assertNotIn("continue-on-error", step)
                if step.get("uses", "").startswith("actions/upload-artifact@"):
                    self.assertEqual(step["with"]["if-no-files-found"], "error")
        self.assertIs(workflow["jobs"]["mutation"]["strategy"]["fail-fast"], False)


if __name__ == "__main__":
    unittest.main()
