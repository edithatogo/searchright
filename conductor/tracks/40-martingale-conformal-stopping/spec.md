# 40: Anytime-valid martingale stopping and conformal risk control

## Objective

Upgrade active-learning screening prioritization (`crates/searchright-ranking` and `crates/searchright-bench`) with anytime-valid sequential hypothesis testing (hypergeometric betting martingales / e-values) and conformal risk control so reviewers receive a mathematically rigorous, finite-sample upper bound on missed relevant studies ($P(\text{Recall} < \tau) \le \alpha$) that remains valid under continuous sequential peeking without leaking unscreened holdout labels.

## Scope

- Pluggable active-learning ranking worker interface with strict separation between observed training labels and sealed holdout pools
- Anytime-valid hypergeometric betting martingale and e-value wealth tracker for sequential without-replacement screening
- Conformal risk-controlling threshold calibrator bounding false-negative screening error rates at user-specified significance levels
- Tamper-evident stopping certificate recording martingale wealth trajectory, remaining pool size, target recall and significance level
- Sealed benchmark evaluation harness over SYNERGY and CLEF TAR datasets measuring workload reduction (WSS) and empirical stopping coverage

## Requirements owned

`SR-096`

## Acceptance contract

- All source deliverables exist, are contract-linked and pass the named network-free checks.
- Higher evidence is promoted only by current reproducible receipts at the claimed level.
- Remote, downstream, human and publication work remains approval-gated and reversible.
- Safety, privacy, migration, support and public-claim boundaries are reviewed.

## Granular Agent Execution Playbook

Qualify the sampling design and theorem before implementing sequential stopping or conformal calibration. Reuse the existing ranking, empirical calibration and sealed-benchmark paths. The SR-096 finite-sample outcome remains required; an unqualified method must return no stopping recommendation, not a certificate claiming that outcome.

### Task 1: Define Stopping Certificate & Martingale Contracts (`crates/searchright-contracts`)

1. **Target Files**:
   - `crates/searchright-contracts/src/screening.rs`
   - `crates/searchright-contracts/src/lib.rs`
2. **Data Structures to Add**:
   - `StoppingConfig`:
     - `target_recall: f64` (e.g. `0.95`, must satisfy $0.5 \le \tau < 1.0$)
     - `alpha: f64` (significance level, e.g. `0.05`, must satisfy $0.0001 \le \alpha \le 0.25$)
     - `min_screened_records: usize`
   - `MartingaleStep`:
     - `step_index: usize`
     - `record_id: String`
     - `is_relevant: bool`
     - `screened_relevant_so_far: usize`
     - `remaining_unscreened: usize`
     - `hypothesized_missed_rel: usize`
     - `bet_fraction_lambda: f64`
     - `e_value_wealth: f64`
     - `anytime_p_value: f64`
   - `StoppingCertificate`:
     - `certificate_version: String` (`"org.searchright.martingale-stop.v1"`)
     - `config: StoppingConfig`
     - `total_candidates: usize`
     - `screened_count: usize`
     - `observed_relevant_count: usize`
     - `max_plausible_unseen_relevant: usize`
     - `current_e_value_wealth: f64`
     - `anytime_p_value: f64`
     - `can_stop_safely: bool`
     - `trajectory_sha256: String`
   - Bind the certificate to the population, adjudicated-label trajectory, method/version, sampling design and model/policy revisions through the existing evidence metadata. A count and list of observed labels alone do not establish a sampling design.
   - Validate finite numeric values and expose why a bound is unavailable or the target is unmet. In either case `can_stop_safely` must be `false`; a certificate never grants final screening authority.
3. **Verification Command**:
   - `cargo test --locked -p searchright-contracts`

### Task 2: Implement Hypergeometric Betting Martingale Engine (`crates/searchright-ranking`)

1. **Target Files**:
   - `crates/searchright-ranking/src/lib.rs`; extract a `martingale.rs` module only when the implementation warrants it.
2. **Method and Sampling Qualification**:
   - Select a published finite-population confidence sequence or e-process and record its theorem, fixed null parameter, observed history, permitted betting choices and numerical conditions in this track's existing plan/evidence. The hypergeometric construction in Waudby-Smith and Ramdas (2020), Sections 1.1 and 2.2, assumes a fixed population observed in uniformly random order without replacement.
   - Active-learning rank order does not establish that random sampling assumption. A random audit sample from a frozen remaining pool is a candidate design requiring the corresponding review-protocol decision; another adaptive design needs its own applicable theorem. Unsupported selection must yield no stopping recommendation.
   - Derive a simultaneous upper bound on total or remaining relevant records under the selected theorem, then the corresponding recall lower bound. Do not multiply betting factors for a moving, data-dependent null about remaining relevance as though they test one fixed null.
   - Establish the conditional supermartingale/e-process property under that design. Positive wealth or simulated coverage alone is insufficient; clipping, floating-point approximations and adaptive bets must preserve the theorem's conditions.
   - For a fixed test, a running-minimum anytime p-value cannot increase after a late positive label, even if current wealth falls. Preserve its history. A changed population, model/policy, sampling design or restart requires explicit requalification and any required error allocation; it must not silently reset accumulated evidence or significance.
   - Set `can_stop_safely` only when the current qualified recall lower bound meets `target_recall` and the minimum screened count is met. An unavailable bound or unmet target remains no-stop; define exhausted-pool and zero-relevant cases explicitly.
