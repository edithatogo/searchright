#!/usr/bin/env python3
"""Verify one retained Europe PMC evidence entry in a local review bundle.

Uses the existing archive verifier and an explicitly supplied Searchright
binary. No executable, command line or verifier location is read from a bundle.
Local derivation checks do not authenticate a TLS session or notary.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import tempfile
import zipfile
from pathlib import Path
from typing import Any

from review_bundle import verify

MAX_INPUT_BYTES = 64 * 1024 * 1024


def verify_source_bundle(
    bundle: Path, evidence_path: str, verifier: Path
) -> dict[str, Any]:
    executable = verifier.resolve(strict=True)
    if not executable.is_file():
        raise ValueError("verifier must be an explicitly selected local file")
    with tempfile.TemporaryDirectory(prefix="searchright-source-verify-") as temporary:
        directory = Path(temporary)
        snapshot = directory / "input.srpack"
        # Verify and read the same private snapshot, even if the original changes.
        with bundle.open("rb") as source, snapshot.open("xb") as target:
            remaining = MAX_INPUT_BYTES + 1
            while remaining and (chunk := source.read(min(1024 * 1024, remaining))):
                target.write(chunk)
                remaining -= len(chunk)
        if snapshot.stat().st_size > MAX_INPUT_BYTES:
            raise ValueError("source bundle exceeds the local input byte limit")
        archive_result = verify(snapshot)
        if archive_result["status"] != "passed":
            raise ValueError("review bundle integrity verification failed")
        manifest = archive_result["manifest"]
        entries = [
            entry
            for entry in manifest["entries"]
            if entry["path"] == evidence_path and entry["role"] == "source-evidence"
        ]
        if len(entries) != 1:
            raise ValueError("exactly one declared source-evidence entry is required")
        with zipfile.ZipFile(snapshot, "r") as archive:
            info = archive.getinfo(entries[0]["archive_path"])
            if info.file_size > MAX_INPUT_BYTES:
                raise ValueError("source evidence exceeds the local input byte limit")
            with archive.open(info) as source:
                payload = source.read(MAX_INPUT_BYTES + 1)
        if len(payload) > MAX_INPUT_BYTES:
            raise ValueError("source evidence exceeds the local input byte limit")
        evidence = json.loads(payload)
        if (
            evidence["receipt"]["review_id"] != manifest["review_id"]
            or evidence["original"]["review_id"] != manifest["review_id"]
        ):
            raise ValueError("retained source and bundle review identities differ")
        retained = directory / "source-evidence.json"
        retained.write_bytes(payload)
        completed = subprocess.run(
            [str(executable), "report", "verify-source-evidence", str(retained)],
            check=False,
            capture_output=True,
            text=True,
            timeout=60,
        )
        if completed.returncode != 0:
            raise ValueError("retained source derivation verification failed")
        source_result = json.loads(completed.stdout)
        if (
            source_result.get("valid") is not True
            or source_result.get("verification_scope")
            != "local_request_response_record_binding"
            or source_result.get("transport_authenticated") is not False
        ):
            raise ValueError("native verifier returned an unsupported result")
        return {
            "schema_version": "org.searchright.source-bundle-verification.candidate.v1",
            "status": "passed",
            "bundle": str(bundle),
            "review_id": manifest["review_id"],
            "entries_checked": archive_result["entries_checked"],
            "source": source_result,
            "claim_boundary": (
                "Archive integrity and local request/response/record derivation only; "
                "no server, TLS, certificate, timestamp or notary authentication."
            ),
        }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--evidence-path", required=True)
    parser.add_argument("--verifier", type=Path, required=True)
    args = parser.parse_args()
    try:
        result = verify_source_bundle(args.bundle, args.evidence_path, args.verifier)
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile,
            subprocess.SubprocessError):
        # Keep evidence bytes, paths and subprocess output out of diagnostics.
        result = {
            "schema_version": "org.searchright.source-bundle-verification.candidate.v1",
            "status": "failed",
            "errors": ["source bundle verification did not complete successfully"],
        }
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["status"] == "passed" else 1


if __name__ == "__main__":
    raise SystemExit(main())
