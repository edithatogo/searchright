# Track 41.5 Qualification: Salsa and DVC vs. Pure-Rust `IncrementalReviewDag` Baseline

**Status:** Source-implemented qualification (`RetainBaseline` for the Rust
living-review runtime; `AdoptOptionalExternalOrchestrator` for `dvc` strictly
outside Rust crates). `Cargo.lock` and all `Cargo.toml` manifests remain
frozen under `cargo-vet` governance (`SR-20261226-232`). Hosted exact-head CI
and large-scale real-world living-review corpus benchmarks remain open. No
wall-clock latency or peak RSS figures are fabricated or extrapolated in this
document.

## Decision Summary

- **Rust Incremental Runtime (`salsa`):** `LivingRuntimeDecision::RetainBaseline`
  — retain the self-contained pure-Rust
  [`IncrementalReviewDag`](../../crates/searchright-living/src/dag.rs) in
  `searchright-living` rather than adding `salsa` to `Cargo.toml` /
  `Cargo.lock`.
- **External File-Stage Orchestration (`dvc`):**
  `LivingRuntimeDecision::AdoptOptionalExternalOrchestrator` — allow `dvc`
  strictly as an optional, out-of-process file-stage orchestrator (for example,
  reproducible external corpus-export pipelines), never as a Rust crate
  dependency and never as an authority over live bibliographic acquisition.

## Baseline Architecture (`searchright-living`)

The baseline implementation in
[`crates/searchright-living/src/dag.rs`](../../crates/searchright-living/src/dag.rs)
(~1,035 lines including unit tests) evaluates demand-driven living-review
projections over immutable [`ReviewRevision`](../../crates/searchright-contracts/src/incremental.rs)
and [`ReviewDemand`](../../crates/searchright-contracts/src/incremental.rs)
contracts with:

- **Transactional copy-on-write evaluation:** `IncrementalReviewDag::evaluate`
  clones the local DAG state into a candidate and commits `*self = candidate`
  only after full input validation, deduplication partition checks, and
  projection construction succeed.
- **Canonical SHA-256 content-addressed memoization:** Every `DagNodeKey`
  records sorted `input_dependencies`, `output_sha256`,
  `last_verified_revision`, and `last_changed_revision`. Object keys and
  unordered input collections are canonicalized before hashing.
- **Provenance vs. semantic separation:** `record_content_fingerprint` excludes
  only `source_receipt_id`, enabling `DedupCluster` nodes to emit unchanged
  content digests on receipt-only refreshes while `ReviewDagSnapshot::provenance_sha256`
  and `dirty_input_keys` still record the full provenance change.
- **Explicit work accounting:** `IncrementalUpdateReceipt` separates
  `reused_clean_nodes`, `recomputed_nodes`, `recomputed_unchanged_nodes`,
  `early_cutoff_nodes`, `full_dedup_pass`, and `dedup_pair_comparisons`.
- **Human authority preservation:** `RecordedCriterionDecision` binds human
  votes to exact `criterion_sha256` and `cluster_content_sha256` digests,
  replaying votes through fresh `ScreeningBoard` instances without amending
  protocols, suppressing conflicts, or deleting duplicate candidates.

## Deterministic Baseline Workload Table (`qualification.rs`)

[`measure_living_baseline`](../../crates/searchright-living/src/qualification.rs)
executes four sequential transitions on `IncrementalReviewDag::new(DedupConfig::default(), policy)`
(4 initial synthetic records `r1`–`r4`, 2 `TitleAbstract` criteria `C1`–`C2`,
2 study groups `study-A` and `study-B`, full study + `screening_counts` demand)
and compares every snapshot and `state_root_sha256` against a fresh cold
`IncrementalReviewDag`. Exact deterministic memo counts are computed and
asserted live by
[`crates/searchright-living/tests/qualification_baseline.rs`](../../crates/searchright-living/tests/qualification_baseline.rs):

| Workload ID | Transition | `reused_clean_nodes` | `recomputed_nodes` | `recomputed_unchanged_nodes` | `early_cutoff_nodes` | `full_dedup_pass` | `matches_cold_replay` | Recording Target |
| --- | --- | ---: | ---: | ---: | ---: | :---: | :---: | --- |
| `initial_baseline_wave` | Cold evaluation of 4 synthetic records, 2 criteria, initial human votes | `0` | `18` | `0` | `0` | `true` | `true` | Recorded live by `qualification_baseline` |
| `provenance_receipt_refresh` | Update only `source_receipt_id` on `r2` | `17` | `1` | `1` | `5` | `false` | `true` | Recorded live by `qualification_baseline` |
| `single_criterion_amendment` | Bump `eligibility.version` (`v1` -> `v2`) and amend `C2.rule` | `9` | `9` | `0` | `0` | `false` | `true` | Recorded live by `qualification_baseline` |
| `localized_record_addition` | Append 1 new record (`r5`) to `observations` | `17` | `5` | `0` | `0` | `true` | `true` | Recorded live by `qualification_baseline` |

