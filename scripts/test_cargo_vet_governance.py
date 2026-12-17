"""Network-free regressions for exact, owner-approved Cargo Vet exceptions."""

from __future__ import annotations

import contextlib
import copy
import datetime as dt
import hashlib
import io
import json
import subprocess
import unittest
from unittest.mock import Mock, patch

import check_cargo_vet_governance as checker
import generate_cargo_vet_exemption_ledger as generator


class ApprovalDay(dt.date):
    @classmethod
    def today(cls):
        return cls(2026, 8, 30)


class CargoVetGovernanceTests(unittest.TestCase):
    def setUp(self):
        self.config = checker.load_toml(checker.STORE / "config.toml")
        self.ledger = checker.historical_ledger_before_december(
            checker.load_json(checker.STORE / "exemption-proposals.json")
        )
        # Replay the unchanged original baseline; December records have separate
        # authority, dates and graph bindings and cannot participate in this replay.
        self.config["exemptions"] = {}
        baseline_note = (
            f"accountable_owner={checker.REQUIRED_OWNER}; issue={checker.REQUIRED_ISSUE}; "
            f"approved_on=2026-08-12T00:00:00+10:00; review_by={checker.REQUIRED_REVIEW_BY}; "
            f"rationale={checker.REQUIRED_RATIONALE}"
        )
        for proposal in self.ledger["proposals"]:
            if proposal["status"] == "approved":
                self.config["exemptions"].setdefault(proposal["crate"], []).append({
                    "version": proposal["version"], "criteria": proposal["criteria"],
                    "notes": baseline_note,
                })
        self.real_load_toml = checker.load_toml
        self.real_load_json = checker.load_json
        self.lock = checker.load_toml(checker.ROOT / "Cargo.lock")
        self.approval = checker.load_json(checker.ROOT / checker.TRACK06_RECEIPT)
        # Replay the former decision at its original date using its exact scope.
        self.proposal()["status"] = "approved"
        self.config["exemptions"]["quick-xml"] = [{
            "version": "0.41.0", "criteria": "safe-to-deploy",
            "notes": (f"accountable_owner={checker.REQUIRED_OWNER}; issue={checker.TRACK06_ISSUE}; "
                      f"approved_on={checker.TRACK06_DECIDED_AT}; review_by={checker.TRACK06_EXPIRY}; "
                      f"rationale={checker.TRACK06_RATIONALE}"),
        }]
        package = next(p for p in self.lock["package"] if p["name"] == "quick-xml")
        package.update(version="0.41.0", checksum=checker.TRACK06_CHECKSUM)
        self.missing_approval = False
        self.metadata_error = None
        self.all_features_metadata = None
        self.metadata_calls = []
        package_id = "registry+https://github.com/rust-lang/crates.io-index#quick-xml@0.41.0"
        self.metadata = {
            "packages": [{"id": package_id, "name": "quick-xml", "version": "0.41.0"}],
            "resolve": {"nodes": [{"id": package_id, "features": ["default"]}]},
        }

    def proposal(self):
        return next(p for p in self.ledger["proposals"] if p["id"] == "CVX-0259")

    def run_check(self, date=ApprovalDay):
        def load_toml(path):
            if path == checker.STORE / "config.toml":
                return copy.deepcopy(self.config)
            if path == checker.ROOT / "Cargo.lock":
                return copy.deepcopy(self.lock)
            return self.real_load_toml(path)

        def load_json(path):
            if path == checker.STORE / "exemption-proposals.json":
                return copy.deepcopy(self.ledger)
            if path == checker.ROOT / checker.TRACK06_RECEIPT:
                if self.missing_approval:
                    raise FileNotFoundError(path)
                return copy.deepcopy(self.approval)
            return self.real_load_json(path)

        def metadata(command, **kwargs):
            self.assertEqual(command[:6], ["cargo", "metadata", "--locked", "--offline", "--format-version", "1"])
            self.assertIn(command[6:], ([], ["--all-features"]))
            self.metadata_calls.append(command)
            self.assertEqual(kwargs["cwd"], checker.ROOT)
            self.assertTrue(kwargs["check"])
            if self.metadata_error:
                raise self.metadata_error
            resolved = self.all_features_metadata if command[6:] and self.all_features_metadata is not None else self.metadata
            return subprocess.CompletedProcess(command, 0, json.dumps(resolved), "")

        output = io.StringIO()
        with (
            patch.object(checker, "load_toml", side_effect=load_toml),
            patch.object(checker, "load_json", side_effect=load_json),
            patch.object(checker.dt, "date", date),
            patch.object(checker.subprocess, "run", side_effect=metadata),
            contextlib.redirect_stdout(output),
        ):
            result = checker.main()
        return result, json.loads(output.getvalue())

    def assert_rejected(self, text):
        result, receipt = self.run_check()
        self.assertEqual(result, 1)
        self.assertEqual(receipt["status"], "failed")
        self.assertTrue(any(text in error for error in receipt["errors"]), receipt)

    def test_unapproved_peer_registry_is_rejected(self):
        self.config["imports"]["unapproved"] = {"url": "https://example.invalid/audits.toml"}
        self.assert_rejected("peer registry")

    def test_publisher_trust_is_rejected(self):
        self.config["trusted"] = {"quick-xml": [{"user-id": 1}]}
        self.assert_rejected("publisher trust")

    def test_baseline_notes_cannot_be_changed(self):
        self.config["exemptions"]["aho-corasick"][0]["notes"] = "approved"
        self.assert_rejected("governance notes")

    def test_baseline_rationale_cannot_be_changed(self):
        next(p for p in self.ledger["proposals"] if p["id"] == "CVX-0001")["rationale"] = "later blanket approval"
        self.assert_rejected("altered rationale")

    def test_duplicate_proposal_ids_are_rejected(self):
        self.ledger["proposals"].append(copy.deepcopy(self.ledger["proposals"][0]))
        self.assert_rejected("duplicate exemption proposal")

    def test_exact_approved_exception_and_baseline_pass(self):
        result, receipt = self.run_check()
        self.assertEqual(result, 0, receipt)
        self.assertEqual(receipt["effective_exemption_count"], 219)
        self.assertEqual(receipt["errors"], [])

    def test_baseline_without_track06_still_passes(self):
        self.ledger["proposals"] = [p for p in self.ledger["proposals"] if p["id"] != "CVX-0259"]
        del self.config["exemptions"]["quick-xml"]
        result, receipt = self.run_check()
        self.assertEqual(result, 0, receipt)
        self.assertEqual(receipt["effective_exemption_count"], 218)
        self.assertEqual(self.metadata_calls, [])

    def test_retired_entries_preserve_history_without_effective_approval(self):
        retired = [p for p in self.ledger["proposals"] if p["status"] == "retired"]
        self.assertEqual(len(retired), 37)
        exempted_versions = {
            (crate, entry.get("version"))
            for crate, entries in self.config["exemptions"].items()
            for entry in entries
        }
        for proposal in retired:
            self.assertEqual(proposal["expires_at"], "2026-11-10")
            self.assertIn(proposal["retired_on"], ("2026-11-06", "2026-11-08", "2026-12-05"))
            self.assertTrue(proposal["decision_evidence"])
            self.assertNotIn((proposal["crate"], proposal["version"]), exempted_versions)
        result, receipt = self.run_check()
        self.assertEqual(result, 0, receipt)

    def test_removed_exemption_history_preserves_expired_audit_roots(self):
        receipt = self.real_load_json(checker.ROOT / "verification/receipts/track-16-obsolete-exemption-retirement-2026-12-05.json")
        retired = [p for p in self.ledger["proposals"] if p.get("retirement_evidence") == "verification/receipts/track-16-obsolete-exemption-retirement-2026-12-05.json"]
        expected = {(p["id"], p["crate"], p["version"], p["criteria"]) for p in receipt["retired"]}
        actual = {(p["id"], p["crate"], p["version"], p["criteria"]) for p in retired}
        self.assertEqual(actual, expected)
        self.assertEqual(len(actual), 17)
        self.assertFalse(receipt["risk_approval_granted"])
        self.assertFalse(receipt["audit_certification_granted"])
        locked = {(p["name"], p["version"]) for p in self.lock["package"]}
        for proposal in retired:
            roots = {"CVX-0145", "CVX-0150", "CVX-0195"}
            self.assertEqual(proposal["status"], "expired" if proposal["id"] in roots else "retired")
            if proposal["id"] in roots:
                self.assertEqual(proposal["retirement_classification_correction"], "docs/security/cargo-vet-december-triage-2026-12-05.md")
            self.assertEqual(proposal["expires_at"], "2026-11-10")
            self.assertNotIn((proposal["crate"], proposal["version"]), locked)

    def test_retired_proposal_cannot_authorise_reintroduced_exemption(self):
        proposal = next(p for p in self.ledger["proposals"] if p["status"] == "retired")
        self.config["exemptions"][proposal["crate"]] = [{
            "version": proposal["version"], "criteria": proposal["criteria"],
            "notes": self.config["exemptions"]["aho-corasick"][0]["notes"],
        }]
        self.assert_rejected("lack exact approvals")

    def test_retired_approval_cannot_be_reactivated_without_effective_entry(self):
        proposal = next(p for p in self.ledger["proposals"] if p["status"] == "retired")
        proposal["status"] = "approved"
        self.assert_rejected("lack exact effective exemptions")

    def test_expired_exception_fails(self):
        class AfterExpiry(ApprovalDay):
            @classmethod
            def today(cls):
                return cls(2026, 9, 30)
        result, receipt = self.run_check(date=AfterExpiry)
        self.assertEqual(result, 1)
        self.assertIn("approved proposal CVX-0259 is expired", receipt["errors"])

    def test_expiry_cannot_be_extended(self):
        self.proposal()["expires_at"] = "2026-09-30"
        self.assert_rejected("review deadline")

    def test_exact_locked_identity_is_required(self):
        original = copy.deepcopy(self.lock)
        for field, value in (("version", "0.42.0"), ("checksum", "0" * 64), ("source", "registry+https://example.invalid")):
            with self.subTest(field=field):
                self.lock = copy.deepcopy(original)
                next(p for p in self.lock["package"] if p["name"] == "quick-xml")[field] = value
                self.assert_rejected("locked identity")

    def test_feature_changes_are_not_covered(self):
        for features in ([], ["default", "serialize"], ["default", "async-tokio"]):
            with self.subTest(features=features):
                self.metadata["resolve"]["nodes"][0]["features"] = features
                self.assert_rejected("resolved features")

    def test_metadata_unavailable_fails_closed(self):
        self.metadata_error = subprocess.CalledProcessError(1, ["cargo"])
        self.assert_rejected("cannot verify")

    def test_all_features_resolution_cannot_expand_approved_scope(self):
        self.all_features_metadata = copy.deepcopy(self.metadata)
        self.all_features_metadata["resolve"]["nodes"][0]["features"] = ["default", "serialize"]
        self.assert_rejected("resolved features")
        self.assertTrue(any("--all-features" in command for command in self.metadata_calls))

    def test_missing_metadata_resolution_fails_closed(self):
        self.metadata["resolve"] = None
        self.assert_rejected("cannot verify")

    def test_missing_dependency_resolution_fails_closed(self):
        self.metadata["resolve"]["nodes"] = []
        self.assert_rejected("resolved features")

    def test_receipt_identity_and_decision_cannot_drift(self):
        original = copy.deepcopy(self.approval)
        for field, value in (("decision", "pending"), ("owner", "agent"), ("version", "0.42.0"), ("checksum", "0" * 64), ("features", ["default", "serialize"]), ("expires_at", "2026-09-30"), ("criterion", "safe-to-run"), ("track_id", "20")):
            with self.subTest(field=field):
                self.approval = copy.deepcopy(original)
                self.approval[field] = value
                self.assert_rejected("receipt")

    def test_missing_approval_receipt_fails_closed(self):
        self.missing_approval = True
        self.assert_rejected("receipt")

    def test_approval_evidence_cannot_be_replaced(self):
        self.proposal()["decision_evidence"] = [checker.REQUIRED_ISSUE]
        self.assert_rejected("decision evidence")

    def test_approval_cannot_cover_another_dependency(self):
        self.proposal()["version"] = "0.42.0"
        self.assert_rejected("altered dependency")

    def test_pending_proposal_cannot_enable_exemption(self):
        self.proposal()["status"] = "not_authorized"
        self.assert_rejected("lack exact approvals")

    def test_track06_notes_cannot_reuse_baseline_approval(self):
        self.config["exemptions"]["quick-xml"][0]["notes"] = self.config["exemptions"]["aho-corasick"][0]["notes"]
        self.assert_rejected("governance notes")

    def test_track06_cannot_be_relabelled_as_baseline_approval(self):
        proposal = self.proposal()
        proposal.update({
            "id": "CVX-0260",
            "rationale": checker.REQUIRED_RATIONALE,
            "expires_at": "2026-11-10",
            "proposed_at": "2026-08-12T00:00:00+10:00",
            "decided_at": "2026-08-12T00:00:00+10:00",
            "decision_evidence": [checker.REQUIRED_ISSUE],
        })
        result, receipt = self.run_check()
        self.assertEqual(result, 1, receipt)
        self.assertTrue(any("quick-xml" in error for error in receipt["errors"]), receipt)

    def test_baseline_generator_refuses_to_overwrite_new_decision(self):
        ledger = Mock()
        ledger.exists.return_value = True
        ledger.read_text.return_value = json.dumps(self.ledger)
        config = Mock()
        with patch.object(generator, "LEDGER", ledger), patch.object(generator, "CONFIG", config):
            with self.assertRaisesRegex(SystemExit, "post-baseline owner decisions"):
                generator.main()
        ledger.write_text.assert_not_called()
        config.read_text.assert_not_called()
        config.write_text.assert_not_called()


