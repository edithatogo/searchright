#!/usr/bin/env python3
"""Offline CSL-JSON 1.0.2 input preflight; not canonicalisation or rights approval.

The original MIT-licensed upstream schema is pinned to commit
506040022f6c37846343edd36658b23e85b5b8ff (v1.0.2), Git blob
085a8124fded125c0f765ac56e340fbc7be75496:
https://github.com/citation-style-language/schema/blob/506040022f6c37846343edd36658b23e85b5b8ff/schemas/input/csl-data.json
The adjacent LICENSE.txt preserves the upstream notice. The schema alone is
not fully normative. Searchright additionally requires unique nonblank string
IDs (the local whitespace check is conservative) and the same exact 64-bit
integer numeric profile as the Rust identity boundary. Fractional, exponent,
negative-zero and out-of-range number tokens are rejected, never rounded.
The 32 MiB preflight limit
is not a corpus-size limit for production Searchright. This gate never rewrites
fields, computes the BLAKE3 corpus revision,
asserts source rights, or accepts a downstream consumer.
"""
from __future__ import annotations

import argparse
from datetime import datetime
import hashlib
import json
from pathlib import Path
import re
from typing import Any

from jsonschema import Draft202012Validator, Draft7Validator, FormatChecker
from referencing import Registry

SCHEMA = Path(__file__).resolve().parents[1] / "contracts/vendor/csl/1.0.2/csl-data.json"
SCHEMA_SHA256 = "257f86d4c3f19e15c7208657512ad4c9559a3b0d83b03360ed006c5f02d2977c"
SIDECAR_SCHEMA = (
    Path(__file__).resolve().parents[1]
    / "contracts/json-schema/csl-corpus-sidecars.v1.schema.json"
)
SIDECAR_SECTIONS = (
    "rights",
    "lineage",
    "source_records",
    "citation_edges",
    "affiliations",
    "identities",
)
MAX_BYTES = 32 * 1024 * 1024
BLAKE3_DIGEST_RE = re.compile(r"blake3:[a-f0-9]{64}\Z")
PAYLOAD_DIGEST_RE = re.compile(r"(?:blake3|sha256):[a-f0-9]{64}\Z")
RFC3339_RE = re.compile(
    r"\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:[Zz]|[+-]\d{2}:\d{2})\Z"
)
MAX_AUTHOR_INDEX = 4_294_967_295


class CorpusError(ValueError):
    """An input cannot be admitted by this bounded preflight."""


