# Plan: 43 Search strategy auditing and SEARCH-REPLAY evaluation

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **fixture_proven**.

GitHub issue key: `track-43`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-43-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-43-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [x] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-43-phase-3 -->

- [x] **43.1 — Evidence-location-aware PRESS/PRISMA-S strategy audit**
  - Prerequisite: Existing standards; distinguish missing, ambiguous, contradictory, inaccessible.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **43.2 — Literal and plausible query reconstruction scenarios with frozen assumptions**
  - Prerequisite: 43.1; negative tests for auto-repair.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **43.3 — Record-set differences, known-study retention and interpretation uncertainty envelopes**
  - Prerequisite: 43.2/38.6; index drift separate and no false confidence intervals.
  - Acceptance command: `cargo test --locked -p searchright-validation`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **43.4 — Optional agent audits with deterministic verification and human amendments**
  - Prerequisite: 43.1–3; prompt injection and false expert-independence tests.
  - Acceptance command: `cargo test --locked -p searchright-agent`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **43.5 — SEARCH-REPLAY pilot/confirmation protocol, research datasets and publication contracts**
  - Prerequisite: 43.3–4; independently reviewable design and rights gates.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-43-phase-4 -->

- [x] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
  - [x] Review fix: Independent read-only Conductor review on 124867340d3ae0492c524614a3595dcb690eda13 found 0 blocking defects across T43-A001..T43-A005 (minor jaccard/newline/amendment-binding notes recorded); hosted 3-OS CI run 52232912644 passed. External task 43.5 (SEARCH-REPLAY R7 registration, owner approval, sampling frames, human assessors) remains open.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
