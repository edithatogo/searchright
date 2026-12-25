#!/usr/bin/env python3
"""Exercise repository validation scope using real local Git submodules."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("repository_scope_validator", ROOT / "scripts/validate_repository.py")
VALIDATOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VALIDATOR)


class RepositoryFileScopeTests(unittest.TestCase):
    """Git ownership must not become a name-based first-party exclusion."""

    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "repository"
        self.upstream = Path(self.temporary.name) / "upstream"
        for directory in (self.root, self.upstream):
            directory.mkdir()
            self.git("init", "--quiet", cwd=directory)
        (self.upstream / "template.md").write_text("Upstream template. \n", encoding="utf-8")
        self.git("add", "template.md", cwd=self.upstream)
        self.git("commit", "--quiet", "-m", "Upstream fixture", cwd=self.upstream)

    def git(self, *arguments: str, cwd: Path | None = None, input: str | None = None) -> str:
        return subprocess.run(
            ["git", "-c", "init.defaultBranch=main", "-c", "user.name=Scope fixture",
             "-c", "user.email=scope@example.invalid", *arguments],
            cwd=cwd or self.root, input=input, text=True, capture_output=True, check=True,
        ).stdout

    def write(self, name: str, content: str = "Local source. \n") -> Path:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def add_submodule(self, path: str = ".agents/plugins/conductor") -> str:
        self.git(
            "-c", "protocol.file.allow=always", "submodule", "add", "--quiet",
            "--name", "fixture", str(self.upstream), path,
        )
        return path

    def files(self) -> set[str]:
        with mock.patch.object(VALIDATOR, "ROOT", self.root):
            return {path.relative_to(self.root).as_posix() for path in VALIDATOR.repository_files()}

    def hygiene_errors(self) -> list[str]:
        with (
            mock.patch.object(VALIDATOR, "ROOT", self.root),
            mock.patch.object(VALIDATOR, "ERRORS", []),
            mock.patch.object(VALIDATOR, "CHECKS", {}),
        ):
            VALIDATOR.validate_text_hygiene()
            return list(VALIDATOR.ERRORS)

    def test_registered_gitlink_excludes_only_its_descendants(self) -> None:
        submodule = self.add_submodule()
        owned = (
            ".agents/skills/conductor-review/SKILL.md",
            ".agents/plugins/conductor-lookalike/README.md",
            "third_party/maintained/SOURCE.md",
            "nested/src.rs",
        )
        for name in owned:
            self.write(name)
        self.write("nested/.git", "gitdir: unavailable\n")
        with (self.root / ".gitmodules").open("a", encoding="utf-8") as stream:
            stream.write("# Locally maintained registration. \n")
        self.git("add", ".gitmodules", *owned)

        files = self.files()
        self.assertNotIn(f"{submodule}/template.md", files)
        self.assertTrue({".gitmodules", *owned}.issubset(files))
        failures = self.hygiene_errors()
        self.assertGreaterEqual(len(failures), len(owned))
        for name in (".gitmodules", *owned):
            self.assertTrue(any(f"trailing whitespace in {name}:" in failure for failure in failures))

    def test_registration_cannot_hide_a_regular_tracked_directory(self) -> None:
        name = ".agents/plugins/ordinary"
        self.write(".gitmodules", f'[submodule "ordinary"]\n\tpath = {name}\n\turl = ../upstream\n')
        self.write(f"{name}/source.md")
        self.git("add", ".gitmodules", name)
        self.assertIn(f"{name}/source.md", self.files())
        self.assertTrue(any(f"{name}/source.md" in failure for failure in self.hygiene_errors()))

    def test_missing_or_invalid_registration_retains_gitlink_files(self) -> None:
        submodule = self.add_submodule()
        modules = self.root / ".gitmodules"
        for content in (None, "[broken configuration\n", "# No registration.\n"):
            with self.subTest(content=content):
                if content is None:
                    modules.unlink()
                else:
                    modules.write_text(content, encoding="utf-8")
                self.assertIn(f"{submodule}/template.md", self.files())

    def test_unmerged_gitlink_does_not_establish_an_exclusion(self) -> None:
        submodule = self.add_submodule()
        commit = self.git("rev-parse", "HEAD", cwd=self.upstream).strip()
        self.git("update-index", "--force-remove", "--", submodule)
        self.git(
            "update-index", "--index-info",
            input=f"160000 {commit} 2\t{submodule}\n160000 {commit} 3\t{submodule}\n",
        )
        self.assertIn(f"{submodule}/template.md", self.files())

    def test_git_errors_retain_wider_file_scope(self) -> None:
        submodule = self.add_submodule()
        for failure in (
            FileNotFoundError("Git unavailable"),
            subprocess.CalledProcessError(128, ["git"]),
            subprocess.TimeoutExpired(["git"], 5),
        ):
            with self.subTest(failure=type(failure).__name__), mock.patch.object(
                VALIDATOR.subprocess, "run", side_effect=failure,
            ):
                self.assertIn(f"{submodule}/template.md", self.files())

    def test_gitlink_path_with_spaces_keeps_its_exact_boundary(self) -> None:
        submodule = self.add_submodule(".agents/plugins/tool with spaces")
        lookalike = f"{submodule}-local/source.md"
        self.write(lookalike)
        self.assertNotIn(f"{submodule}/template.md", self.files())
        self.assertIn(lookalike, self.files())


class ConductorWorkflowOrderTests(unittest.TestCase):
    def test_pinned_checkout_precedes_all_static_validation(self) -> None:
        workflow = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))
        steps = workflow["jobs"]["static-contracts"]["steps"]
        bootstrap = [
            index for index, step in enumerate(steps)
            if "git submodule update --init --checkout -- .agents/plugins/conductor" in step.get("run", "")
        ]
        self.assertGreaterEqual(len(bootstrap), 1)
        self.assertIn("upstream.lock.json", steps[bootstrap[0]]["run"])
        for command in ("python -m unittest discover -s tests\n", "python scripts/run_static_harness.py"):
            validations = [index for index, step in enumerate(steps) if command in step.get("run", "")]
            self.assertEqual(len(validations), 1)
            self.assertLess(bootstrap[0], validations[0])


if __name__ == "__main__":
    unittest.main()
