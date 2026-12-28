# Plan: 42 Search provenance, integrity notices and independent evidence packages

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **source_verified**.

GitHub issue key: `track-42`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-42-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-42-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [ ] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-42-phase-3 -->

- [ ] **42.1 — Reference-field provenance and rights sidecars with source observation links**
  - Prerequisite: 40.2/38.5; fail unresolved identities and restricted disclosures.
  - Acceptance command: `cargo test --locked -p searchright-provenance`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **42.2 — Deterministic manifest of native query, source, CSL, sidecar, code and environment revisions**
  - Prerequisite: 42.1; cross-platform content and tamper tests.
  - Acceptance command: `cargo test --locked -p searchright-provenance`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **42.3 — Correction, withdrawal and retraction notices, without changing downstream conclusions**
  - Prerequisite: 42.2; notification propagation tests.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **42.4 — Independent preserved-input replay and missing/tampered asset rejection**
  - Prerequisite: 42.2–3; non-author verifier fixture.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **42.5 — Evaluate RO-Crate compatibility, optional TLSNotary and OpenLineage**
  - Prerequisite: 42.4; independently validated versions and no fabricated proof.
  - Acceptance command: `python scripts/validate_repository.py`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-42-phase-4 -->

- [ ] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
