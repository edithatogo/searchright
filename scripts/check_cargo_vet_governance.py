#!/usr/bin/env python3
"""Fail closed on unapproved cargo-vet imports, trust and exemptions."""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
STORE = ROOT / "supply-chain"
APPROVED_IMPORTS = {
    "bytecode-alliance": "https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/supply-chain/audits.toml",
    "embark-studios": "https://raw.githubusercontent.com/EmbarkStudios/rust-ecosystem/main/audits.toml",
    "mozilla": "https://raw.githubusercontent.com/mozilla/supply-chain/main/audits.toml",
    "zcash": "https://raw.githubusercontent.com/zcash/rust-ecosystem/main/supply-chain/audits.toml",
}
EXACT_VERSION = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]+)?$")
REQUIRED_OWNER = "edithatogo"
REQUIRED_ISSUE = "https://github.com/edithatogo/searchright/issues/241"
REQUIRED_REVIEW_BY = dt.date(2026, 11, 10)
REQUIRED_RATIONALE = (
    "locked baseline dependency required by current workspace; no qualifying "
    "imported audit yet; temporary backlog exception, not an audit or safety certification"
)
TRACK06_ID = "CVX-0259"
TRACK06_ISSUE = "https://github.com/edithatogo/searchright/issues/89"
TRACK06_DECIDED_AT = "2026-08-30T09:01:04Z"
TRACK06_EXPIRY = dt.date(2026, 9, 29)
TRACK06_RATIONALE = (
    "Track 06 locked quick-xml 0.41.0 default-only feature configuration; "
    "owner explicitly accepts unresolved package-wide audit risk until 2026-09-29; "
    "not an audit or safety certification"
)
TRACK06_RECEIPT = "verification/receipts/track-06-dependency-risk-approval.json"
TRACK06_CHECKSUM = "e660451e55124f798a69a5af3f49ccfbefbd41910eefd25caf2393e1f3473ec1"

DECEMBER_ID = "SR-20261217-232"
DECEMBER_RECEIPT = "verification/receipts/track-16-dependency-risk-approval-20261217.json"
DECEMBER_RECEIPT_SHA256 = "c1ff8a5059ef2ba484c8bd031c0471d0328f90d962416a26237879813cab3dde"
DECEMBER_INVENTORY = "verification/receipts/track-16-dependency-risk-inventory-20261217.json"
DECEMBER_INVENTORY_SHA256 = "cec90b4644f0282a34b4263f9983abed13ee7b9f08a37daf8974bca20c6194b3"
DECEMBER_BASELINE = "83431d632ec01ce51af1ea5eb49e9feb86cf6a5b"
DECEMBER_LOCK_SHA256 = "8bbb29a9386fc2bbd13a96197271e85552bb814b3e8f9da89ead7a6448387e85"
DECEMBER_RECORDED_AT = "2026-12-17T09:36:03Z"
DECEMBER_START = dt.date(2026, 12, 17)
DECEMBER_EXPIRY = dt.date(2026, 12, 31)
DECEMBER_RATIONALE = (
    "Owner-approved exact current dependency-risk acceptance for SR-20261217-232 "
    "through 2026-12-31; unresolved source-review backlog, not an audit or safety certification"
)
DECEMBER_REPLACEMENT_PLAN = (
    "Replace this exact temporary acceptance with qualifying peer or Searchright source-audit "
    "evidence before 2026-12-31; prioritize cryptography/TLS, network runtimes, native build "
    "code and proc macros; no automatic renewal."
)
DECEMBER_CLOSURE_REASON = (
    "Historical approval expired after 2026-11-10; retained without renewal. "
    "Current scope is represented by separate December decision records."
)


def read_bytes(path: Path) -> bytes:
    return path.read_bytes()


def load_bound_json(relative: str, digest: str, errors: list[str]) -> dict[str, Any] | None:
    """A proposal document alone never authorises the separate owner decision."""
    try:
        content = read_bytes(ROOT / relative)
        if hashlib.sha256(content).hexdigest() != digest:
            errors.append(f"December decision evidence digest differs: {relative}")
            return None
        value = json.loads(content)
        if not isinstance(value, dict):
            raise ValueError("expected an object")
        return value
    except (OSError, ValueError) as error:
        errors.append(f"cannot read December decision evidence {relative}: {type(error).__name__}")
        return None