def unique_object(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise CorpusError("duplicate JSON member")
        result[key] = value
    return result


def exact_integer(value: str) -> int:
    parsed = int(value)
    if value == "-0" or not -(2**63) <= parsed <= 2**64 - 1:
        raise CorpusError("CSL identity requires exact 64-bit integer JSON numbers")
    return parsed


def unsupported_number(_value: str) -> float:
    raise CorpusError("CSL identity requires exact 64-bit integer JSON numbers")


def _parse_strict_json(raw: bytes, invalid_message: str) -> Any:
    try:
        data = json.loads(
            raw.decode("utf-8"),
            object_pairs_hook=unique_object,
            parse_int=exact_integer,
            parse_constant=unsupported_number,
            parse_float=unsupported_number,
        )
        # JSON escape sequences may decode to unpaired surrogates in Python.
        json.dumps(data, ensure_ascii=False, allow_nan=False).encode("utf-8")
    except CorpusError:
        raise
    except (ValueError, UnicodeError, RecursionError):
        raise CorpusError(invalid_message) from None
    return data


def _parse_and_validate_corpus(raw: bytes) -> set[str]:
    """Validate CSL-JSON corpus bytes and return the set of unique CSL IDs."""
    if len(raw) > MAX_BYTES:
        raise CorpusError("corpus exceeds preflight byte limit")
    try:
        schema_raw = SCHEMA.read_bytes()
    except OSError:
        raise CorpusError("pinned schema unavailable") from None
    if hashlib.sha256(schema_raw).hexdigest() != SCHEMA_SHA256:
        raise CorpusError("pinned schema digest mismatch")
    schema = json.loads(schema_raw)
    Draft7Validator.check_schema(schema)
    data = _parse_strict_json(raw, "invalid or unsupported JSON input")
    # No remote schema resolution: all references in this pinned schema are local.
    try:
        error = next(Draft7Validator(schema, registry=Registry()).iter_errors(data), None)
    except RecursionError:
        raise CorpusError("corpus exceeds validation nesting limit") from None
    if error is not None:
        raise CorpusError("CSL input schema validation failed")
    ids: set[str] = set()
    for item in data:
        identity = item["id"]
        if not isinstance(identity, str) or not identity.strip() or identity in ids:
            raise CorpusError("CSL identity must be a unique nonblank string")
        ids.add(identity)
    return ids


def check(raw: bytes) -> int:
    """Return validated item count, or a redacted failure; never rewrite input."""
    return len(_parse_and_validate_corpus(raw))


def check_sidecars(
    corpus_raw: bytes,
    sidecars_raw: bytes,
    expected_revision: str | None = None,
) -> tuple[int, dict[str, int]]:
    """Validate corpus and provenance sidecars together without echoing private values."""
    csl_ids = _parse_and_validate_corpus(corpus_raw)
    if len(sidecars_raw) > MAX_BYTES:
        raise CorpusError("sidecars exceed preflight byte limit")
    try:
        sidecar_schema_raw = SIDECAR_SCHEMA.read_bytes()
    except OSError:
        raise CorpusError("pinned sidecar schema unavailable") from None
    try:
        sidecar_schema = json.loads(sidecar_schema_raw.decode("utf-8"))
    except (ValueError, UnicodeError):
        raise CorpusError("pinned sidecar schema invalid") from None
    Draft202012Validator.check_schema(sidecar_schema)
    data = _parse_strict_json(sidecars_raw, "invalid or unsupported JSON sidecar input")
    # No remote schema resolution: all references in this pinned schema are local.
    try:
        validator = Draft202012Validator(
            sidecar_schema,
            registry=Registry(),
            format_checker=FormatChecker(),
        )
        error = next(validator.iter_errors(data), None)
    except RecursionError:
        raise CorpusError("sidecars exceed validation nesting limit") from None
    if error is not None or not isinstance(data, dict):
        raise CorpusError("CSL sidecar schema validation failed")
    if data.get("canonical_write_permitted") is not False:
        raise CorpusError("sidecars must not permit canonical writes")
    revision = data.get("bibliography_revision")
    if not isinstance(revision, str) or BLAKE3_DIGEST_RE.fullmatch(revision) is None:
        raise CorpusError("CSL sidecar schema validation failed")
    for entry in data["source_records"]:
        digest = entry.get("raw_payload_digest")
        if not isinstance(digest, str) or PAYLOAD_DIGEST_RE.fullmatch(digest) is None:
            raise CorpusError("CSL sidecar schema validation failed")
    for entry in data["lineage"]:
        captured_at = entry.get("captured_at")
        if not isinstance(captured_at, str) or RFC3339_RE.fullmatch(captured_at) is None:
            raise CorpusError("CSL sidecar schema validation failed")
        try:
            # Python 3.12 datetime.fromisoformat supports Z/z and fractional digits.
            datetime.fromisoformat(captured_at.replace("z", "Z").replace("Z", "+00:00"))
        except ValueError:
            raise CorpusError("CSL sidecar schema validation failed") from None
    for entry in data["affiliations"]:
        author_index = entry.get("author_index")
        if type(author_index) is not int or not (0 <= author_index <= MAX_AUTHOR_INDEX):
            raise CorpusError("CSL sidecar schema validation failed")
    if expected_revision is not None and revision != expected_revision:
        raise CorpusError("sidecar bibliography revision mismatch")
    for section in ("rights", "lineage", "source_records", "affiliations", "identities"):
        for entry in data[section]:
            if entry["csl_id"] not in csl_ids:
                raise CorpusError(f"orphaned sidecar reference in {section}")
    for entry in data["citation_edges"]:
        if entry["citing_csl_id"] not in csl_ids:
            raise CorpusError("orphaned sidecar reference in citation_edges")
        cited_csl_id = entry.get("cited_csl_id")
        if cited_csl_id is not None and cited_csl_id not in csl_ids:
            raise CorpusError("orphaned sidecar reference in citation_edges")
        if cited_csl_id is None and entry.get("cited_external_id") is None:
            raise CorpusError("citation_edges entry must specify a cited target")
    for section in ("rights", "source_records"):
        seen_pairs: set[tuple[str, str]] = set()
        for entry in data[section]:
            pair = (entry["csl_id"], entry["source_observation_id"])
            if pair in seen_pairs:
                raise CorpusError(f"duplicate observation reference in {section}")
            seen_pairs.add(pair)
    return len(csl_ids), {section: len(data[section]) for section in SIDECAR_SECTIONS}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("--sidecars", type=Path, default=None)
    parser.add_argument("--expected-revision", default=None)
    args = parser.parse_args()
    if args.expected_revision is not None and args.sidecars is None:
        print("CSL preflight failed: --expected-revision requires --sidecars")
        return 1
    try:
        with args.corpus.open("rb") as stream:
            corpus_raw = stream.read(MAX_BYTES + 1)
        if args.sidecars is None:
            count = check(corpus_raw)
            print(f"CSL 1.0.2 input preflight passed: {count} items; schema {SCHEMA_SHA256}")
            return 0
        with args.sidecars.open("rb") as stream:
            sidecars_raw = stream.read(MAX_BYTES + 1)
        count, counts = check_sidecars(
            corpus_raw,
            sidecars_raw,
            expected_revision=args.expected_revision,
        )
    except OSError:
        print("CSL preflight failed: input unavailable")
        return 1
    except CorpusError as exc:
        print(f"CSL preflight failed: {exc}")
        return 1
    summary = ", ".join(f"{section}={value}" for section, value in counts.items())
    print(
        f"CSL 1.0.2 input preflight passed: {count} items; "
        f"sidecars validated ({summary}); schema {SCHEMA_SHA256}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
