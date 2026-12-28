//! Track 39.4 baseline BDD measurement and external solver reuse evaluation.
//!
//! Validates caller-supplied workload measurements (`variables`, `input_nodes`,
//! `bdd_nodes`, `work_units`) and fail-closed budget outcomes alongside a
//! multi-criterion evaluation of external `OxiDD` and SMT/SAT solver reuse.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

const REPORT_CLAIM_BOUNDARY: &str = "Track 39.4 bounded declared-model measurement and solver-reuse evaluation only; does not establish live provider retrieval equivalence, real-world recall safety, or waive expert PRESS review.";

/// Adoption decision for an external BDD or SMT solver candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdoptionDecision {
    /// Retain the existing bounded pure-Rust ROBDD baseline in `evidence-search-core`.
    RetainBaseline,
    /// Defer adoption pending concrete workload evidence exceeding baseline bounds.
    DeferPendingWorkload,
}

/// Deterministic resource and classification measurement for one query workload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkloadMeasurement {
    /// Stable identifier for the benchmark query-family workload.
    pub workload_id: String,
    /// Number of distinct primitive membership or proximity predicates.
    pub variables: usize,
    /// Total visited expression nodes across source and target ASTs.
    pub input_nodes: usize,
    /// Allocated ROBDD nodes including terminals when completed within budget.
    pub bdd_nodes: usize,
    /// Charged traversal, BDD, digest, and witness work units.
    pub work_units: usize,
    /// Canonical classification tag (`equivalent`, `broadened_superset`, `unknown:budget_exceeded`, etc.).
    pub classification_tag: String,
    /// Whether the analysis completed inside the configured `QueryEquivalenceBudget`.
    pub within_budget: bool,
}

/// Structured multi-criterion evaluation of an external solver reuse candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SolverReuseEvaluation {
    /// Candidate solver or library name (e.g. `oxidd` or `smt_z3_or_sat`).
    pub candidate: String,
    /// Resulting adoption recommendation for the candidate.
    pub decision: AdoptionDecision,
    /// Memory footprint, allocation model, and bounded-arena assessment.
    pub memory_assessment: String,
    /// Supply-chain security and `cargo-vet` audit posture assessment.
    pub security_and_vet_assessment: String,
    /// Minimum Supported Rust Version compatibility assessment (`1.88` neutral / `1.97.1` workspace).
    pub msrv_assessment: String,
    /// Licensing compatibility assessment against `MIT OR Apache-2.0`.
    pub licence_assessment: String,
    /// Upstream maintenance, FFI/build complexity, and dependency-surface assessment.
    pub maintenance_assessment: String,
    /// Semantic parity, deterministic witness, `blake3` root hashing, and fail-closed budget parity.
    pub parity_assessment: String,
}

/// Complete Track 39.4 baseline measurement and solver-reuse evaluation report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EngineMeasurementReport {
    /// Overall architectural decision across evaluated solver candidates.
    pub decision: AdoptionDecision,
    /// Measurements collected across the evaluated query-family workloads.
    pub workloads: Vec<WorkloadMeasurement>,
    /// Multi-criterion evaluations for external solver candidates (`oxidd`, `smt_z3_or_sat`).
    pub evaluations: Vec<SolverReuseEvaluation>,
    /// Concrete quantitative triggers that would reopen the adoption decision.
    pub revisit_triggers: Vec<String>,
    /// Explicit claim boundary separating model measurements from live provider equivalence.
    pub claim_boundary: String,
}

/// Validate externally collected ROBDD query-equivalence workload measurements
/// and attach the Track 39.4 `OxiDD`/SMT solver-reuse evaluation.
pub fn evaluate_bdd_engine_measurements(
    workloads: Vec<WorkloadMeasurement>,
) -> Result<EngineMeasurementReport, ValidationError> {
    if workloads.is_empty() {
        return Err(ValidationError::Invariant(
            "engine measurement workloads must not be empty".to_owned(),
        ));
    }

    let mut seen_ids = BTreeSet::new();
    for workload in &workloads {
        if workload.workload_id.trim().is_empty() {
            return Err(ValidationError::Invariant(
                "engine measurement workload_id must not be blank".to_owned(),
            ));
        }
        if !seen_ids.insert(workload.workload_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "duplicate engine measurement workload_id `{}`",
                workload.workload_id
            )));
        }
        if workload.within_budget {
            if workload.bdd_nodes < 2 || workload.work_units == 0 {
                return Err(ValidationError::Invariant(format!(
                    "in-budget workload `{}` must record bdd_nodes >= 2 and work_units > 0",
                    workload.workload_id
                )));
            }
        } else if workload.classification_tag.trim().is_empty() {
            return Err(ValidationError::Invariant(format!(
                "out-of-budget workload `{}` must record a non-blank classification_tag",
                workload.workload_id
            )));
        }
    }

    Ok(EngineMeasurementReport {
        decision: AdoptionDecision::RetainBaseline,
        workloads,
        evaluations: solver_evaluations(),
        revisit_triggers: revisit_triggers(),
        claim_boundary: REPORT_CLAIM_BOUNDARY.to_owned(),
    })
}