class DecemberDay(dt.date):
    @classmethod
    def today(cls):
        return cls(2026, 12, 17)


class DecemberCargoVetDecisionTests(unittest.TestCase):
    def setUp(self):
        self.config = checker.load_toml(checker.STORE / "config.toml")
        self.ledger = checker.load_json(checker.STORE / "exemption-proposals.json")
        self.lock = checker.load_toml(checker.ROOT / "Cargo.lock")
        self.receipt = checker.load_json(checker.ROOT / checker.DECEMBER_RECEIPT)
        self.inventory = checker.load_json(checker.ROOT / checker.DECEMBER_INVENTORY)
        self.real_load_toml = checker.load_toml
        self.real_load_json = checker.load_json
        self.real_read_bytes = checker.read_bytes
        self.byte_overrides = {}

    def proposal(self, crate="aho-corasick"):
        return next(p for p in self.ledger["proposals"]
                    if p.get("owner_decision_id") == checker.DECEMBER_ID and p["crate"] == crate)

    def run_check(self, date=DecemberDay):
        def load_toml(path):
            if path == checker.STORE / "config.toml":
                return copy.deepcopy(self.config)
            if path == checker.ROOT / "Cargo.lock":
                return copy.deepcopy(self.lock)
            return self.real_load_toml(path)

        def load_json(path):
            if path == checker.STORE / "exemption-proposals.json":
                return copy.deepcopy(self.ledger)
            return self.real_load_json(path)

        def read_bytes(path):
            if path in self.byte_overrides:
                value = self.byte_overrides[path]
                if isinstance(value, Exception):
                    raise value
                return value
            return self.real_read_bytes(path)

        output = io.StringIO()
        with (
            patch.object(checker, "load_toml", side_effect=load_toml),
            patch.object(checker, "load_json", side_effect=load_json),
            patch.object(checker, "read_bytes", side_effect=read_bytes),
            patch.object(checker.dt, "date", date),
            patch.object(checker.subprocess, "run", side_effect=AssertionError("December static validation must not launch Cargo")),
            contextlib.redirect_stdout(output),
        ):
            result = checker.main()
        return result, json.loads(output.getvalue())

    def assert_rejected(self, text, date=DecemberDay):
        result, receipt = self.run_check(date)
        self.assertEqual(result, 1, receipt)
        self.assertTrue(any(text in error for error in receipt["errors"]), receipt)

    def test_exact_owner_decision_passes_with_232_current_tuples(self):
        result, receipt = self.run_check()
        self.assertEqual(result, 0, receipt)
        self.assertEqual(receipt["effective_exemption_count"], 232)
        self.assertEqual(receipt["approved_proposal_count"], 232)
        self.assertEqual(receipt["active_owner_decisions"], [checker.DECEMBER_ID])

    def test_final_approved_runner_date_passes(self):
        class FinalDay(DecemberDay):
            @classmethod
            def today(cls):
                return cls(2026, 12, 31)
        result, receipt = self.run_check(FinalDay)
        self.assertEqual(result, 0, receipt)

    def test_next_runner_date_is_expired(self):
        class NextDay(DecemberDay):
            @classmethod
            def today(cls):
                return cls(2027, 1, 1)
        self.assert_rejected("is expired", NextDay)

    def test_decision_cannot_be_backdated_into_prior_runner_day(self):
        class PriorDay(DecemberDay):
            @classmethod
            def today(cls):
                return cls(2026, 12, 16)
        self.assert_rejected("predates the December owner decision", PriorDay)

    def test_deadline_and_maximum_duration_cannot_expand(self):
        self.proposal()["expires_at"] = "2027-01-01"
        self.assert_rejected("review deadline")
        self.proposal()["expires_at"] = "2027-04-01"
        self.assert_rejected("bounded exemption duration")

    def test_missing_receipt_cannot_promote_pending_inventory(self):
        self.assertEqual(self.inventory["status"], "not_authorized")
        self.byte_overrides[checker.ROOT / checker.DECEMBER_RECEIPT] = FileNotFoundError()
        self.assert_rejected("cannot read December decision evidence")

    def test_modified_or_pending_receipt_has_no_authority(self):
        original = copy.deepcopy(self.receipt)
        for field, value in (
            ("decision", "not_authorized"), ("accountable_owner", "agent"),
            ("expires_at", "2027-01-01"), ("approved_inventory_sha256", "0" * 64),
            ("baseline_source_revision", "0" * 40),
        ):
            with self.subTest(field=field):
                changed = copy.deepcopy(original)
                changed[field] = value
                self.byte_overrides[checker.ROOT / checker.DECEMBER_RECEIPT] = json.dumps(changed).encode()
                self.assert_rejected("decision evidence digest differs")

    def test_approval_statement_and_recording_metadata_cannot_change(self):
        changed = copy.deepcopy(self.receipt)
        changed["decision_source"]["verbatim_statement"] = "merge the PRs"
        self.byte_overrides[checker.ROOT / checker.DECEMBER_RECEIPT] = json.dumps(changed).encode()
        self.assert_rejected("decision evidence digest differs")

    def test_inventory_checksum_criterion_or_package_cannot_change(self):
        original = copy.deepcopy(self.inventory)
        for field, value in (("crate_archive_sha256", "0" * 64), ("required_criterion", "safe-to-run"),
                             ("version", "1.1.6"), ("crate", "unapproved-package")):
            with self.subTest(field=field):
                changed = copy.deepcopy(original)
                changed["entries"][0][field] = value
                self.byte_overrides[checker.ROOT / checker.DECEMBER_INVENTORY] = json.dumps(changed).encode()
                self.assert_rejected("decision evidence digest differs")

    def test_locked_checksum_source_and_version_are_exact(self):
        original = copy.deepcopy(self.lock)
        for field, value in (("checksum", "0" * 64), ("source", "registry+https://example.invalid"),
                             ("version", "1.1.6")):
            with self.subTest(field=field):
                self.lock = copy.deepcopy(original)
                next(p for p in self.lock["package"] if p["name"] == "aho-corasick")[field] = value
                self.assert_rejected("approved locked identity differs")

    def test_entire_lockfile_is_bound_even_outside_exemptions(self):
        path = checker.ROOT / "Cargo.lock"
        self.byte_overrides[path] = self.real_read_bytes(path) + b"\n# changed graph input\n"
        self.assert_rejected("approved graph input differs: Cargo.lock")

    def test_feature_change_is_rejected_with_unchanged_lock(self):
        path = checker.ROOT / "Cargo.toml"
        original = self.real_read_bytes(path)
        changed = original.replace(b'features = ["derive"]', b'features = ["derive", "rc"]', 1)
        self.assertNotEqual(original, changed)
        self.byte_overrides[path] = changed
        self.assert_rejected("approved graph input differs: Cargo.toml")

    def test_dependency_kind_change_is_rejected_with_unchanged_lock(self):
        path = checker.ROOT / "crates/searchright/Cargo.toml"
        original = self.real_read_bytes(path)
        changed = original.replace(b"[dev-dependencies]", b"[build-dependencies]", 1)
        self.assertNotEqual(original, changed)
        self.byte_overrides[path] = changed
        self.assert_rejected("approved graph input differs: crates/searchright/Cargo.toml")

    def test_vendored_manifest_and_cargo_config_are_bound(self):
        for relative in ("third_party/noyalib/Cargo.toml", ".cargo/config.toml"):
            with self.subTest(path=relative):
                self.byte_overrides.clear()
                path = checker.ROOT / relative
                self.byte_overrides[path] = self.real_read_bytes(path) + b"\n# changed scope\n"
                self.assert_rejected("approved graph input differs")

    def test_absent_cargo_configuration_cannot_be_added(self):
        for relative in (".cargo/config", "crates/.cargo/config.toml"):
            with self.subTest(path=relative):
                self.byte_overrides.clear()
                self.assertIsNone(self.receipt["source_scope"]["files_sha256"][relative])
                self.byte_overrides[checker.ROOT / relative] = b"[net]\noffline = true\n"
                self.assert_rejected("approved graph input differs")

    def test_missing_manifest_fails_closed(self):
        self.byte_overrides[checker.ROOT / "crates/searchright-mcp/Cargo.toml"] = FileNotFoundError()
        self.assert_rejected("approved graph input is missing")

    def test_proposal_fields_cannot_depart_from_the_approved_entry(self):
        original = copy.deepcopy(self.ledger)
        for field, value in (
            ("checksum", "0" * 64), ("registry_source", "registry+https://example.invalid"),
            ("version", "1.1.6"), ("criteria", "safe-to-run"),
            ("inventory_entry_id", "SR-846-REVIEW-999"),
            ("decision_evidence", [checker.REQUIRED_ISSUE]),
            ("decided_at", "2026-12-16T00:00:00Z"), ("risk_summary", "audited and safe"),
        ):
            with self.subTest(field=field):
                self.ledger = copy.deepcopy(original)
                self.proposal()[field] = value
                self.assert_rejected("differs from the exact December decision evidence")

    def test_wrong_owner_and_relabelled_decision_are_rejected(self):
        self.proposal()["owner"] = "agent"
        self.assert_rejected("wrong accountable owner")
        self.proposal()["owner"] = checker.REQUIRED_OWNER
        self.proposal()["owner_decision_id"] = "new-blanket-approval"
        self.assert_rejected("review deadline")

    def test_windows_result_is_not_approved_for_deployment(self):
        self.assertEqual(self.proposal("windows-result")["criteria"], "safe-to-run")
        self.proposal("windows-result")["criteria"] = "safe-to-deploy"
        self.assert_rejected("differs from the exact December decision evidence")

    def test_pending_proposal_does_not_authorise_an_effective_entry(self):
        self.proposal()["status"] = "not_authorized"
        self.assert_rejected("lack exact approvals")

    def test_complete_decision_cannot_silently_drop_a_new_record(self):
        proposal = self.proposal()
        self.ledger["proposals"].remove(proposal)
        del self.config["exemptions"][proposal["crate"]]
        self.assert_rejected("complete exact 232-entry decision")

    def test_complete_decision_cannot_silently_retire_a_new_record(self):
        proposal = self.proposal()
        proposal["status"] = "retired"
        del self.config["exemptions"][proposal["crate"]]
        self.assert_rejected("complete exact 232-entry decision")

    def test_closure_history_keeps_missing_entire_decision_visible(self):
        self.ledger["proposals"] = [p for p in self.ledger["proposals"]
                                    if p.get("owner_decision_id") != checker.DECEMBER_ID]
        self.config["exemptions"] = {}
        self.assert_rejected("complete exact 232-entry decision")

    def test_stripping_every_mutable_decision_marker_still_fails_closed(self):
        self.ledger["proposals"] = [p for p in self.ledger["proposals"]
                                    if p.get("owner_decision_id") != checker.DECEMBER_ID]
        for proposal in self.ledger["proposals"]:
            proposal.pop("history_transition", None)
        self.config["exemptions"] = {}
        self.assert_rejected("complete exact 232-entry decision")

    def test_additional_package_and_baseline_notes_are_rejected(self):
        self.config["exemptions"]["unapproved-package"] = [{
            "version": "1.0.0", "criteria": "safe-to-deploy",
            "notes": checker.december_governance_note(),
        }]
        self.assert_rejected("lack exact approvals")
        del self.config["exemptions"]["unapproved-package"]
        self.config["exemptions"]["aho-corasick"][0]["notes"] = "historical approval"
        self.assert_rejected("governance notes")

    def test_duplicate_ids_remain_rejected(self):
        self.ledger["proposals"].append(copy.deepcopy(self.proposal()))
        self.assert_rejected("duplicate exemption proposal id")

    def test_publisher_trust_and_peer_allowlist_still_apply(self):
        self.config["trusted"] = {"aho-corasick": [{"user-id": 1}]}
        self.assert_rejected("publisher trust")
        del self.config["trusted"]
        self.config["imports"]["new-peer"] = {"url": "https://example.invalid/audits.toml"}
        self.assert_rejected("peer registry")

    def test_all_259_original_decisions_are_reconstructible(self):
        original = checker.historical_ledger_before_december(self.ledger)
        digest = hashlib.sha256(json.dumps(original, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        self.assertEqual(digest, self.receipt["historical_ledger_before"]["canonical_content_sha256"])
        self.assertEqual(len(original["proposals"]), 259)
        self.assertEqual(sum(p["status"] == "approved" for p in original["proposals"]), 218)
        self.assertEqual(str(checker.REQUIRED_REVIEW_BY), "2026-11-10")
        self.assertEqual(str(checker.TRACK06_EXPIRY), "2026-09-29")

    def test_original_decision_fields_cannot_be_rewritten(self):
        original = copy.deepcopy(self.ledger)
        for field, value in (("expires_at", "2026-12-31"), ("owner", "agent"),
                             ("decided_at", checker.DECEMBER_RECORDED_AT),
                             ("decision_evidence", [checker.DECEMBER_RECEIPT])):
            with self.subTest(field=field):
                self.ledger = copy.deepcopy(original)
                next(p for p in self.ledger["proposals"] if p["id"] == "CVX-0001")[field] = value
                self.assert_rejected("preserve the original historical approval ledger")

    def test_six_retirement_candidates_are_not_in_new_scope(self):
        ids = {p["id"] for p in self.receipt["historical_retirement_candidates"]}
        self.assertEqual(ids, {"CVX-0058", "CVX-0113", "CVX-0161", "CVX-0162", "CVX-0163", "CVX-0165"})
        effective = {(n, e["version"]) for n, es in self.config["exemptions"].items() for e in es}
        for p in self.ledger["proposals"]:
            if p["id"] in ids:
                self.assertEqual(p["status"], "retired")
                self.assertEqual(p["expires_at"], "2026-11-10")
                self.assertNotIn((p["crate"], p["version"]), effective)

    def test_unsupported_roots_are_not_reactivated(self):
        for pid in ("CVX-0145", "CVX-0150", "CVX-0195"):
            p = next(p for p in self.ledger["proposals"] if p["id"] == pid)
            self.assertEqual(p["status"], "expired")
            self.assertEqual(p["expires_at"], "2026-11-10")
        for crate in ("rustls", "rustls-webpki", "tokio"):
            self.assertEqual(self.proposal(crate)["status"], "approved")
        untrusted = [e["version"] for e in self.config["exemptions"]["untrusted"]]
        self.assertEqual(set(untrusted), {"0.7.1", "0.9.0"})

    def test_closure_cannot_reactivate_an_old_decision(self):
        next(p for p in self.ledger["proposals"] if p["id"] == "CVX-0001")["status"] = "approved"
        self.assert_rejected("historical approval transition differs")


if __name__ == "__main__":
    unittest.main()