> **Honest Batch-Deduplication Note:** On `localized_record_addition`, the
> screening and study DAG reuses `17` clean nodes (`DedupCluster`s for `r1`–`r4`,
> their `ScreeningCell` and `RecordDecision` nodes, and both `StudyGroup`
> frontiers), recomputing only `5` nodes (`DedupCluster("record:r5")`, its two
> `ScreeningCell`s, `RecordDecision("record:r5")`, and `PrismaCounter`). However,
> `full_dedup_pass` is honestly `true` because `IncrementalReviewDag` currently
> invokes the batch `Deduplicator::cluster` pass whenever `content_hashes`
> across `observations` changes.
>
> **Measurement Boundary:** No wall-clock latency or peak RSS numbers are
> reported or extrapolated here; `IncrementalUpdateReceipt` counts track
> deterministic DAG node evaluations and deduplication passes only.

## Qualification Matrices (`salsa` and `dvc`)

| Criterion | Baseline (`IncrementalReviewDag`) | `salsa` (`RetainBaseline`) | `dvc` (`AdoptOptionalExternalOrchestrator`) |
| --- | --- | --- | --- |
| **Incremental Value** | Demand-driven memos, early cutoff on receipt refreshes (`5` cutoff nodes, `0` dedup comparisons), selective criterion invalidation (`9` clean nodes reused), exact receipts, and cold-replay parity. | Does not eliminate the batch `Deduplicator` pass on changed corpora without domain-specific incremental blocking; adds query-database machinery around already-implemented ~1k LOC logic. | Useful strictly out-of-process for optional external file-stage pipelines (such as reproducible offline corpus exports) without modifying Rust libraries or CLI workflows. |
| **Maintenance & `cargo-vet` (`SR-20261226-232`)** | Zero new crates; `Cargo.lock` and all `Cargo.toml` manifests remain frozen under `SR-20261226-232` (232 temporary risk-acceptance tuples). | Introduces proc-macro crates (`salsa-macros`), `dashmap`/slab concurrency primitives, and rapid upstream API/GC revision churn outside the frozen `cargo-vet` baseline. | Never enters `Cargo.toml` or `Cargo.lock`; zero impact on Rust `cargo-vet` or `cargo-deny` surface. |
| **MSRV (`1.97.1` / `1.88`) & `#![forbid(unsafe_code)]`** | Compiles under workspace MSRV `1.97.1` (`edition = "2024"`) and preserves `#![forbid(unsafe_code)]` with neutral contracts pinned at `1.88`. | Internal concurrent storage and proc-macro expansion rely on `unsafe` synchronization and raise MSRV/audit complexity at the `searchright-living` boundary. | External Python/CLI tool; zero impact on Rust MSRV (`1.97.1` / `1.88`) or `#![forbid(unsafe_code)]`. |
| **Rollback Plan** | Current canonical baseline. | No rollback needed (`salsa` is not added). Any future spike behind a workspace feature would delete only the adapter while retaining `IncrementalReviewDag` and contracts. | Remove optional external `dvc.yaml` / `.dvc` metadata files and invoke `searchright` CLI / `cargo test --locked -p searchright-living` directly. |

## Non-Cache-Inference Boundary

- **Fresh live source observations are never inferred from cache.** Neither
  `IncrementalReviewDag` memo entries nor optional external DVC stage artifacts
  may substitute for live bibliographic provider queries, signed source
  receipts, or human screening and adjudication decisions.
- Cached projections only recompute or cut off deterministic derived views over
  explicitly supplied, immutable `ReviewRevision` snapshots.
- `LivingScreeningCounts` remains a partial candidate projection, not a
  completed `PrismaFlow`.

## Quantitative Revisit Triggers

Reopen this qualification decision only if at least one of the following
measurable conditions is observed:

1. **Corpus Scale / Memory SLO Breach:** Production living-review corpora exceed
   `50,000` retained observations or `1,000` concurrent screening clusters and
   incremental deduplication blocking plus `IncrementalReviewDag` transactional
   cloning breaches measured interactive latency or peak RSS SLOs.
2. **Localized Update Recomputation Overhead:** Real multi-wave living-review
   workloads exhibit `> 35%` derived-node recomputation across localized
   single-record or single-criterion transitions even after incremental
   deduplication blocking.
3. **Qualified Rust Candidate Availability:** A pure-Rust incremental query
   engine (or future `salsa` release) passes `cargo-vet` `safe-to-deploy`
   audit, preserves `#![forbid(unsafe_code)]` at the `searchright-living`
   boundary, compiles cleanly at workspace MSRV `1.97.1`, and preserves
   deterministic `IncrementalUpdateReceipt` cutoff accounting and atomic
   rollback.
4. **Mandatory Cross-Team Pipeline Governance:** External corpus-pipeline
   governance requires mandatory file-stage orchestration beyond optional local
   `dvc` stages without weakening the rule that fresh live source observations
   are never inferred from cache.
