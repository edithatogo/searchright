# Plan: 38 Bounded live search, recovery and source receipts

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **source_verified**.

GitHub issue key: `track-38`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-38-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-38-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [ ] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-38-phase-3 -->

- [ ] **38.1 — Authorised provider contracts and explicit query/source/budget policy**
  - Prerequisite: Provider contract fixtures; fail-closed unauthorized requests.
  - Acceptance command: `cargo test --locked -p evidence-search-core`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **38.2 — PubMed and Europe PMC cursor paging through the existing shared runtime**
  - Prerequisite: 38.1; retry/429, failed-page, duplicate-page fixtures.
  - Acceptance command: `cargo test --locked -p searchright-connectors`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **38.3 — Atomic checkpoints, resume and idempotent record emission**
  - Prerequisite: 38.2; crash/restart and cancellation fixture.
  - Acceptance command: `cargo test --locked -p evidence-search-core -p searchright-store`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **38.4 — CLI/MCP parity with denied-by-default consequential operations**
  - Prerequisite: 38.3; same query, source, identity and approval semantics.
  - Acceptance command: `cargo test --locked -p searchright-cli -p searchright-mcp`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **38.5 — Canonical CSL export plus source-record retention and loss receipts**
  - Prerequisite: 38.4 and 40.1; no dropped/native source records.
  - Acceptance command: `cargo test --locked -p searchright-interchange`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **38.6 — Authorised two-source live run and independent retained-input replay**
  - Prerequisite: 38.5, rights and access; externally checked redacted receipts.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-38-phase-4 -->

- [ ] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
