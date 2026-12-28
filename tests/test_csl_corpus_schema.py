"""Independent qualification of the pinned CSL input schema and Searchright IDs."""
from __future__ import annotations

import json
import sys
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import check_csl_corpus as gate


class CslCorpusSchemaTests(unittest.TestCase):
    def test_pinned_schema_and_valid_bibliography(self) -> None:
        raw = b'[{"id":"a","type":"article-journal","author":[{"family":"Example"}],"issued":{"date-parts":[[2025,1,2]]},"custom":{"source_id":"synthetic"}}]'
        self.assertEqual(gate.check(raw), 1)
        self.assertEqual(gate.check(b"[]"), 0)

    def test_invalid_types_and_fields_are_not_admitted(self) -> None:
        cases = [
            [{"id": "a", "type": "not-a-csl-type"}],
            [{"id": "a", "type": "report", "title": 5}],
            [{"id": "a", "type": "report", "affiliations": []}],
            [{"id": "a", "type": "report", "issued": {"date-parts": [[]]}}],
            [{"id": "a", "type": "report", "author": [{"unknown": "x"}]}],
            {"id": "a", "type": "report"},
            [{"id": "a"}],
        ]
        for value in cases:
            with self.subTest(value=value), self.assertRaises(gate.CorpusError):
                gate.check(json.dumps(value).encode())

    def test_searchright_identity_is_stricter_than_upstream(self) -> None:
        for ids in ([1], [" "], ["a", "a"]):
            with self.subTest(ids=ids), self.assertRaises(gate.CorpusError):
                gate.check(json.dumps([{"id": i, "type": "report"} for i in ids]).encode())
        self.assertEqual(gate.check(b'[{"id":"A","type":"report"},{"id":"a","type":"report"}]'), 2)

    def test_ambiguous_or_non_json_inputs_are_rejected_before_schema(self) -> None:
        cases = [
            b'[{"id":"a","id":"b","type":"report"}]',
            b'[{"id":"a","type":"report","custom":{"x":1,"x":2}}]',
            b'[{"id":"a","type":"report","volume":NaN}]',
            b'[{"id":"a","type":"report","volume":Infinity}]',
            b'[{"id":"a","type":"report","volume":1e999}]',
            b'[{"id":"a","type":"report","title":"\\ud800"}]',
            b'\xff',
        ]
        for raw in cases:
            with self.subTest(raw=raw), self.assertRaises(gate.CorpusError):
                gate.check(raw)

    def test_schema_pin_rejects_modified_bytes_even_if_json_is_equivalent(self) -> None:
        with patch.object(Path, "read_bytes", return_value=gate.SCHEMA.read_bytes() + b" "):
            with self.assertRaisesRegex(gate.CorpusError, "schema digest"):
                gate.check(b"[]")

    def test_numeric_profile_never_rounds_before_identity(self) -> None:
        for token in ("1.0", "1e0", "0.123456789012345678901", "18446744073709551616", "-9223372036854775809", "-0", "-0.0"):
            raw = ('[{"id":"a","type":"report","custom":{"value":' + token + '}}]').encode()
            with self.subTest(token=token), self.assertRaises(gate.CorpusError):
                gate.check(raw)
        for value in (-(2**63), 0, 2**53 + 1, 2**64 - 1):
            with self.subTest(value=value):
                raw = json.dumps([{"id":"a", "type":"report", "custom":{"value":value}}]).encode()
                self.assertEqual(gate.check(raw), 1)

    def test_preflight_limit_and_cli_exit_status(self) -> None:
        with patch.object(gate, "MAX_BYTES", 1):
            with self.assertRaisesRegex(gate.CorpusError, "byte limit"):
                gate.check(b"[]")
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "corpus.json"
            for raw, expected in [(b"[]", 0), (b"{}", 1)]:
                source.write_bytes(raw)
                completed = subprocess.run(
                    [sys.executable, str(ROOT / "scripts/check_csl_corpus.py"), str(source)],
                    capture_output=True, text=True, check=False,
                )
                self.assertEqual(completed.returncode, expected)
                self.assertEqual(source.read_bytes(), raw)

    def test_error_does_not_echo_rejected_record_value(self) -> None:
        with self.assertRaises(gate.CorpusError) as result:
            gate.check(b'[{"id":"private-identifier","type":"invalid-secret-value"}]')
        self.assertNotIn("private-identifier", str(result.exception))
        self.assertNotIn("invalid-secret-value", str(result.exception))


TWO_ITEM_CORPUS = b'[{"id":"a","type":"report"},{"id":"b","type":"report"}]'
TEST_REVISION = "blake3:" + "a" * 64