def historical_ledger_before_december(ledger: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the original decisions without replacing their original fields."""
    original = dict(ledger)
    proposals = []
    for proposal in ledger.get("proposals", []):
        if proposal.get("owner_decision_id") == DECEMBER_ID:
            continue
        preserved = dict(proposal)
        transition = preserved.get("history_transition", {})
        if transition.get("decision_id") == DECEMBER_ID:
            preserved.pop("history_transition")
            preserved["status"] = transition.get("previous_status")
        proposals.append(preserved)
    original["proposals"] = proposals
    return original


def check_december_scope(
    ledger: dict[str, Any], errors: list[str]
) -> dict[str, dict[str, Any]] | None:
    """Validate only the explicitly approved current graph, never a future scope."""
    receipt = load_bound_json(DECEMBER_RECEIPT, DECEMBER_RECEIPT_SHA256, errors)
    inventory = load_bound_json(DECEMBER_INVENTORY, DECEMBER_INVENTORY_SHA256, errors)
    if receipt is None or inventory is None:
        return None
    if (
        receipt.get("decision_id"), receipt.get("decision"), receipt.get("accountable_owner"),
        receipt.get("recorded_at_utc"), receipt.get("expires_at"),
        receipt.get("approved_inventory_path"), receipt.get("approved_inventory_sha256"),
        receipt.get("baseline_source_revision"), receipt.get("cargo_lock_sha256"),
        receipt.get("approved_tuple_count"), receipt.get("decision_source", {}).get("verbatim_statement"),
    ) != (
        DECEMBER_ID, "approved", REQUIRED_OWNER, DECEMBER_RECORDED_AT, str(DECEMBER_EXPIRY),
        DECEMBER_INVENTORY, DECEMBER_INVENTORY_SHA256, DECEMBER_BASELINE,
        DECEMBER_LOCK_SHA256, 232, "I approve",
    ):
        errors.append("December receipt differs from the explicit owner decision")
    if (inventory.get("head_sha"), inventory.get("cargo_lock_sha256")) != (
        DECEMBER_BASELINE, DECEMBER_LOCK_SHA256,
    ):
        errors.append("December inventory differs from the approved baseline")

    bindings = {"Cargo.lock": DECEMBER_LOCK_SHA256, **receipt["source_scope"]["files_sha256"]}
    for relative, expected in bindings.items():
        try:
            content = read_bytes(ROOT / relative)
        except FileNotFoundError:
            if expected is not None:
                errors.append(f"December approved graph input is missing: {relative}")
            continue
        except OSError as error:
            errors.append(f"cannot read December graph input {relative}: {type(error).__name__}")
            continue
        if expected is None or hashlib.sha256(content).hexdigest() != expected:
            errors.append(f"December approved graph input differs: {relative}")

    original = historical_ledger_before_december(ledger)
    historical_digest = hashlib.sha256(
        json.dumps(original, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()
    if historical_digest != receipt["historical_ledger_before"]["canonical_content_sha256"]:
        errors.append("December decision must preserve the original historical approval ledger")
    retired = {row["id"]: row["basis"] for row in receipt["historical_retirement_candidates"]}
    for proposal in ledger.get("proposals", []):
        transition = proposal.get("history_transition")
        if transition is None:
            continue
        expected = {
            "decision_id": DECEMBER_ID, "previous_status": "approved",
            "recorded_at": DECEMBER_RECORDED_AT, "evidence": DECEMBER_RECEIPT,
            "reason": retired.get(proposal["id"], DECEMBER_CLOSURE_REASON),
        }
        expected_status = "retired" if proposal["id"] in retired else "expired"
        if transition != expected or proposal.get("status") != expected_status:
            errors.append(f"historical approval transition differs: {proposal.get('id')}")

    entries = inventory["entries"]
    tuples = {(e["crate"], e["version"], e["required_criterion"]) for e in entries}
    counts = {criterion: sum(e["required_criterion"] == criterion for e in entries)
              for criterion in ("safe-to-deploy", "safe-to-run")}
    if len(entries) != 232 or len(tuples) != 232 or counts != {"safe-to-deploy": 214, "safe-to-run": 18}:
        errors.append("December inventory does not contain the exact approved 232 criterion tuples")
    locked = load_toml(ROOT / "Cargo.lock").get("package", [])
    for entry in entries:
        selected = [p for p in locked if (p.get("name"), p.get("version")) == (entry["crate"], entry["version"])]
        if len(selected) != 1 or any(
            p.get("checksum") != entry["crate_archive_sha256"]
            or p.get("source") != entry["registry_source"]
            or p.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
            for p in selected
        ):
            errors.append(f"December approved locked identity differs: {entry['crate']} {entry['version']}")
    scope = {f"CVX-{index:04d}": entry for index, entry in enumerate(entries, 260)}
    expected_active = {
        (proposal_id, entry["crate"], entry["version"], entry["required_criterion"])
        for proposal_id, entry in scope.items()
    }
    actual_active = [
        (p.get("id"), p.get("crate"), p.get("version"), p.get("criteria"))
        for p in ledger.get("proposals", [])
        if p.get("owner_decision_id") == DECEMBER_ID and p.get("status") == "approved"
    ]
    if len(actual_active) != 232 or set(actual_active) != expected_active:
        errors.append("December active approval records must equal the complete exact 232-entry decision")
    return scope


def check_december_proposal(
    proposal: dict[str, Any], scope: dict[str, dict[str, Any]] | None, errors: list[str]
) -> None:
    if scope is None:
        return  # Missing or modified evidence already failed closed.
    entry = scope.get(proposal.get("id", ""))
    if entry is None:
        errors.append(f"proposal {proposal.get('id')} is outside the exact December approval")
        return
    expected = {
        "crate": entry["crate"], "version": entry["version"], "criteria": entry["required_criterion"],
        "owner_decision_id": DECEMBER_ID, "inventory_entry_id": entry["inventory_id"],
        "registry_source": entry["registry_source"], "checksum": entry["crate_archive_sha256"],
        "risk_summary": entry["risk_summary"], "replacement_plan": DECEMBER_REPLACEMENT_PLAN,
        "proposed_at": DECEMBER_RECORDED_AT, "decided_at": DECEMBER_RECORDED_AT,
        "decision_evidence": [DECEMBER_RECEIPT],
    }
    if any(proposal.get(key) != value for key, value in expected.items()):
        errors.append(f"proposal {proposal.get('id')} differs from the exact December decision evidence")


def december_governance_note() -> str:
    return (
        f"accountable_owner={REQUIRED_OWNER}; issue={REQUIRED_ISSUE}; decision={DECEMBER_ID}; "
        f"approved_on={DECEMBER_RECORDED_AT}; review_by={DECEMBER_EXPIRY}; "
        f"rationale={DECEMBER_RATIONALE}"
    )


def check_track06_scope(errors: list[str]) -> None:
    """The exception cannot silently follow a version or resolved-feature change."""
    packages = load_toml(ROOT / "Cargo.lock").get("package", [])
    selected = [p for p in packages if p.get("name") == "quick-xml"]
    if len(selected) != 1 or any(
        p.get("version") != "0.41.0" or p.get("checksum") != TRACK06_CHECKSUM
        or p.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
        for p in selected
    ):
        errors.append("Track 06 quick-xml locked identity differs from owner approval")
        return
    try:
        for feature_flags in ([], ["--all-features"]):
            result = subprocess.run(
                ["cargo", "metadata", "--locked", "--offline", "--format-version", "1", *feature_flags],
                cwd=ROOT, capture_output=True, text=True, check=True, timeout=120,
            )
            metadata = json.loads(result.stdout)
            ids = {p["id"] for p in metadata["packages"] if p["name"] == "quick-xml"}
            nodes = [n for n in metadata["resolve"]["nodes"] if n["id"] in ids]
            if len(nodes) != 1 or nodes[0]["features"] != ["default"]:
                errors.append("Track 06 quick-xml resolved features differ from owner approval")
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError) as error:
        errors.append(f"cannot verify Track 06 resolved feature scope: {type(error).__name__}")


def load_toml(path: Path) -> dict[str, Any]:
    with path.open("rb") as handle:
        return tomllib.load(handle)


def load_json(path: Path) -> dict[str, Any]:
    with path.open(encoding="utf-8") as handle:
        return json.load(handle)


def main() -> int:
    errors: list[str] = []
    config = load_toml(STORE / "config.toml")
    ledger = load_json(STORE / "exemption-proposals.json")

    imports = config.get("imports", {})
    observed_imports = {name: value.get("url") for name, value in imports.items()}
    if observed_imports != APPROVED_IMPORTS:
        errors.append("cargo-vet imports differ from the exact approved peer registry allowlist")

    if config.get("trusted"):
        errors.append("cargo-vet publisher trust is prohibited")

    proposals = ledger.get("proposals", [])
    today = dt.date.today()
    december_approved = {
        (p.get("crate"), p.get("version"), p.get("criteria")) for p in proposals
        if p.get("owner_decision_id") == DECEMBER_ID and p.get("status") == "approved"
    }
    # Current authority cannot disappear by stripping mutable ledger markers.
    # Tests may explicitly replay earlier runner dates without applying a later decision.
    december_present = today >= DECEMBER_START or any(
        p.get("owner_decision_id") == DECEMBER_ID
        or p.get("history_transition", {}).get("decision_id") == DECEMBER_ID
        for p in proposals
    )
    december_scope = check_december_scope(ledger, errors) if december_present else None
    approved: set[tuple[str, str, str]] = set()
    seen_ids: set[str] = set()
    maximum_days = ledger.get("policy", {}).get("maximum_duration_days")
    if maximum_days != 90:
        errors.append("maximum exemption duration must remain 90 days")

    for proposal in proposals:
        proposal_id = proposal.get("id")
        if proposal_id in seen_ids:
            errors.append(f"duplicate exemption proposal id: {proposal_id}")
        seen_ids.add(proposal_id)
        version = proposal.get("version", "")
        if not EXACT_VERSION.fullmatch(version):
            errors.append(f"proposal {proposal_id} does not use an exact crate version")
        try:
            proposed_at = dt.datetime.fromisoformat(proposal["proposed_at"].replace("Z", "+00:00")).date()
            expires_at = dt.date.fromisoformat(proposal["expires_at"])
        except (KeyError, TypeError, ValueError):
            errors.append(f"proposal {proposal_id} has invalid dates")
            continue
        if expires_at <= proposed_at or (expires_at - proposed_at).days > 90:
            errors.append(f"proposal {proposal_id} exceeds the bounded exemption duration")
        if proposal.get("status") == "approved":
            track06 = proposal_id == TRACK06_ID
            december = proposal.get("owner_decision_id") == DECEMBER_ID
            if december:
                check_december_proposal(proposal, december_scope, errors)
                if proposed_at > today:
                    errors.append(f"approved proposal {proposal_id} predates the December owner decision")
            if proposal.get("crate") == "quick-xml" and not track06:
                errors.append("quick-xml requires the exact Track 06 owner decision id")
            required = ("owner", "rationale", "risk_summary", "replacement_plan", "linked_issue", "decided_at", "decision_evidence")
            if any(not proposal.get(field) for field in required):
                errors.append(f"approved proposal {proposal_id} lacks accountable decision evidence")
            if expires_at < today:
                errors.append(f"approved proposal {proposal_id} is expired")
            if proposal.get("owner") != REQUIRED_OWNER:
                errors.append(f"approved proposal {proposal_id} has the wrong accountable owner")
            if proposal.get("linked_issue") != (TRACK06_ISSUE if track06 else REQUIRED_ISSUE):
                errors.append(f"approved proposal {proposal_id} has the wrong linked issue")
            expected_expiry = DECEMBER_EXPIRY if december else (TRACK06_EXPIRY if track06 else REQUIRED_REVIEW_BY)
            if expires_at != expected_expiry:
                errors.append(f"approved proposal {proposal_id} has the wrong review deadline")
            expected_rationale = DECEMBER_RATIONALE if december else (TRACK06_RATIONALE if track06 else REQUIRED_RATIONALE)
            if proposal.get("rationale") != expected_rationale:
                errors.append(f"approved proposal {proposal_id} has altered rationale")
            if track06:
                if (proposal.get("crate"), version, proposal.get("criteria")) != ("quick-xml", "0.41.0", "safe-to-deploy"):
                    errors.append("Track 06 approval has altered dependency or criterion")
                if proposal.get("decided_at") != TRACK06_DECIDED_AT or proposal.get("decision_evidence") != [TRACK06_RECEIPT]:
                    errors.append("Track 06 approval has altered decision evidence")
                try:
                    receipt = load_json(ROOT / TRACK06_RECEIPT)
                except (OSError, ValueError):
                    receipt = {}
                if receipt.get("linked_issue") != TRACK06_ISSUE:
                    errors.append("Track 06 receipt has the wrong linked issue")
                if (receipt.get("decision"), receipt.get("owner"), receipt.get("checksum"), receipt.get("expires_at"), receipt.get("features"), receipt.get("crate"), receipt.get("version"), receipt.get("criterion"), receipt.get("recorded_at"), receipt.get("track_id")) != (
                    "approved", REQUIRED_OWNER, TRACK06_CHECKSUM, "2026-09-29", ["default"], "quick-xml", "0.41.0", "safe-to-deploy", TRACK06_DECIDED_AT, "06"
                ):
                    errors.append("Track 06 risk approval receipt differs from approved scope")
                check_track06_scope(errors)
            approved.add((proposal.get("crate", ""), version, proposal.get("criteria", "")))

    exemptions = config.get("exemptions", {})
    effective: set[tuple[str, str, str]] = set()
    for crate, entries in exemptions.items():
        for entry in entries:
            criteria = entry.get("criteria", [])
            if isinstance(criteria, str):
                criteria = [criteria]
            expected_note = (
                f"accountable_owner={REQUIRED_OWNER}; issue={REQUIRED_ISSUE}; "
                f"approved_on=2026-08-12T00:00:00+10:00; review_by={REQUIRED_REVIEW_BY}; "
                f"rationale={REQUIRED_RATIONALE}"
            )
            if crate == "quick-xml" and entry.get("version") == "0.41.0":
                expected_note = (
                    f"accountable_owner={REQUIRED_OWNER}; issue={TRACK06_ISSUE}; "
                    f"approved_on={TRACK06_DECIDED_AT}; review_by={TRACK06_EXPIRY}; "
                    f"rationale={TRACK06_RATIONALE}"
                )
            if any((crate, entry.get("version"), criterion) in december_approved for criterion in criteria):
                expected_note = december_governance_note()
            if entry.get("notes") != expected_note:
                errors.append(f"cargo-vet exemption {crate} {entry.get('version')} has missing or altered governance notes")
            if entry.get("suggest", True) is not True:
                errors.append(f"cargo-vet exemption {crate} {entry.get('version')} must remain suggested for review")
            for criterion in criteria:
                effective.add((crate, entry.get("version", ""), criterion))

    if effective != approved:
        missing_approvals = sorted(effective - approved)
        stale_approvals = sorted(approved - effective)
        if missing_approvals:
            errors.append(f"effective cargo-vet exemptions lack exact approvals: {missing_approvals}")
        if stale_approvals:
            errors.append(f"approved ledger entries lack exact effective exemptions: {stale_approvals}")

    receipt = {
        "schema_version": "org.searchright.cargo-vet-governance-check.v1",
        "status": "failed" if errors else "passed",
        "approved_imports": sorted(observed_imports),
        "proposal_count": len(proposals),
        "approved_proposal_count": sum(item.get("status") == "approved" for item in proposals),
        "effective_exemption_count": len(effective),
        "active_owner_decisions": [DECEMBER_ID] if december_approved else [],
        "errors": errors,
        "limitations": [
            "This check validates governance metadata and exact peer import URLs; it does not audit dependency source code.",
            "Approved exemptions are temporary backlog risk acceptances, not dependency audits or safety certification.",
        ],
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
