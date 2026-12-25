#!/usr/bin/env python3
"""Build workspace and CLI Rust documentation without colliding output names."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def build_docs(root: Path = ROOT) -> int:
    """Retain both documentation targets and propagate every Cargo failure."""
    root = root.resolve()
    try:
        metadata = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        )
        if metadata.returncode != 0:
            print("Cargo metadata failed; documentation was not built.", file=sys.stderr)
            print(metadata.stderr, file=sys.stderr, end="")
            return metadata.returncode

        document = json.loads(metadata.stdout)
        target_value = (
            document.get("target_directory") if isinstance(document, dict) else None
        )
        if not isinstance(target_value, str) or not target_value or "\0" in target_value:
            raise ValueError("Cargo metadata must provide a nonempty target_directory string")
        target = Path(target_value)
        if not target.is_absolute():
            target = root / target
        target = target.resolve()
        cli_target = target / "cli-rustdoc"

        # The facade library and CLI binary are both named `searchright`.
        # Cargo otherwise sends both rustdoc processes to doc/searchright.
        common = ["--all-features", "--no-deps", "--locked"]
        commands = [
            [
                "cargo", "doc", "--workspace", "--exclude", "searchright-cli",
                *common, "--target-dir", str(target),
            ],
            [
                "cargo", "doc", "--package", "searchright-cli",
                *common, "--target-dir", str(cli_target),
            ],
        ]
        for command in commands:
            print(
                f"Building Rust documentation with target directory {command[-1]}",
                flush=True,
            )
            process = subprocess.run(command, cwd=root, check=False)
            if process.returncode != 0:
                return process.returncode
        return 0
    except (OSError, ValueError) as exc:
        print(f"Rust documentation build failed: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(build_docs())