fn solver_evaluations() -> Vec<SolverReuseEvaluation> {
    vec![
        SolverReuseEvaluation {
            candidate: "oxidd".to_owned(),
            decision: AdoptionDecision::RetainBaseline,
            memory_assessment: "The existing `BddArena` caps allocated nodes at `budget.max_bdd_nodes` (default 8192, hard ceiling 32768) in a single `Vec<Node>` with `BTreeMap` unique/apply caches and explicit `work_units` metering (default 250000, hard ceiling 1000000). `OxiDD`'s concurrent manager, lock-free hash tables, and worker pools target decision diagrams exceeding 10^5-10^6 nodes, introducing manager-allocation overhead without benefit inside the 4-64 variable regime."
                .to_owned(),
            security_and_vet_assessment: "The workspace enforces `cargo-vet` (`safe-to-deploy` for runtime dependencies) with 232 temporary risk-acceptance tuples expiring 2026-12-31 (`SR-20261226-232`) and `#![forbid(unsafe_code)]` across workspace crates. Adding `oxidd` expands the unreviewed `cargo-vet` dependency surface and introduces unsafe concurrent memory internals, whereas `evidence-search-core::bdd` is zero-dependency pure Rust under `#![forbid(unsafe_code)]`."
                .to_owned(),
            msrv_assessment: "Neutral crates (`evidence-search-contracts`, `evidence-search-core`) pin `rust-version = \"1.88\"` while workspace crates target `1.97.1`. Adopting `oxidd` and its transitive dependency graph risks breaking the `1.88` neutral-layer MSRV floor required for downstream Sourceright integration."
                .to_owned(),
            licence_assessment: "Workspace crates are dual-licensed `MIT OR Apache-2.0`. While `oxidd` core carries `MIT OR Apache-2.0`, pulling in its transitive tree and optional foreign-language/FFI crates adds `cargo-deny` and third-party notice overhead avoided by retaining the self-contained baseline."
                .to_owned(),
            maintenance_assessment: "`evidence-search-core::bdd` is ~300 lines of self-contained pure Rust with zero external dependency churn. Adopting a `0.x` external decision-diagram engine couples release-train `Cargo.lock` stability and API upgrades to upstream breaking changes."
                .to_owned(),
            parity_assessment: "The baseline `BddArena` provides exact false-before-true lexicographic `first_assignment`, domain-separated `blake3:` canonical root hashing independent of arena IDs, and deterministic per-step `WorkBudget` enforcement. `OxiDD` does not natively expose Searchright's `work_units` accounting, `blake3` node hashing, or identical witness tie-breaking without a custom wrapper."
                .to_owned(),
        },
        SolverReuseEvaluation {
            candidate: "smt_z3_or_sat".to_owned(),
            decision: AdoptionDecision::RetainBaseline,
            memory_assessment: "External SMT (`z3`) or CDCL SAT solvers allocate native C++ heap arenas or clause databases outside Rust's `WorkBudget` and `max_bdd_nodes` caps, preventing deterministic cross-platform resource metering under `QueryEquivalenceBudget`."
                .to_owned(),
            security_and_vet_assessment: "`z3` / `z3-sys` relies on C/C++ FFI (`unsafe`), which is incompatible with `#![forbid(unsafe_code)]` in `evidence-search-core` and `searchright-validation` and introduces a large native C++ solver/parser surface outside `cargo-vet`'s Rust audit model. Pure-Rust SAT crates likewise expand the `cargo-vet` `safe-to-deploy` review backlog without solving an unmet need."
                .to_owned(),
            msrv_assessment: "Neutral crates (`evidence-search-contracts`, `evidence-search-core`) pin `rust-version = \"1.88\"` (workspace `1.97.1`). `z3-sys` requires `bindgen`/LLVM/cmake and host C++ toolchains that degrade reproducible pure-Rust builds and conflict with Track 24 WASM/WASI portability goals."
                .to_owned(),
            licence_assessment: "Z3 is MIT-licensed and pure-Rust SAT crates are typically `MIT OR Apache-2.0`, matching workspace licensing, but native C++ static/dynamic linkage complicates binary notice distribution and reproducible builds relative to zero-dependency Rust."
                .to_owned(),
            maintenance_assessment: "C++ FFI solver bindings (`z3-sys`) frequently break across host OS toolchains, CI container updates, and cross-compilation targets, whereas the existing pure-Rust ROBDD module has no `build.rs` or native toolchain requirements."
                .to_owned(),
            parity_assessment: "Track 39.1-39.3 models (`LiteralFieldMembershipV1` and `DeclaredDialectPredicateV1`) reduce finite Boolean queries, declared vocabulary/truncation expansions, and bounded proximity axioms to propositional Boolean logic. An SMT solver adds no semantic capability for these finite theories, does not natively yield canonical structural equivalence digests (`blake3:` root hashes), and cannot enter `evidence-search-core` under `#![forbid(unsafe_code)]` without FFI."
                .to_owned(),
        },
    ]
}

fn revisit_triggers() -> Vec<String> {
    vec![
        "Held-out Track 39.5 expert systematic-review strategies exceed `QueryEquivalenceBudget::default()` (`max_variables: 64` or `max_bdd_nodes: 8192`) on >= 10% of valid in-scope queries because of BDD node blowup rather than unmapped constructs.".to_owned(),
        "Approved Track 39 scope expands beyond finite propositional Boolean + bounded proximity axioms to require non-propositional theories (such as linear integer arithmetic over publication-date bounds or unbounded string/regex theories) that cannot be lowered into `BddArena`.".to_owned(),
        "Measured wall-clock latency or peak RSS on admitted <= 64-variable workloads breaches interactive CLI/MCP validation SLOs even after static variable-ordering improvements inside `BddArena`.".to_owned(),
        "A candidate solver passes `cargo-vet` `safe-to-deploy` review, preserves `#![forbid(unsafe_code)]` with zero C/C++ FFI in `evidence-search-core`, supports neutral MSRV `1.88`, and demonstrates 100% differential parity on witness realizability and fail-closed budget enforcement.".to_owned(),
    ]
}
