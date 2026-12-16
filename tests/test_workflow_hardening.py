"""Regression coverage for caller/callee workflow timeout ownership."""

from __future__ import annotations

import contextlib
import copy
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import yaml

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "check_workflow_hardening", ROOT / "scripts" / "check_workflow_hardening.py"
)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
CALLER = yaml.safe_load(
    (ROOT / ".github/workflows/offline-ai-security.yml").read_text(encoding="utf-8")
)


class WorkflowHardeningTests(unittest.TestCase):
    def check(self, workflow: dict) -> tuple[int, dict]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "fixture.yml").write_text(yaml.safe_dump(workflow), encoding="utf-8")
            output = io.StringIO()
            with patch.object(MODULE, "WORKFLOWS", root), contextlib.redirect_stdout(output):
                result = MODULE.main()
            return result, json.loads(output.getvalue())

    def test_reviewed_caller_uses_callee_timeout(self) -> None:
        result, receipt = self.check(copy.deepcopy(CALLER))
        self.assertEqual(result, 0, receipt["errors"])
        self.assertEqual(receipt["jobs_checked"], 1)

    def test_caller_rejects_execution_fields(self) -> None:
        for name, value in {
            "timeout-minutes": 45,
            "runs-on": "ubuntu-latest",
            "steps": [],
            "env": {},
            "environment": "protected",
        }.items():
            with self.subTest(field=name):
                workflow = copy.deepcopy(CALLER)
                workflow["jobs"]["offline-ai-security"][name] = value
                result, receipt = self.check(workflow)
                self.assertEqual(result, 1)
                self.assertTrue(any(name in error for error in receipt["errors"]))

    def test_unreviewed_and_floating_callees_fail_closed(self) -> None:
        original = CALLER["jobs"]["offline-ai-security"]["uses"]
        for reference in [
            original.rsplit("@", 1)[0] + "@main",
            original.rsplit("@", 1)[0] + "@" + "0" * 40,
            "./.github/workflows/unreviewed.yml",
            None,
        ]:
            with self.subTest(reference=reference):
                workflow = copy.deepcopy(CALLER)
                workflow["jobs"]["offline-ai-security"]["uses"] = reference
                result, receipt = self.check(workflow)
                self.assertEqual(result, 1)
                self.assertTrue(receipt["errors"])

    def test_runner_job_requires_positive_integer_timeout(self) -> None:
        for timeout in [None, 0, -1, True, "15", 15]:
            with self.subTest(timeout=timeout):
                job = {"runs-on": "ubuntu-latest", "steps": []}
                if timeout is not None:
                    job["timeout-minutes"] = timeout
                result, receipt = self.check({"jobs": {"build": job}})
                self.assertEqual(result, 0 if type(timeout) is int and timeout == 15 else 1)
                if result:
                    self.assertTrue(any("timeout-minutes" in error for error in receipt["errors"]))

    def test_callee_review_does_not_bypass_write_protection(self) -> None:
        workflow = copy.deepcopy(CALLER)
        workflow["jobs"]["offline-ai-security"]["permissions"] = {"contents": "write"}
        result, receipt = self.check(workflow)
        self.assertEqual(result, 1)
        self.assertTrue(any("protected environment" in error for error in receipt["errors"]))
        self.assertTrue(any("excluded from pull requests" in error for error in receipt["errors"]))


if __name__ == "__main__":
    unittest.main()
