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

## Granular Agent Execution Playbook

Follow these step-by-step instructions to implement the three-role adversarial deliberation protocol in `crates/searchright-contracts`, `crates/searchright-screening`, and `crates/searchright-agent`.

### Task 1: Define Adversarial Deliberation Transcript Contracts (`crates/searchright-contracts`)

1. **Target Files**:
   - `crates/searchright-contracts/src/screening.rs`
   - `crates/searchright-contracts/src/lib.rs`
2. **Data Structures to Add**:
   - `DeliberationRole`:
     - Enum variants: `Advocate`, `Skeptic`, `CalibratedArbiter`
   - `CriterionArgument`:
     - `criterion_id: String`
     - `role: DeliberationRole`
     - `proposed_status: String` (`"met"`, `"unmet"`, `"unclear"`)
     - `confidence_bps: u16` (`0..=10000`)
     - `verbatim_evidence_quote: String`
     - `byte_range_in_record: (usize, usize)`
     - `rationale: String`
   - `ArbiterDisposition`:
     - Enum variants:
       - `RecommendInclude { confidence_bps: u16 }`
       - `EscalateToHumanConflict { divergence_bps: u16, contested_criteria: Vec<String> }`
       - `CandidateExcludeRequiresHumanConfirmation { confidence_bps: u16, disqualifying_criteria: Vec<String> }`
   - `DeliberationTranscript`:
     - `transcript_id: String`
     - `record_id: String`
     - `record_text_sha256: String`
     - `policy_version: String`
     - `advocate_arguments: Vec<CriterionArgument>`
     - `skeptic_arguments: Vec<CriterionArgument>`
     - `epistemic_divergence_bps: u16`
     - `arbiter_disposition: ArbiterDisposition`
     - `counts_as_human_consensus: bool` (MUST always be `false`; validated fail-closed)
3. **Verification Command**:
   - `cargo test --locked -p searchright-contracts`

### Task 2: Implement Verbatim Span Guard & Epistemic Divergence Calculator (`crates/searchright-screening`)

1. **Target Files**:
   - `crates/searchright-screening/src/deliberation.rs` (new module, exported in `crates/searchright-screening/src/lib.rs`)
2. **Algorithms to Implement**:
   - **Verbatim Quote Guard**:
     - `pub fn validate_role_arguments(record_text: &str, expected_role: DeliberationRole, args: &[CriterionArgument]) -> Result<(), ScreeningError>`:
       - Reject if `args.is_empty()`.
       - Resolve the expected criteria from the bound policy and require exactly one argument per expected criterion for each role. Reject missing, duplicate or unknown criteria and invalid statuses; extend the interface to carry this policy context.
       - For each `CriterionArgument`:
         - Assert `arg.role == expected_role`.
         - Assert `arg.confidence_bps <= 10000`.
         - Check `arg.byte_range_in_record.0 < arg.byte_range_in_record.1 && arg.byte_range_in_record.1 <= record_text.len()`.
         - Assert `&record_text.as_bytes()[arg.byte_range_in_record.0..arg.byte_range_in_record.1] == arg.verbatim_evidence_quote.as_bytes()`. (Prevents hallucinated quotes from either Advocate or Skeptic).
   - **Epistemic Divergence Formula**:
     - `pub fn compute_epistemic_divergence_bps(advocate: &[CriterionArgument], skeptic: &[CriterionArgument]) -> (u16, Vec<String>)`:
       - Match arguments by `criterion_id`.
       - For each criterion $c$, map `(status, confidence_bps)` to a signed inclusion belief $b \in [-10000, +10000]$:
         - `"met"` $\rightarrow +\text{confidence\_bps}$
         - `"unmet"` $\rightarrow -\text{confidence\_bps}$
         - `"unclear"` $\rightarrow 0$
       - Criterion divergence is $d_c = \frac{|b_{\text{adv}, c} - b_{\text{skep}, c}|}{2} \in [0, 10000]$.
       - If $d_c \ge 3000$ or either role reports `"unclear"`, add `criterion_id` to `contested_criteria`.
       - Return `(max_c d_c, contested_criteria)`.
       - This formula is a deterministic disagreement score, not entropy or a calibrated error probability. The scope's entropy and calibration outcomes remain open until a defined method and evaluation establish them.
   - **Calibrated Arbiter Decision Rule**:
     - `pub fn adjudicate_deliberation(record_id: &str, record_text: &str, policy_version: &str, advocate: Vec<CriterionArgument>, skeptic: Vec<CriterionArgument>, max_exclude_divergence_bps: u16, min_exclude_confidence_bps: u16) -> Result<DeliberationTranscript, ScreeningError>`:
       - Validate both `advocate` and `skeptic` arguments against the same versioned `record_text` and complete eligibility policy.
       - Compute `(divergence_bps, contested_criteria)`.
       - Route unqualified or below-policy confidence to human adjudication. A numeric confidence threshold alone does not establish calibration.
       - If `!contested_criteria.is_empty()` or `divergence_bps > max_exclude_divergence_bps`, emit `ArbiterDisposition::EscalateToHumanConflict`.
       - Else if any criterion is agreed `"unmet"` by both roles with confidence $\ge \text{min\_exclude\_confidence\_bps}$, emit `ArbiterDisposition::CandidateExcludeRequiresHumanConfirmation` (never a final autonomous exclusion).
       - Else emit `ArbiterDisposition::RecommendInclude`.
