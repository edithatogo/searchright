# Plan: 44 Generic versioned corpus and downstream-research handoff

Current status: **source_implemented**. Implementation state: **source_implemented**. Evidence level: **fixture_proven**.

GitHub issue key: `track-44`. Task identities are retained from `conductor/refinements/38-44-search-scope-20261110.json`.

## Phase 1: Source implementation

<!-- github-subissue-key: track-44-phase-1 -->

- [x] Implement every acceptance assertion with source symbols, tests and explicit evidence boundaries.

## Phase 2: Source-level verification

<!-- github-subissue-key: track-44-phase-2 -->

- [x] Historical network-free source validation exists; it does not prove the revised behaviour.
- [x] Re-run the static source/evidence validators on the exact revised head.

## Phase 3: Higher-evidence gates

<!-- github-subissue-key: track-44-phase-3 -->

- [x] **44.1 — Consumer-neutral versioned CSL+sidecar+rights+identity manifest**
  - Prerequisite: 40/42; reference resolution and access invariants.
  - Acceptance command: `cargo test --locked -p searchright-interchange`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [x] **44.2 — Deterministic full and delta corpora with typed change notices**
  - Prerequisite: 44.1/41; full-replay fixture parity.
  - Acceptance command: `cargo test --locked -p searchright-living`.
  - Verification: recorded by the roadmap's completion evidence; the command alone is not a receipt.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **44.3 — Optional tobac/voiage adapter, with no invented effect or risk-of-bias calculation**
  - Prerequisite: 44.2; real downstream parse and loss accounting.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **44.4 — Consumer compatibility, SemVer, access and tamper negative tests**
  - Prerequisite: 44.3; two independently qualified imports.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

- [ ] **44.5 — Reproducible package and versioned API release once exact-head gates pass**
  - Prerequisite: 44.4; no publication/registry acceptance claim.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Phase 4: Review and closeout

<!-- github-subissue-key: track-44-phase-4 -->

- [x] Follow the installed Conductor review skill, recording findings and verification limits.
- [ ] Apply findings and pass exact-head compiler, security and applicable live/consumer acceptance checks.
  - [x] Review fix: Independent read-only Conductor review on 124867340d3ae0492c524614a3595dcb690eda13 found 0 blocking defects across T44-A001..T44-A005 (minor report-digest/consumer-kind notes recorded), citing PR #933 repair 12486734 for Gitleaks/Presidio false positives and corpus_delta_stream precondition coverage; hosted 3-OS CI run 52232912644 passed. External tasks 44.3..44.5 remain open.
- [ ] Archive only after every applicable assertion, provenance and external gate is evidenced; otherwise retain active status.
