"""Adversarial tests for review-bundle filesystem and archive boundaries."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "searchright_review_bundle", ROOT / "scripts" / "review_bundle.py"
)
if SPEC is None or SPEC.loader is None:  # pragma: no cover - import bootstrap guard
    raise RuntimeError("could not load review_bundle.py")
review_bundle = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = review_bundle
SPEC.loader.exec_module(review_bundle)


class ReviewBundleSecurityTests(unittest.TestCase):
    @staticmethod
    def write_manifest(root: Path, manifest: object) -> Path:
        archive_path = root / "shape.srpack"
        with zipfile.ZipFile(archive_path, "w") as archive:
            archive.writestr(
                review_bundle.zip_info("manifest.json"), json.dumps(manifest)
            )
        return archive_path

    @staticmethod
    def manifest_with_policy() -> dict[str, object]:
        return {
            "schema_version": review_bundle.SCHEMA_VERSION,
            "format_version": review_bundle.FORMAT_VERSION,
            "entries": [{}],
            "policy": {
                "max_files": 1,
                "max_total_bytes": 4096,
                "max_file_bytes": 4096,
            },
        }

    def test_manifest_root_requires_an_object(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-shape-") as value:
            for manifest in (None, [], "text", 1, True):
                with self.subTest(manifest=manifest):
                    bundle = self.write_manifest(Path(value), manifest)
                    receipt = review_bundle.verify(bundle)
                    self.assertEqual(receipt["status"], "failed")
                    self.assertIsNone(receipt["manifest"])
                    self.assertEqual(receipt["entries_checked"], 0)
                    self.assertIn("bundle manifest must be an object", receipt["errors"])

    def test_manifest_policy_requires_an_object(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-shape-") as value:
            for policy in (None, [], "text", 1, True):
                with self.subTest(policy=policy):
                    manifest = self.manifest_with_policy()
                    manifest["policy"] = policy
                    bundle = self.write_manifest(Path(value), manifest)
                    receipt = review_bundle.verify(bundle)
                    self.assertEqual(receipt["status"], "failed")
                    self.assertIsNone(receipt["manifest"])
                    self.assertIn("manifest policy must be an object", receipt["errors"])

    def test_manifest_entries_require_a_nonempty_array(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-shape-") as value:
            for entries in (None, {}, "text", 1, True, []):
                with self.subTest(entries=entries):
                    manifest = self.manifest_with_policy()
                    manifest["entries"] = entries
                    bundle = self.write_manifest(Path(value), manifest)
                    receipt = review_bundle.verify(bundle)
                    self.assertEqual(receipt["status"], "failed")
                    self.assertIn(
                        "manifest entries must be a non-empty array", receipt["errors"]
                    )

    def test_manifest_entry_requires_an_object(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-shape-") as value:
            for entry in (None, [], "text", 1, True):
                with self.subTest(entry=entry):
                    manifest = self.manifest_with_policy()
                    manifest["entries"] = [entry]
                    bundle = self.write_manifest(Path(value), manifest)
                    receipt = review_bundle.verify(bundle)
                    self.assertEqual(receipt["status"], "failed")
                    self.assertIn("manifest entry must be an object", receipt["errors"])

    def test_source_wrapper_reports_shape_failures_without_tracebacks(self) -> None:
        malformed_policy = self.manifest_with_policy()
        malformed_policy["policy"] = []
        malformed_entry = self.manifest_with_policy()
        malformed_entry["entries"] = [None]
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-shape-") as value:
            for label, manifest in (
                ("manifest", []),
                ("policy", malformed_policy),
                ("entry", malformed_entry),
            ):
                with self.subTest(shape=label):
                    bundle = self.write_manifest(Path(value), manifest)
                    result = subprocess.run(
                        [
                            sys.executable,
                            str(ROOT / "scripts" / "verify_source_bundle.py"),
                            str(bundle),
                            "--evidence-path", "source/europe-pmc.json",
                            "--verifier", sys.executable,
                        ],
                        check=False,
                        capture_output=True,
                        text=True,
                        timeout=10,
                    )
                    self.assertEqual(result.returncode, 1)
                    self.assertEqual(result.stderr, "")
                    self.assertEqual(json.loads(result.stdout), {
                        "schema_version": "org.searchright.source-bundle-verification.candidate.v1",
                        "status": "failed",
                        "errors": ["source bundle verification did not complete successfully"],
                    })

    def test_plan_source_symlink_is_rejected_before_resolution(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-symlink-") as value:
            root = Path(value)
            target = root / "target.json"
            target.write_text("{}\n", encoding="utf-8")
            link = root / "link.json"
            try:
                link.symlink_to(target)
            except OSError as exc:
                self.skipTest(f"symlink creation unavailable on this platform: {exc}")
            with self.assertRaises(review_bundle.BundleError):
                review_bundle.resolve_plan_source(root, "link.json")

    def test_oversized_member_is_rejected_before_expansion(self) -> None:
        with tempfile.TemporaryDirectory(prefix="searchright-bundle-size-") as value:
            archive_path = Path(value) / "oversized.srpack"
            info = zipfile.ZipInfo("payload/oversized.bin")
            info.external_attr = 0o100644 << 16
            with zipfile.ZipFile(archive_path, "w", compression=zipfile.ZIP_STORED) as archive:
                archive.writestr(info, b"xx")

            original_limit = review_bundle.VERIFY_MAX_FILE_BYTES
            review_bundle.VERIFY_MAX_FILE_BYTES = 1
            try:
                receipt = review_bundle.verify(archive_path)
            finally:
                review_bundle.VERIFY_MAX_FILE_BYTES = original_limit
            self.assertEqual(receipt["status"], "failed")
            self.assertIn("archive member exceeds", " ".join(receipt["errors"]))


if __name__ == "__main__":
    unittest.main()