3. **Unit Tests to Add**:
   - **Hallucinated Span Rejection Test**: Pass a Skeptic argument whose `verbatim_evidence_quote` does not match `record_text` at `byte_range_in_record`; assert `Err(ScreeningError::InvalidEvidenceSpan)`.
   - **Divergence Escalation Test**: Advocate claims `"met"` (9000 bps) on Population criterion while Skeptic claims `"unmet"` (8500 bps); assert `divergence_bps == 8750` and `ArbiterDisposition::EscalateToHumanConflict`.
   - **Non-Autonomous Exclusion Guard Test**: Even when both Advocate and Skeptic agree `"unmet"` at 9900 bps, assert disposition is `CandidateExcludeRequiresHumanConfirmation` and `counts_as_human_consensus == false`.
4. **Verification Command**:
   - `cargo test --locked -p searchright-screening`

### Task 3: Integrate Deliberation Workflow into Agent Runtime (`crates/searchright-agent`)

1. **Target Files**:
   - `crates/searchright-agent/src/lib.rs`
2. **Behavior to Implement**:
   - Construct Advocate and Skeptic inputs separately from an explicit allowlist: the same versioned source record and eligibility policy, plus each role's own instructions. Reuse verified artifact reads, bounded handoffs and explicit role transitions in the existing agent runtime.
   - Exclude peer output, rationale and transcripts from each first-pass prompt, conversation history, shared memory and tool context until both first passes finish. Only the Arbiter receives both validated arguments. Enforce this at the actual invocation boundary.
   - Retain prompt/artifact hashes for reproducibility. Do not use a hash-only `ensure_adversarial_isolation` check: equality or inequality of hashes cannot determine whether one prompt contains another role's output.
   - Reuse existing `ApprovalAuthority` and screening confirmation checks. Reject conversion to a final `ScreeningDecision::Excluded` without the required verified human confirmation; role labels, confidence scores or agent-produced signatures cannot grant that authority.
   - Separate prompts or model calls do not establish independent human review. Keep `counts_as_human_consensus == false`; calibrated-arbiter and divergence outcomes still require their specified evaluation.
3. **Tests to Add**:
   - Capture the inputs passed to each actual role invocation. Changing Advocate output must not change Skeptic's first-pass input, and vice versa, including reversed execution order.
   - Reject prohibited peer artifacts and stale/unverified record or policy bindings; ensure the Arbiter receives both validated outputs only after first-pass completion.
   - Test missing criteria and low confidence route to a human and machine agreement cannot bypass existing final-exclusion confirmation.
4. **Verification Command**:
   - `cargo test --locked -p searchright-agent -p searchright-screening`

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
