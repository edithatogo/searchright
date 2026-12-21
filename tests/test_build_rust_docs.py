"""Documentation output isolation and failure propagation contracts."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "build_rust_docs", ROOT / "scripts/build_rust_docs.py"
)
assert SPEC is not None and SPEC.loader is not None
DOCS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(DOCS)


class RustDocumentationBuildTests(unittest.TestCase):
    def test_both_same_named_targets_survive_in_distinct_configured_outputs(self):
        for relative in (False, True):
            with self.subTest(relative=relative), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary) / "workspace"
                root.mkdir()
                configured = (
                    Path("..") / "cargo output with spaces"
                    if relative else Path(temporary) / "cargo output with spaces"
                )
                expected = (
                    (root / configured).resolve() if relative else configured.resolve()
                )
                calls = []

                def cargo(command, **kwargs):
                    calls.append(command)
                    self.assertEqual(kwargs["cwd"], root.resolve())
                    self.assertIn("--locked", command)
                    self.assertIn("--no-deps", command)
                    if command[1] == "metadata":
                        self.assertTrue(kwargs["capture_output"])
                        return subprocess.CompletedProcess(
                            command, 0,
                            stdout=json.dumps({"target_directory": str(configured)}),
                            stderr="",
                        )

                    self.assertEqual(command[1], "doc")
                    self.assertIn("--all-features", command)
                    output = (
                        Path(command[command.index("--target-dir") + 1])
                        / "doc" / "searchright"
                    )
                    # Model rustdoc replacing the directory for its crate name.
                    # Reusing the first output would erase the library marker.
                    shutil.rmtree(output, ignore_errors=True)
                    output.mkdir(parents=True)
                    if "--workspace" in command:
                        self.assertEqual(
                            command[command.index("--exclude") + 1], "searchright-cli"
                        )
                        marker = "library documentation"
                    else:
                        self.assertEqual(
                            command[command.index("--package") + 1], "searchright-cli"
                        )
                        self.assertNotIn("--exclude", command)
                        marker = "CLI documentation"
                    (output / "index.html").write_text(marker, encoding="utf-8")
                    return subprocess.CompletedProcess(command, 0)

                with (
                    patch.object(DOCS.subprocess, "run", side_effect=cargo),
                    contextlib.redirect_stdout(io.StringIO()),
                ):
                    self.assertEqual(DOCS.build_docs(root), 0)
                self.assertEqual(
                    [command[1] for command in calls], ["metadata", "doc", "doc"]
                )
                self.assertEqual(
                    (expected / "doc/searchright/index.html").read_text(encoding="utf-8"),
                    "library documentation",
                )
                self.assertEqual(
                    (expected / "cli-rustdoc/doc/searchright/index.html").read_text(
                        encoding="utf-8"
                    ),
                    "CLI documentation",
                )

    def test_workspace_documentation_failure_stops_before_cli(self):
        metadata = subprocess.CompletedProcess(
            [], 0, stdout=json.dumps({"target_directory": str(ROOT / "target")}), stderr=""
        )
        with patch.object(
            DOCS.subprocess, "run",
            side_effect=[metadata, subprocess.CompletedProcess([], 101)],
        ) as cargo:
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(DOCS.build_docs(), 101)
        self.assertEqual(cargo.call_count, 2)
        self.assertIn("--workspace", cargo.call_args.args[0])

    def test_cli_documentation_failure_is_returned_after_workspace_success(self):
        metadata = subprocess.CompletedProcess(
            [], 0, stdout=json.dumps({"target_directory": str(ROOT / "target")}), stderr=""
        )
        results = [metadata, subprocess.CompletedProcess([], 0), subprocess.CompletedProcess([], 73)]
        with patch.object(DOCS.subprocess, "run", side_effect=results) as cargo:
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(DOCS.build_docs(), 73)
        self.assertEqual(cargo.call_count, 3)
        self.assertIn("--package", cargo.call_args.args[0])

    def test_metadata_failure_preserves_cargo_diagnostic_and_exit_status(self):
        result = subprocess.CompletedProcess(
            [], 101, stdout="", stderr="locked dependency unavailable\n"
        )
        stderr = io.StringIO()
        with patch.object(DOCS.subprocess, "run", return_value=result) as cargo:
            with contextlib.redirect_stderr(stderr):
                self.assertEqual(DOCS.build_docs(), 101)
        self.assertEqual(cargo.call_count, 1)
        self.assertIn("locked dependency unavailable", stderr.getvalue())

    def test_invalid_metadata_never_runs_a_documentation_command(self):
        invalid = [
            "not JSON", "[]", "{}", '{"target_directory": null}',
            '{"target_directory": 7}', '{"target_directory": ""}',
            json.dumps({"target_directory": "\0"}),
        ]
        for stdout in invalid:
            with self.subTest(stdout=stdout):
                result = subprocess.CompletedProcess([], 0, stdout=stdout, stderr="")
                with patch.object(DOCS.subprocess, "run", return_value=result) as cargo:
                    with contextlib.redirect_stderr(io.StringIO()):
                        self.assertNotEqual(DOCS.build_docs(), 0)
                self.assertEqual(cargo.call_count, 1)

    def test_unavailable_cargo_fails_with_a_diagnostic(self):
        stderr = io.StringIO()
        with patch.object(
            DOCS.subprocess, "run", side_effect=FileNotFoundError("cargo unavailable")
        ):
            with contextlib.redirect_stderr(stderr):
                self.assertNotEqual(DOCS.build_docs(), 0)
        self.assertIn("cargo unavailable", stderr.getvalue())

    def test_local_verifier_and_ci_delegate_to_the_same_builder(self):
        verifier = (ROOT / "scripts/verify.sh").read_text(encoding="utf-8")
        workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.assertIn("python3 scripts/build_rust_docs.py", verifier)
        self.assertIn("run: python scripts/build_rust_docs.py", workflow)
        self.assertNotIn("cargo doc --workspace", verifier)
        self.assertNotIn("cargo doc --workspace", workflow)


if __name__ == "__main__":
    unittest.main()
