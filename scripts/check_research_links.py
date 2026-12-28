#!/usr/bin/env python3
"""Offline referential integrity for draft Searchright research artifacts.

This does not replace upstream CSL JSON Schema validation or certify any study.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any


def validate_links(references: Any, protocol: dict[str, Any], publication: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if not isinstance(references, list):
        return ["canonical CSL bibliography must be an array"]
    ids = [record.get("id") for record in references if isinstance(record, dict)]
    if len(ids) != len(references) or any(not isinstance(i, str) or not i for i in ids):
        errors.append("canonical references require nonempty string CSL IDs")
    valid = [i for i in ids if isinstance(i, str)]
    if len(valid) != len(set(valid)):
        errors.append("duplicate CSL identifiers")
    for ref in protocol.get("references", []):
        if ref not in valid:
            errors.append(f"unresolved CSL reference: {ref}")
    if publication.get("protocol_id") != protocol.get("protocol_id"):
        errors.append("publication protocol identity mismatch")
    if publication.get("protocol_version") != protocol.get("version"):
        errors.append("publication protocol version mismatch")
    if publication.get("canonical_references") != "research/references.csl.json":
        errors.append("publication must bind the canonical CSL bibliography")
    registration = protocol.get("registration", {})
    if registration.get("status") == "registered" and not registration.get("identifier"):
        errors.append("registered protocol requires an actual registration identifier")
    if publication.get("status") != "draft" and not publication.get("results_evidence"):
        errors.append("publication outside draft requires result evidence")
    return errors


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    try:
        refs = json.loads((root / "research/references.csl.json").read_text(encoding="utf-8"))
        protocol = json.loads((root / "research/protocols/R7.protocol.json").read_text(encoding="utf-8"))
        publication = json.loads((root / "research/publications/R7.publication.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        print(json.dumps({"status": "failed", "errors": [str(exc)]}))
        return 1
    errors = validate_links(refs, protocol, publication)
    print(json.dumps({"status": "failed" if errors else "passed", "errors": errors}, sort_keys=True))
    return 1 if errors else 0


def validate_r7_sampling_design(
    pilot_ids: list[str],
    confirmation_ids: list[str],
    pilot_strata: dict[str, int],
    confirmation_strata: dict[str, int],
) -> list[str]:
    errors: list[str] = []
    expected_strata = {
        "biomedical",
        "social_environmental",
        "bibliometric_scientometric",
    }

    if any(not isinstance(rid, str) or not rid.strip() for rid in pilot_ids):
        errors.append("pilot_ids must contain non-blank string identifiers")
    if any(not isinstance(rid, str) or not rid.strip() for rid in confirmation_ids):
        errors.append("confirmation_ids must contain non-blank string identifiers")

    if len(pilot_ids) != len(set(pilot_ids)):
        errors.append("duplicate report identifiers in pilot_ids")
    if len(confirmation_ids) != len(set(confirmation_ids)):
        errors.append("duplicate report identifiers in confirmation_ids")

    overlap = sorted(set(pilot_ids) & set(confirmation_ids))
    if overlap:
        errors.append(f"pilot and confirmation identifiers overlap: {', '.join(overlap)}")

    if not isinstance(pilot_strata, dict) or set(pilot_strata.keys()) != expected_strata:
        errors.append(
            f"pilot_strata must specify exact strata keys {sorted(expected_strata)}"
        )
    elif any(
        isinstance(pilot_strata.get(stratum), bool) or pilot_strata.get(stratum) != 8
        for stratum in sorted(expected_strata)
    ):
        errors.append(
            f"pilot_strata must have exact (8, 8, 8) counts across {sorted(expected_strata)}"
        )
    elif len(pilot_ids) != sum(pilot_strata.values()):
        errors.append(
            f"pilot_ids count ({len(pilot_ids)}) does not match pilot_strata total ({sum(pilot_strata.values())})"
        )

    if not isinstance(confirmation_strata, dict) or set(confirmation_strata.keys()) != expected_strata:
        errors.append(
            f"confirmation_strata must specify exact strata keys {sorted(expected_strata)}"
        )
    elif any(
        isinstance(confirmation_strata.get(stratum), bool) or confirmation_strata.get(stratum) != 50
        for stratum in sorted(expected_strata)
    ):
        errors.append(
            f"confirmation_strata must have exact (50, 50, 50) counts across {sorted(expected_strata)}"
        )
    elif len(confirmation_ids) != sum(confirmation_strata.values()):
        errors.append(
            f"confirmation_ids count ({len(confirmation_ids)}) does not match confirmation_strata total ({sum(confirmation_strata.values())})"
        )

    return errors


if __name__ == "__main__":
    sys.exit(main())
