<!-- searchright-issue-key: track-40-phase-3-task-06 -->
# Track 40 / Phase 3 / Task 06

Parent phase key: `track-40-phase-3`
Conductor plan: `conductor/tracks/40-martingale-conformal-stopping/plan.md`
Canonical task state: **open evidence or implementation task**.

## Canonical task

- [ ] **40.6 — Negative round-trip tests across consumers and immutable revision-bound return events**
  - Prerequisite: 40.3–40.5; no canonical overwrite or silent loss.
  - Acceptance command: `./scripts/verify.sh`.
  - Verification: pending exact-head acceptance and any applicable live, consumer or external evidence.
  - Preserve tested input/output revisions, outcomes and blockers; source presence does not establish live or external evidence.

## Completion and evidence contract

- This issue mirrors one top-level checklist item in the Conductor plan.
- Nested checklist entries remain acceptance details inside this issue.
- Closing a source-complete task does not promote the parent track's evidence level.
- Reopening or closing is synchronised only from the canonical Conductor checklist.
- Higher-evidence, downstream, human and registry gates require their own receipts.
