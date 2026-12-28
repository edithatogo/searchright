"""Regression checks for canonical CSL-linked research artifacts."""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from check_research_links import validate_links, validate_r7_sampling_design  # noqa: E402


class ResearchLinkTests(unittest.TestCase):
    def setUp(self) -> None:
        self.refs = [{"id": "ref1", "type": "article-journal"}]
        self.protocol = {"protocol_id": "R7", "version": "0.1.0", "status": "draft", "references": ["ref1"], "registration": {"status": "not_registered", "identifier": None}}
        self.publication = {"publication_id": "R7-primary", "protocol_id": "R7", "protocol_version": "0.1.0", "status": "draft", "results_evidence": [], "canonical_references": "research/references.csl.json"}

    def test_valid_draft(self) -> None:
        self.assertEqual(validate_links(self.refs, self.protocol, self.publication), [])

    def test_duplicate_reference_rejected(self) -> None:
        self.assertIn("duplicate CSL identifiers", validate_links(self.refs + self.refs, self.protocol, self.publication))

    def test_unresolved_reference_rejected(self) -> None:
        p = dict(self.protocol, references=["missing"])
        self.assertTrue(any("unresolved CSL" in e for e in validate_links(self.refs, p, self.publication)))

    def test_publication_protocol_mismatch_rejected(self) -> None:
        p = dict(self.publication, protocol_version="0.2.0")
        self.assertTrue(any("protocol version" in e for e in validate_links(self.refs, self.protocol, p)))

    def test_registration_requires_real_identifier(self) -> None:
        p = dict(self.protocol, registration={"status": "registered", "identifier": None})
        self.assertTrue(any("registration identifier" in e for e in validate_links(self.refs, p, self.publication)))

    def test_nondraft_publication_needs_results(self) -> None:
        p = dict(self.publication, status="ready")
        self.assertTrue(any("result evidence" in e for e in validate_links(self.refs, self.protocol, p)))

    def test_nonstring_csl_id_rejected(self) -> None:
        self.assertTrue(any("string CSL" in e for e in validate_links([{"id": 7, "type": "article-journal"}], self.protocol, self.publication)))


class R7SamplingDesignTests(unittest.TestCase):
    def setUp(self) -> None:
        self.pilot_ids = [f"pilot-{i}" for i in range(24)]
        self.confirmation_ids = [f"conf-{i}" for i in range(150)]
        self.pilot_strata = {
            "biomedical": 8,
            "social_environmental": 8,
            "bibliometric_scientometric": 8,
        }
        self.confirmation_strata = {
            "biomedical": 50,
            "social_environmental": 50,
            "bibliometric_scientometric": 50,
        }

    def test_valid_r7_sampling_design(self) -> None:
        self.assertEqual(
            validate_r7_sampling_design(
                self.pilot_ids,
                self.confirmation_ids,
                self.pilot_strata,
                self.confirmation_strata,
            ),
            [],
        )

    def test_duplicate_pilot_and_confirmation_ids_rejected(self) -> None:
        errors = validate_r7_sampling_design(
            self.pilot_ids + ["pilot-0"],
            self.confirmation_ids + ["conf-0"],
            self.pilot_strata,
            self.confirmation_strata,
        )
        self.assertTrue(any("duplicate" in e and "pilot_ids" in e for e in errors))
        self.assertTrue(any("duplicate" in e and "confirmation_ids" in e for e in errors))

    def test_pilot_confirmation_overlap_rejected(self) -> None:
        errors = validate_r7_sampling_design(
            self.pilot_ids,
            ["pilot-3"] + self.confirmation_ids[1:],
            self.pilot_strata,
            self.confirmation_strata,
        )
        self.assertTrue(any("overlap" in e and "pilot-3" in e for e in errors))

    def test_wrong_stratum_counts_and_keys_rejected(self) -> None:
        bad_pilot = dict(self.pilot_strata, biomedical=7)
        bad_conf = {"biomedical": 50, "social_environmental": 50}
        errors = validate_r7_sampling_design(
            self.pilot_ids,
            self.confirmation_ids,
            bad_pilot,
            bad_conf,
        )
        self.assertTrue(any("pilot_strata" in e and "(8, 8, 8)" in e for e in errors))
        self.assertTrue(any("confirmation_strata" in e and "strata keys" in e for e in errors))

        bad_conf_count = dict(self.confirmation_strata, bibliometric_scientometric=49)
        errors_count = validate_r7_sampling_design(
            self.pilot_ids,
            self.confirmation_ids,
            self.pilot_strata,
            bad_conf_count,
        )
        self.assertTrue(any("confirmation_strata" in e and "(50, 50, 50)" in e for e in errors_count))

    def test_id_count_mismatch_with_strata_rejected(self) -> None:
        errors = validate_r7_sampling_design(
            self.pilot_ids[:-1],
            self.confirmation_ids[:-2],
            self.pilot_strata,
            self.confirmation_strata,
        )
        self.assertTrue(any("pilot_ids count (23)" in e and "pilot_strata total (24)" in e for e in errors))
        self.assertTrue(any("confirmation_ids count (148)" in e and "confirmation_strata total (150)" in e for e in errors))


if __name__ == "__main__":
    unittest.main()
