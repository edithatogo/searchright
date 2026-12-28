# Plan: 39 Conditional dialect semantics and translation fidelity

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **fixture_proven**.

GitHub issue key: `track-39`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-39-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-39-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [x] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-39-phase-3 -->

- [x] **39.1 — Supported Boolean, field, proximity, truncation and controlled-vocabulary model**
  - Prerequisite: Existing compiler fixtures; unsupported semantics explicit Unknown.
  - Acceptance command: `cargo test --locked -p evidence-search-core`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **39.2 — Semantic comparison classification under declared assumptions**
  - Prerequisite: 39.1; equivalence/broadening/narrowing/incomparable/unknown fixtures.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **39.3 — Property and metamorphic differential tests with verified witnesses**
  - Prerequisite: 39.2; independently evaluated counterexamples.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **39.4 — Measure OxiDD/SMT reuse against existing implementation, do not adopt without benefit**
  - Prerequisite: 39.3; memory, security, MSRV, licence, maintenance and parity report.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **39.5 — Held-out real expert strategies and known-study retention benchmark**
  - Prerequisite: 39.1–4, lawful source access and independent assessors.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-39-phase-4 -->

- [x] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
  - [x] Review fix: Independent read-only Conductor review on 124867340d3ae0492c524614a3595dcb690eda13 found 0 blocking defects across T39-A001..T39-A005 (minor witness depth/validation notes recorded); hosted 3-OS CI run 52232912644 passed. External task 39.5 (held-out real expert strategies and live retrieval checks) remains open.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