def _make_sidecars() -> dict[str, object]:
    return {
        "schema_version": "org.searchright.csl-corpus-sidecars.v1",
        "corpus_id": "corpus-test-001",
        "bibliography_revision": TEST_REVISION,
        "canonical_write_permitted": False,
        "rights": [
            {
                "csl_id": "a",
                "source_observation_id": "obs-1",
                "redistribution_status": "permitted",
                "licence_expression": "CC0-1.0",
                "access_partition": "public",
                "full_text_retained": False,
                "policy_note": None,
            }
        ],
        "lineage": [
            {
                "csl_id": "a",
                "field_path": "/type",
                "source_observation_id": "obs-1",
                "run_id": "run-1",
                "attempt_id": "att-1",
                "provider_id": "prov-1",
                "captured_at": "2026-12-27T00:00:00Z",
                "transform_note": None,
            }
        ],
        "source_records": [
            {
                "csl_id": "a",
                "source_observation_id": "obs-1",
                "source_receipt_id": "rcpt-1",
                "provider_id": "prov-1",
                "native_id": "nat-1",
                "raw_payload_digest": "sha256:" + "0" * 64,
                "media_type": "application/json",
                "is_live_observation": False,
            }
        ],
        "citation_edges": [
            {
                "citing_csl_id": "a",
                "cited_csl_id": "b",
                "cited_external_id": None,
                "source_observation_id": "obs-1",
                "status": "observed",
            },
            {
                "citing_csl_id": "b",
                "cited_csl_id": None,
                "cited_external_id": "doi:10.1000/ext",
                "source_observation_id": "obs-2",
                "status": "unresolved",
            },
        ],
        "affiliations": [
            {
                "csl_id": "a",
                "author_index": 0,
                "author_surface": "Doe, Jane",
                "institution_name": "Test Inst",
                "ror_id": None,
                "orcid": None,
                "country_code": None,
                "source_observation_id": "obs-1",
            }
        ],
        "identities": [
            {
                "csl_id": "a",
                "source_system": "prov-1",
                "external_id": "nat-1",
                "reconciliation_owner": "searchright_local",
                "status": "exact",
            }
        ],
    }


