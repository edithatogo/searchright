"""Preserve exact historical prompts without admitting new unformatted text."""

from __future__ import annotations

import hashlib
import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "validate_repository_frozen_text", ROOT / "scripts/validate_repository.py"
)
assert SPEC is not None and SPEC.loader is not None
VALIDATOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VALIDATOR)


class FrozenTextHygieneTests(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        for name in VALIDATOR.FROZEN_TEXT_WITHOUT_FINAL_NEWLINE:
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((ROOT / name).read_bytes())
        for name, value in (("ROOT", self.root), ("ERRORS", []), ("CHECKS", {})):
            scope = patch.object(VALIDATOR, name, value)
            scope.start()
            self.addCleanup(scope.stop)
        self.frozen = self.root / next(iter(VALIDATOR.FROZEN_TEXT_WITHOUT_FINAL_NEWLINE))

    def errors(self) -> list[str]:
        VALIDATOR.validate_text_hygiene()
        return VALIDATOR.ERRORS

    def test_exact_historical_bytes_pass_without_rewriting(self) -> None:
        self.assertFalse(self.frozen.read_bytes().endswith(b"\n"))
        self.assertEqual(self.errors(), [])
        self.assertEqual(VALIDATOR.CHECKS["text_files_hygiene_checked"], 2)

    def test_changed_frozen_bytes_fail(self) -> None:
        self.frozen.write_bytes(self.frozen.read_bytes() + b" changed")
        self.assertTrue(any("frozen historical text changed:" in x for x in self.errors()))

    def test_adding_a_newline_does_not_rewrite_historical_identity(self) -> None:
        self.frozen.write_bytes(self.frozen.read_bytes() + b"\n")
        self.assertTrue(any("frozen historical text changed:" in x for x in self.errors()))

    def test_missing_frozen_file_fails(self) -> None:
        self.frozen.unlink()
        self.assertTrue(any("frozen historical text changed:" in x for x in self.errors()))

    def test_same_bytes_at_an_unreviewed_path_still_require_newline(self) -> None:
        (self.root / "unreviewed.txt").write_bytes(self.frozen.read_bytes())
        self.assertIn("text file lacks final newline: unreviewed.txt", self.errors())

    def test_new_file_in_historical_directory_still_requires_newline(self) -> None:
        extra = self.frozen.with_name("later-prompt.txt")
        extra.write_text("A new prompt", encoding="utf-8")
        self.assertIn(
            f"text file lacks final newline: {extra.relative_to(self.root).as_posix()}",
            self.errors(),
        )

    def test_ordinary_newline_terminated_text_passes(self) -> None:
        (self.root / "ordinary.txt").write_text("Ordinary source text\n", encoding="utf-8")
        self.assertEqual(self.errors(), [])

    def test_exact_identity_does_not_waive_other_hygiene(self) -> None:
        content = ("TO" + "DO" + " review ").encode()
        self.frozen.write_bytes(content)
        identities = dict(VALIDATOR.FROZEN_TEXT_WITHOUT_FINAL_NEWLINE)
        identities[self.frozen.relative_to(self.root).as_posix()] = hashlib.sha256(content).hexdigest()
        with patch.object(VALIDATOR, "FROZEN_TEXT_WITHOUT_FINAL_NEWLINE", identities):
            errors = self.errors()
        self.assertTrue(any("trailing whitespace" in x for x in errors))
        self.assertTrue(any("unresolved placeholder" in x for x in errors))


if __name__ == "__main__":
    unittest.main()