3. **Implementation Boundary**:
   - `evaluate_martingale_trajectory` must receive or resolve verified sampling context in addition to candidate counts, observations and configuration. A caller-supplied `random_sample = true` flag cannot establish qualification.
   - Reuse existing trajectory and evidence bindings. Document the selected method in the existing track records; do not add a parallel evidence subsystem.
4. **Tests to Add**:
   - Enumerate small finite populations and permitted random orders to check false stopping over the whole trajectory, including zero/all-relevant populations and valid no-stop outcomes; compare known answers to the selected theorem.
   - Reject duplicate observations, nonfinite values, changed population bindings and unqualified ranking-selected sequences.
   - Test that a late relevant observation may reduce current wealth without erasing a fixed test's running-minimum history. A zero-yield tail alone must not force stopping.
   - Evaluate larger populations with reported simulation uncertainty and the specified sampling protocol. Simulation complements the method argument; a fixed `alpha + 0.02` tolerance does not prove anytime validity.
5. **Verification Command**:
   - `cargo test --locked -p searchright-ranking`

### Task 3: Implement Conformal Risk-Controlling Threshold Calibrator (`crates/searchright-ranking`)

1. **Target Files**:
   - `crates/searchright-ranking/src/lib.rs`; reuse its empirical calibration path and add a `conformal.rs` module only for a qualified method.
2. **Method and Calibration Qualification**:
   - Define the calibration unit, bounded loss, threshold direction, exchangeability/sampling assumptions and frozen model before selecting a theorem. Adaptive fitting or threshold reuse needs explicit support from that theorem.
   - Distinguish expected false-negative loss from the SR-096 probability-of-recall-failure target. The basic guarantee in Angelopoulos et al. (2024), Theorem 1, controls expected bounded monotone loss under exchangeability; it does not by itself establish this track's requested $P(\text{Recall} < \tau) \le \alpha$. Supply the applicable high-probability argument or retain no-stop status for that claim.
   - Conditioning on positive calibration labels and adding one to the numerator is not a general conformal certificate. Derive any such correction for the declared unit, sampling scheme and target before implementation.
   - `calibrate_conformal_threshold` must resolve that qualified context. Return an explicit unavailable/no-stop outcome for insufficient positive evidence, unsupported sampling or distribution shift, or an unattainable target. Any screen-all fallback must be justified by the defined loss and review protocol.
3. **Tests to Add**:
   - Check published/derived known answers, empty and zero-positive calibration sets, ties, invalid scores and unattainable targets.
   - Reject incompatible model/calibration revisions and holdout leakage; evaluate the stated guarantee and no-stop behavior on sealed cases, keeping empirical calibration separate from a proven bound.
4. **Verification Command**:
   - `cargo test --locked -p searchright-ranking`

### Task 4: Wire Stopping Certificates into Sealed Benchmark Evaluator (`crates/searchright-bench`)

1. **Target Files**:
   - `crates/searchright-bench/src/lib.rs`
2. **Behavior to Implement**:
   - Ensure the ranking simulator never passes unscreened holdout labels into the ranker or martingale evaluator (`assert_no_holdout_leakage`).
   - Compute `realised_recall_at_stop` and `workload_saved_at_martingale_stop` alongside oracle WSS@95. Report no-stop frequency, empirical coverage and its uncertainty with the sampling/method/model identities; oracle labels remain evaluator-only inputs.
3. **Verification Command**:
   - `cargo test --locked -p searchright-bench`

### Method qualification references

- Waudby-Smith and Ramdas (2020), [Confidence sequences for sampling without replacement](https://proceedings.neurips.cc/paper/2020/file/e96c7de8f6390b1e6c71556e4e0a4959-Paper.pdf), Sections 1.1 and 2.2: observation model and finite-population hypergeometric construction.
- Angelopoulos et al. (2024), [Conformal Risk Control](https://proceedings.iclr.cc/paper_files/paper/2024/file/f3549ef9b5ff520a7e41ff3cc306ab2b-Paper-Conference.pdf), Theorem 1: assumptions and expected-loss guarantee to distinguish from the required recall-failure probability.

## Out of scope

Claims or capabilities owned by later evidence gates remain explicit blockers rather than inferred completion.
