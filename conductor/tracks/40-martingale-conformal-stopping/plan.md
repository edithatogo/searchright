# Plan: 40 Canonical CSL-JSON and downstream consumer interoperability

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **fixture_proven**.

GitHub issue key: `track-40`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-40-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-40-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [x] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-40-phase-3 -->

- [x] **40.1 — Canonical CSL-JSON ID/order/field-preservation and content-revision primitive**
  - Prerequisite: Existing serde_json/blake3, no new deps, adversarial unit tests.
  - Acceptance command: `cargo test --locked -p searchright-interchange csl_corpus`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **40.2 — Versioned rights, lineage, source-record, citation-edge, affiliation and identity sidecars**
  - Prerequisite: 40.1; upstream CSL schema and cross-artifact invariants.
  - Acceptance command: `python scripts/validate_repository.py`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **40.3 — Pinned ASReview CSV/RIS import and optional extension with corpus-to-label crosswalk**
  - Prerequisite: 40.2; real ASReview consumer tests, no Searchright screening model.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **40.4 — Pinned pybibx adapter with truthful supported data source/neutral export**
  - Prerequisite: 40.2; real pybibx import and field-loss report.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **40.5 — bibliometrix and VOSviewer imports preserving available citation/affiliation edges**
  - Prerequisite: 40.2; independent expected-count and missingness fixtures.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **40.6 — Negative round-trip tests across consumers and immutable revision-bound return events**
  - Prerequisite: 40.3–40.5; no canonical overwrite or silent loss.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-40-phase-4 -->

- [x] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
  - [x] Review fix: Independent read-only Conductor review on 124867340d3ae0492c524614a3595dcb690eda13 found 0 blocking defects across T40-A001..T40-A006 (minor Withdrawn-edge projection and legacy spec notes recorded); hosted 3-OS CI run 52232912644 passed. External consumer tasks 40.3..40.6 remain open.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
