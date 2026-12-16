<!-- searchright-issue-key: track-42-phase-3-task-02 -->
# Track 42 / Phase 3 / Task 02

Parent phase key: `track-42-phase-3`
Conductor plan: `conductor/tracks/42-subdocument-entailment-retraction/plan.md`
Canonical task state: **open evidence or implementation task**.

## Canonical task

- [ ] **42.2 — Deterministic manifest of native query, source, CSL, sidecar, code and environment revisions**
  - Prerequisite: 42.1; cross-platform content and tamper tests.
  - Acceptance command: `cargo test --locked -p searchright-provenance`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Completion and evidence contract

- This issue mirrors one top-level checklist item in the Conductor plan.
- Nested checklist entries remain acceptance details inside this issue.
- Closing a source-complete task does not promote the parent track's evidence level.
- Reopening or closing is synchronised only from the canonical Conductor checklist.
- Higher-evidence, downstream, human and registry gates require their own receipts.