class CslCorpusSidecarTests(unittest.TestCase):
    def test_valid_inline_and_example_sidecars(self) -> None:
        sidecars_raw = json.dumps(_make_sidecars()).encode()
        item_count, section_counts = gate.check_sidecars(
            TWO_ITEM_CORPUS,
            sidecars_raw,
            expected_revision=TEST_REVISION,
        )
        self.assertEqual(item_count, 2)
        self.assertEqual(
            section_counts,
            {
                "rights": 1,
                "lineage": 1,
                "source_records": 1,
                "citation_edges": 2,
                "affiliations": 1,
                "identities": 1,
            },
        )

        example_path = ROOT / "contracts/examples/csl-corpus-sidecars.json"
        example_raw = example_path.read_bytes()
        example_doc = json.loads(example_raw)
        example_corpus = b'[{"id":"a","type":"report"}]'
        ex_items, ex_counts = gate.check_sidecars(
            example_corpus,
            example_raw,
            expected_revision=example_doc["bibliography_revision"],
        )
        self.assertEqual(ex_items, 1)
        self.assertEqual(
            ex_counts,
            {
                "rights": 1,
                "lineage": 1,
                "source_records": 1,
                "citation_edges": 1,
                "affiliations": 1,
                "identities": 1,
            },
        )

    def test_orphaned_csl_id_rejected_in_all_sidecar_sections(self) -> None:
        for section in ("rights", "lineage", "source_records", "affiliations", "identities"):
            payload = _make_sidecars()
            payload[section][0]["csl_id"] = "missing-secret-csl-id"  # type: ignore[index]
            with self.subTest(section=section):
                with self.assertRaisesRegex(gate.CorpusError, f"orphaned sidecar reference in {section}") as exc:
                    gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())
                self.assertNotIn("missing-secret-csl-id", str(exc.exception))

        for field in ("citing_csl_id", "cited_csl_id"):
            payload = _make_sidecars()
            payload["citation_edges"][0][field] = "missing-secret-csl-id"  # type: ignore[index]
            with self.subTest(section="citation_edges", field=field):
                with self.assertRaisesRegex(gate.CorpusError, "orphaned sidecar reference in citation_edges") as exc:
                    gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())
                self.assertNotIn("missing-secret-csl-id", str(exc.exception))

    def test_canonical_write_permitted_true_rejected(self) -> None:
        payload = _make_sidecars()
        payload["canonical_write_permitted"] = True
        with self.assertRaises(gate.CorpusError):
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())

    def test_duplicate_observation_pairs_rejected(self) -> None:
        for section in ("rights", "source_records"):
            payload = _make_sidecars()
            duplicate = dict(payload[section][0])  # type: ignore[index]
            payload[section].append(duplicate)  # type: ignore[attr-defined]
            with self.subTest(section=section):
                with self.assertRaisesRegex(gate.CorpusError, f"duplicate observation reference in {section}") as exc:
                    gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())
                self.assertNotIn("obs-1", str(exc.exception))

    def test_empty_citation_target_rejected(self) -> None:
        payload = _make_sidecars()
        payload["citation_edges"][0]["cited_csl_id"] = None  # type: ignore[index]
        payload["citation_edges"][0]["cited_external_id"] = None  # type: ignore[index]
        with self.assertRaises(gate.CorpusError):
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())

    def test_expected_revision_mismatch_rejected_and_redacted(self) -> None:
        sidecars_raw = json.dumps(_make_sidecars()).encode()
        wrong_rev = "blake3:" + "b" * 64
        with self.assertRaisesRegex(gate.CorpusError, "revision mismatch") as exc:
            gate.check_sidecars(TWO_ITEM_CORPUS, sidecars_raw, expected_revision=wrong_rev)
        self.assertNotIn(TEST_REVISION, str(exc.exception))
        self.assertNotIn(wrong_rev, str(exc.exception))

    def test_strict_json_format_and_digest_rejections_and_redaction(self) -> None:
        base_bytes = json.dumps(_make_sidecars()).encode()
        duplicate_member = base_bytes.replace(
            b'"corpus_id": "corpus-test-001"',
            b'"corpus_id": "corpus-test-001", "corpus_id": "secret-dup"',
        )
        bad_surrogate = base_bytes.replace(b'"corpus-test-001"', b'"\\ud800"')
        bad_float = base_bytes.replace(b'"author_index": 0', b'"author_index": 0.0')

        for label, raw in (
            ("duplicate_member", duplicate_member),
            ("unpaired_surrogate", bad_surrogate),
            ("float_token", bad_float),
            ("invalid_utf8", b"\xff"),
            ("non_json", b"{not json"),
        ):
            with self.subTest(label=label):
                with self.assertRaises(gate.CorpusError) as exc:
                    gate.check_sidecars(TWO_ITEM_CORPUS, raw)
                self.assertNotIn("secret-dup", str(exc.exception))

        bad_timestamp = _make_sidecars()
        bad_timestamp["lineage"][0]["captured_at"] = "2026-12-27-secret-bad-ts"  # type: ignore[index]
        with self.assertRaises(gate.CorpusError) as ts_exc:
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(bad_timestamp).encode())
        self.assertNotIn("2026-12-27-secret-bad-ts", str(ts_exc.exception))

        bad_digest = _make_sidecars()
        bad_digest["source_records"][0]["raw_payload_digest"] = "md5:0000secret"  # type: ignore[index]
        with self.assertRaises(gate.CorpusError) as digest_exc:
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(bad_digest).encode())
        self.assertNotIn("0000secret", str(digest_exc.exception))

        bad_rev_digest = _make_sidecars()
        bad_rev_digest["bibliography_revision"] = "sha256:" + "a" * 64
        with self.assertRaises(gate.CorpusError):
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(bad_rev_digest).encode())

    def test_trailing_newline_digests_rejected(self) -> None:
        bad_rev = _make_sidecars()
        bad_rev["bibliography_revision"] = TEST_REVISION + "\n"
        with self.assertRaisesRegex(gate.CorpusError, "^CSL sidecar schema validation failed$") as exc:
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(bad_rev).encode())
        self.assertNotIn(TEST_REVISION, str(exc.exception))

        for prefix in ("sha256:", "blake3:"):
            bad_payload = _make_sidecars()
            digest = prefix + "0" * 64 + "\n"
            bad_payload["source_records"][0]["raw_payload_digest"] = digest  # type: ignore[index]
            with self.subTest(prefix=prefix):
                with self.assertRaisesRegex(gate.CorpusError, "^CSL sidecar schema validation failed$") as exc:
                    gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(bad_payload).encode())
                self.assertNotIn("0" * 64, str(exc.exception))

    def test_author_index_above_u32_max_rejected(self) -> None:
        valid_max = _make_sidecars()
        valid_max["affiliations"][0]["author_index"] = 4_294_967_295  # type: ignore[index]
        _, counts = gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(valid_max).encode())
        self.assertEqual(counts["affiliations"], 1)

        overflow = _make_sidecars()
        overflow["affiliations"][0]["author_index"] = 4_294_967_296  # type: ignore[index]
        with self.assertRaisesRegex(gate.CorpusError, "^CSL sidecar schema validation failed$") as exc:
            gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(overflow).encode())
        self.assertNotIn("4294967296", str(exc.exception))

    def test_invalid_captured_at_rejected_without_format_checker(self) -> None:
        invalid_timestamps = (
            "2026-12-27T00:00:00",
            "2026-12-27",
            "not-a-timestamp",
            "2026-12-27T00:00:00Z\n",
            "2026-02-30T00:00:00Z",
        )
        with patch.object(gate, "FormatChecker", return_value=None):
            for captured_at in invalid_timestamps:
                payload = _make_sidecars()
                payload["lineage"][0]["captured_at"] = captured_at  # type: ignore[index]
                with self.subTest(captured_at=captured_at):
                    with self.assertRaisesRegex(gate.CorpusError, "^CSL sidecar schema validation failed$") as exc:
                        gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())
                    self.assertNotIn(captured_at, str(exc.exception))

            for valid_ts in (
                "2026-12-27T00:00:00.123456Z",
                "2026-12-27t00:00:00z",
                "2026-12-27T00:00:00+02:00",
            ):
                payload = _make_sidecars()
                payload["lineage"][0]["captured_at"] = valid_ts  # type: ignore[index]
                with self.subTest(valid_ts=valid_ts):
                    _, counts = gate.check_sidecars(TWO_ITEM_CORPUS, json.dumps(payload).encode())
                    self.assertEqual(counts["lineage"], 1)

    def test_sidecar_byte_limit_and_schema_availability(self) -> None:
        sidecars_raw = json.dumps(_make_sidecars()).encode()
        with patch.object(gate, "MAX_BYTES", len(TWO_ITEM_CORPUS)):
            with self.assertRaisesRegex(gate.CorpusError, "byte limit"):
                gate.check_sidecars(TWO_ITEM_CORPUS, sidecars_raw)
        with patch.object(gate.Path, "read_bytes", side_effect=[gate.SCHEMA.read_bytes(), OSError("secret-path")]):
            with self.assertRaisesRegex(gate.CorpusError, "sidecar schema unavailable") as exc:
                gate.check_sidecars(TWO_ITEM_CORPUS, sidecars_raw)
            self.assertNotIn("secret-path", str(exc.exception))
        with patch.object(gate.Path, "read_bytes", side_effect=[gate.SCHEMA.read_bytes(), b"{not-json"]):
            with self.assertRaisesRegex(gate.CorpusError, "sidecar schema invalid"):
                gate.check_sidecars(TWO_ITEM_CORPUS, sidecars_raw)

    def test_cli_sidecars_and_expected_revision(self) -> None:
        sidecars_raw = json.dumps(_make_sidecars()).encode()
        with tempfile.TemporaryDirectory() as directory:
            corpus_path = Path(directory) / "corpus.json"
            sidecars_path = Path(directory) / "sidecars.json"
            corpus_path.write_bytes(TWO_ITEM_CORPUS)
            sidecars_path.write_bytes(sidecars_raw)

            passing = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "scripts/check_csl_corpus.py"),
                    str(corpus_path),
                    "--sidecars",
                    str(sidecars_path),
                    "--expected-revision",
                    TEST_REVISION,
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(passing.returncode, 0, passing.stdout + passing.stderr)
            self.assertIn("sidecars validated", passing.stdout)
            self.assertEqual(corpus_path.read_bytes(), TWO_ITEM_CORPUS)
            self.assertEqual(sidecars_path.read_bytes(), sidecars_raw)

            wrong_rev = "blake3:" + "f" * 64
            failing_rev = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "scripts/check_csl_corpus.py"),
                    str(corpus_path),
                    "--sidecars",
                    str(sidecars_path),
                    "--expected-revision",
                    wrong_rev,
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(failing_rev.returncode, 1)
            self.assertNotIn(wrong_rev, failing_rev.stdout)
            self.assertNotIn(TEST_REVISION, failing_rev.stdout)
            self.assertEqual(corpus_path.read_bytes(), TWO_ITEM_CORPUS)
            self.assertEqual(sidecars_path.read_bytes(), sidecars_raw)

            missing_sidecars = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "scripts/check_csl_corpus.py"),
                    str(corpus_path),
                    "--expected-revision",
                    TEST_REVISION,
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(missing_sidecars.returncode, 1)
            self.assertNotIn(TEST_REVISION, missing_sidecars.stdout)

            # Backward-compatible invocation without --sidecars
            legacy = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "scripts/check_csl_corpus.py"),
                    str(corpus_path),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(legacy.returncode, 0)
            self.assertEqual(
                legacy.stdout.strip(),
                f"CSL 1.0.2 input preflight passed: 2 items; schema {gate.SCHEMA_SHA256}",
            )


if __name__ == "__main__":
    unittest.main()
