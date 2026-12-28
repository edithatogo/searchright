# Plan: 41 Temporal acquisition and versioned living-search corpora

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **fixture_proven**.

GitHub issue key: `track-41`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-41-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-41-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [x] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-41-phase-3 -->

- [x] **41.1 — Distinct logical corpus/content revision/observation/run/attempt/profile identities**
  - Prerequisite: 40.1–2; immutable identity tests.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **41.2 — New, changed, withdrawn, corrected and delayed-index source observations**
  - Prerequisite: 41.1; three-wave delta fixtures.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **41.3 — Narrow safe invalidation for strategy, metadata, vocabulary and identity changes**
  - Prerequisite: 41.2; dependency-change metamorphic fixtures.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **41.4 — Full-replay equivalence versus incremental results**
  - Prerequisite: 41.3; property tests and explicit ordering semantics.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **41.5 — Qualify Salsa/DVC against simple existing Rust/CI baseline**
  - Prerequisite: 41.4; measured value/maintenance/rollback decision.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-41-phase-4 -->

- [x] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
  - [x] Review fix: Independent read-only Conductor review on 124867340d3ae0492c524614a3595dcb690eda13 found 0 blocking defects across T41-A001..T41-A005 (minor current_record_ids note recorded); hosted 3-OS CI run 52232912644 passed. External task 41.2 (authorised live multi-wave observations) and RSS/latency profiling remain open.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
