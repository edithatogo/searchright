# 43: Search strategy auditing and SEARCH-REPLAY evaluation

## Objective

Searchright owns systematic search and provenance-rich CSL-JSON corpus. Sourceright reconciles references; CiteWeft extracts; ASReview screens; pybibx/bibliometrix/VOSviewer/tobac/voiage analyse.

- Evidence-location-aware PRESS/PRISMA-S strategy audit
- Literal and plausible query reconstruction scenarios with frozen assumptions
- Record-set differences, known-study retention and interpretation uncertainty envelopes
- Optional agent audits with deterministic verification and human amendments
- SEARCH-REPLAY pilot/confirmation protocol, research datasets and publication contracts

## Scope

- **43.1** Evidence-location-aware PRESS/PRISMA-S strategy audit
- **43.2** Literal and plausible query reconstruction scenarios with frozen assumptions
- **43.3** Record-set differences, known-study retention and interpretation uncertainty envelopes
- **43.4** Optional agent audits with deterministic verification and human amendments
- **43.5** SEARCH-REPLAY pilot/confirmation protocol, research datasets and publication contracts

## Requirements owned

`SR-099`

## Acceptance contract

- All source deliverables exist, are contract-linked and pass the named network-free checks.
- Higher evidence is promoted only by current reproducible receipts at the claimed level.
- Remote, downstream, human and publication work remains approval-gated and reversible.
- Safety, privacy, migration, support and public-claim boundaries are reviewed.

## Scope Reconciliation

The historical directory name (`43-adversarial-multi-agent-deliberation`) and earlier multi-agent screening-deliberation playbook (former Tasks 1–3 targeting `crates/searchright-contracts`, `crates/searchright-screening`, and `crates/searchright-agent`) were superseded by `conductor/refinements/38-44-search-scope-20261110.json`. Track 43 covers **Search strategy auditing and SEARCH-REPLAY evaluation** (`43.1`–`43.5`):

- **43.1–43.3 (`crates/searchright-validation`)**: evidence-location-aware PRESS/PRISMA-S strategy audits, literal and plausible query reconstructions with frozen assumptions, and record-set differences, known-study retention, and interpretation uncertainty envelopes.
- **43.4 (`crates/searchright-agent`)**: optional agent strategy audits with deterministic verification and human-only amendments.
- **43.5 (`crates/searchright-validation`, `docs/research/programme.md`, `research/`, `scripts/check_research_links.py`)**: `SEARCH-REPLAY` (R7) pilot/confirmation protocol, stratified sampling-frame, research dataset, and publication contract checks.

Screening arbitration in `crates/searchright-screening` and simulated independent human reviewers remain explicitly out of scope.

## Out of scope

Claims or capabilities owned by later evidence gates remain explicit blockers rather than inferred completion.
## Implementation ownership

- `crates/searchright-validation/src/lib.rs`
- `crates/searchright-agent/src/lib.rs`
- `docs/research/programme.md`

## Acceptance and exclusions

No new multi-agent screening arbitration or simulated independent human reviewers.

Source-level planning is not compiler, authorised live, real-consumer or independent methodological evidence. Screening/stopping, extraction/entailment and VOI remain with their downstream owners; track closure requires verified acceptance.

### 43.1: Evidence-location-aware PRESS/PRISMA-S strategy audit

**Prerequisites:** Existing standards; distinguish missing, ambiguous, contradictory, inaccessible.

**Acceptance command:** `cargo test --locked -p searchright-validation`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 43.2: Literal and plausible query reconstruction scenarios with frozen assumptions

**Prerequisites:** 43.1; negative tests for auto-repair.

**Acceptance command:** `cargo test --locked -p searchright-validation`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 43.3: Record-set differences, known-study retention and interpretation uncertainty envelopes

**Prerequisites:** 43.2/38.6; index drift separate and no false confidence intervals.

**Acceptance command:** `cargo test --locked -p searchright-validation`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 43.4: Optional agent audits with deterministic verification and human amendments

**Prerequisites:** 43.1–3; prompt injection and false expert-independence tests.

**Acceptance command:** `cargo test --locked -p searchright-agent`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 43.5: SEARCH-REPLAY pilot/confirmation protocol, research datasets and publication contracts

**Prerequisites:** 43.3–4; independently reviewable design and rights gates.

**Acceptance command:** `./scripts/verify.sh`.

**Verification:** Pending exact-head acceptance and applicable external evidence.


Follow `conductor/refinements/38-44-search-scope-20261110.json` for task identity and sequence. Do not advertise an untested source or research result.
