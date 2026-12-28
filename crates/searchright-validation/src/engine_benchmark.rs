//! Track 39.4 baseline BDD measurement and external solver reuse evaluation.
//!
//! Runs five deterministic query-family workloads through
//! [`evidence_search_core::analyze_declared_query_model`] and records exact
//! resource usage (`variables`, `input_nodes`, `bdd_nodes`, `work_units`) and
//! fail-closed budget enforcement alongside a multi-criterion evaluation of
//! external `OxiDD` and SMT/SAT solver reuse.

use std::collections::BTreeMap;

use evidence_search_contracts::{
    DeclaredSemanticsAssumptions, QueryExpr, SearchField, SearchTerm, SemanticClassification,
    UnknownClassificationReason,
};
use evidence_search_core::{QueryEquivalenceBudget, analyze_declared_query_model};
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
    /// Measurements collected across the five deterministic query-family workloads.
    pub workloads: Vec<WorkloadMeasurement>,
    /// Multi-criterion evaluations for external solver candidates (`oxidd`, `smt_z3_or_sat`).
    pub evaluations: Vec<SolverReuseEvaluation>,
    /// Concrete quantitative triggers that would reopen the adoption decision.
    pub revisit_triggers: Vec<String>,
    /// Explicit claim boundary separating model measurements from live provider equivalence.
    pub claim_boundary: String,
}

/// Measure the baseline ROBDD query-equivalence engine across five deterministic
/// query-family workloads and attach the Track 39.4 `OxiDD`/SMT evaluation.
pub fn measure_bdd_engine_baseline(
    budget: QueryEquivalenceBudget,
) -> Result<EngineMeasurementReport, ValidationError> {
    let default_assumptions = DeclaredSemanticsAssumptions::default();

    let (simple_src, simple_tgt) = build_simple_4var_workload();
    let simple_4var = evaluate_workload(
        "simple_4var",
        &simple_src,
        &simple_tgt,
        &default_assumptions,
        budget,
        false,
    )?;

    let (pico_src, pico_tgt) = build_pico_16var_workload();
    let pico_16var = evaluate_workload(
        "pico_16var",
        &pico_src,
        &pico_tgt,
        &default_assumptions,
        budget,
        false,
    )?;

    let (vocab_src, vocab_tgt, vocab_assumptions) = build_vocab_trunc_24var_workload();
    let vocab_trunc_24var = evaluate_workload(
        "vocab_trunc_24var",
        &vocab_src,
        &vocab_tgt,
        &vocab_assumptions,
        budget,
        false,
    )?;

    let (prox_src, prox_tgt, prox_assumptions) = build_proximity_32var_workload();
    let proximity_32var = evaluate_workload(
        "proximity_32var",
        &prox_src,
        &prox_tgt,
        &prox_assumptions,
        budget,
        false,
    )?;

    let (stress_src, stress_tgt) = build_budget_stress_probe_workload();
    let stress_budget = QueryEquivalenceBudget {
        max_variables: budget.max_variables.min(4),
        max_bdd_nodes: budget.max_bdd_nodes.min(4),
        ..budget
    };
    let budget_stress_probe = evaluate_workload(
        "budget_stress_probe",
        &stress_src,
        &stress_tgt,
        &default_assumptions,
        stress_budget,
        true,
    )?;

    Ok(EngineMeasurementReport {
        decision: AdoptionDecision::RetainBaseline,
        workloads: vec![
            simple_4var,
            pico_16var,
            vocab_trunc_24var,
            proximity_32var,
            budget_stress_probe,
        ],
        evaluations: solver_evaluations(),
        revisit_triggers: revisit_triggers(),
        claim_boundary: REPORT_CLAIM_BOUNDARY.to_owned(),
    })
}

fn evaluate_workload(
    workload_id: &str,
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
    expect_budget_exceeded: bool,
) -> Result<WorkloadMeasurement, ValidationError> {
    let report = analyze_declared_query_model(source, target, assumptions, budget);
    let classification_tag = classification_tag(&report.classification).to_owned();

    if let SemanticClassification::Unknown { reason, detail } = &report.classification {
        match reason {
            UnknownClassificationReason::BudgetExceeded => {
                return Ok(WorkloadMeasurement {
                    workload_id: workload_id.to_owned(),
                    variables: 0,
                    input_nodes: 0,
                    bdd_nodes: 0,
                    work_units: 0,
                    classification_tag,
                    within_budget: false,
                });
            }
            UnknownClassificationReason::InvalidInput => {
                return Err(ValidationError::Invariant(format!(
                    "workload `{workload_id}` rejected invalid input or budget: {detail}"
                )));
            }
            _ => {
                return Err(ValidationError::Invariant(format!(
                    "workload `{workload_id}` failed with unexpected classification `{classification_tag}`: {detail}"
                )));
            }
        }
    }

    if expect_budget_exceeded {
        return Err(ValidationError::Invariant(format!(
            "stress workload `{workload_id}` unexpectedly succeeded inside tight budget"
        )));
    }

    let Some(usage) = report.usage else {
        return Err(ValidationError::Invariant(format!(
            "workload `{workload_id}` returned `{classification_tag}` without resource usage"
        )));
    };

    Ok(WorkloadMeasurement {
        workload_id: workload_id.to_owned(),
        variables: usage.variables,
        input_nodes: usage.input_nodes,
        bdd_nodes: usage.bdd_nodes,
        work_units: usage.work_units,
        classification_tag,
        within_budget: true,
    })
}

const fn classification_tag(classification: &SemanticClassification) -> &'static str {
    match classification {
        SemanticClassification::Equivalent => "equivalent",
        SemanticClassification::BroadenedSuperset => "broadened_superset",
        SemanticClassification::NarrowedSubset => "narrowed_subset",
        SemanticClassification::Incomparable => "incomparable",
        SemanticClassification::Unknown { reason, .. } => match reason {
            UnknownClassificationReason::UnsupportedConstruct => "unknown:unsupported_construct",
            UnknownClassificationReason::UnmappedVocabularyExpansion => {
                "unknown:unmapped_vocabulary_expansion"
            }
            UnknownClassificationReason::UnmappedTruncationExpansion => {
                "unknown:unmapped_truncation_expansion"
            }
            UnknownClassificationReason::UnmodelledRestriction => "unknown:unmodelled_restriction",
            UnknownClassificationReason::BudgetExceeded => "unknown:budget_exceeded",
            UnknownClassificationReason::InvalidInput => "unknown:invalid_input",
            UnknownClassificationReason::UnmappedFieldScope => "unknown:unmapped_field_scope",
        },
    }
}

fn literal_term(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: false,
        },
    }
}

fn truncated_term(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: true,
        },
    }
}

fn mesh_term(text: &str, explode: bool) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode,
            phrase: false,
            truncation: false,
        },
    }
}

fn prox_expr(
    left_text: &str,
    right_text: &str,
    field: SearchField,
    distance: u16,
    ordered: bool,
) -> QueryExpr {
    QueryExpr::Proximity {
        left: Box::new(literal_term(left_text, field.clone())),
        right: Box::new(literal_term(right_text, field)),
        distance,
        ordered,
    }
}

const fn and_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::And { children }
}

const fn or_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::Or { children }
}

fn build_simple_4var_workload() -> (QueryExpr, QueryExpr) {
    let source = and_group(vec![
        literal_term("asthma", SearchField::TitleAbstract),
        literal_term("inhaler", SearchField::Title),
        literal_term("trial", SearchField::Abstract),
    ]);
    let target = and_group(vec![
        or_group(vec![
            literal_term("asthma", SearchField::Title),
            literal_term("asthma", SearchField::Abstract),
        ]),
        literal_term("inhaler", SearchField::Title),
        literal_term("trial", SearchField::Abstract),
    ]);
    (source, target)
}

fn build_pico_16var_workload() -> (QueryExpr, QueryExpr) {
    let p_block = or_group(vec![
        literal_term("pico_p1", SearchField::Title),
        literal_term("pico_p2", SearchField::Title),
        literal_term("pico_p3", SearchField::Title),
        literal_term("pico_p4", SearchField::Title),
    ]);
    let i_block = or_group(vec![
        literal_term("pico_i1", SearchField::Title),
        literal_term("pico_i2", SearchField::Title),
        literal_term("pico_i3", SearchField::Title),
        literal_term("pico_i4", SearchField::Title),
    ]);
    let c_block = or_group(vec![
        literal_term("pico_c1", SearchField::Title),
        literal_term("pico_c2", SearchField::Title),
        literal_term("pico_c3", SearchField::Title),
        literal_term("pico_c4", SearchField::Title),
    ]);
    let o_block = or_group(vec![
        literal_term("pico_o1", SearchField::Title),
        literal_term("pico_o2", SearchField::Title),
        literal_term("pico_o3", SearchField::Title),
        literal_term("pico_o4", SearchField::Title),
    ]);

    let source = and_group(vec![
        p_block.clone(),
        i_block.clone(),
        c_block,
        o_block.clone(),
    ]);
    let target = and_group(vec![p_block, i_block, o_block]);
    (source, target)
}

fn build_vocab_trunc_24var_workload() -> (QueryExpr, QueryExpr, DeclaredSemanticsAssumptions) {
    let mut vocabulary_expansions = BTreeMap::new();
    vocabulary_expansions.insert(
        "MeSH:Cardiovascular Diseases".to_owned(),
        vec![
            "MeSH:Arrhythmias, Cardiac".to_owned(),
            "MeSH:Cardiomyopathies".to_owned(),
            "MeSH:Coronary Artery Disease".to_owned(),
            "MeSH:Endocarditis".to_owned(),
            "MeSH:Heart Failure".to_owned(),
            "MeSH:Heart Valve Diseases".to_owned(),
            "MeSH:Hypertension".to_owned(),
            "MeSH:Myocardial Infarction".to_owned(),
            "MeSH:Myocarditis".to_owned(),
            "MeSH:Pericarditis".to_owned(),
            "MeSH:Vascular Diseases".to_owned(),
        ],
    );

    let mut truncation_expansions = BTreeMap::new();
    truncation_expansions.insert(
        "cardi*".to_owned(),
        vec![
            "cardiac".to_owned(),
            "cardiology".to_owned(),
            "cardiomyopathy".to_owned(),
            "cardiopulmonary".to_owned(),
            "cardiotoxicity".to_owned(),
            "cardiovascular".to_owned(),
        ],
    );
    truncation_expansions.insert(
        "therap*".to_owned(),
        vec![
            "therapeutic".to_owned(),
            "therapeutics".to_owned(),
            "therapies".to_owned(),
            "therapies_adjunctive".to_owned(),
            "therapist".to_owned(),
            "therapy".to_owned(),
        ],
    );

    let assumptions = DeclaredSemanticsAssumptions {
        vocabulary_expansions,
        truncation_expansions,
        ..DeclaredSemanticsAssumptions::default()
    };

    let source = and_group(vec![
        mesh_term("Cardiovascular Diseases", false),
        truncated_term("cardi*", SearchField::Title),
        truncated_term("therap*", SearchField::Abstract),
    ]);
    let target = and_group(vec![
        mesh_term("Cardiovascular Diseases", true),
        truncated_term("cardi*", SearchField::Title),
        truncated_term("therap*", SearchField::Abstract),
    ]);

    (source, target, assumptions)
}

fn build_proximity_32var_workload() -> (QueryExpr, QueryExpr, DeclaredSemanticsAssumptions) {
    let assumptions = DeclaredSemanticsAssumptions {
        allow_exact_proximity_predicates: true,
        ..DeclaredSemanticsAssumptions::default()
    };

    let title_pairs = [
        ("prox_t0", "prox_u0"),
        ("prox_t1", "prox_u1"),
        ("prox_t2", "prox_u2"),
    ];
    let abstract_pairs = [
        ("prox_a0", "prox_b0"),
        ("prox_a1", "prox_b1"),
        ("prox_a2", "prox_b2"),
    ];

    let source_title = or_group(
        title_pairs
            .iter()
            .map(|(left, right)| prox_expr(left, right, SearchField::Title, 1, true))
            .collect(),
    );
    let source_abstract = or_group(
        abstract_pairs
            .iter()
            .map(|(left, right)| prox_expr(left, right, SearchField::Abstract, 1, true))
            .collect(),
    );
    let kw0 = literal_term("prox_kw0", SearchField::Keyword);
    let kw1 = literal_term("prox_kw1", SearchField::Keyword);

    let mut target_title_clauses = Vec::with_capacity(6);
    for (left, right) in title_pairs {
        target_title_clauses.push(prox_expr(left, right, SearchField::Title, 2, true));
        target_title_clauses.push(prox_expr(left, right, SearchField::Title, 2, false));
    }
    let mut target_abstract_clauses = Vec::with_capacity(6);
    for (left, right) in abstract_pairs {
        target_abstract_clauses.push(prox_expr(left, right, SearchField::Abstract, 2, true));
        target_abstract_clauses.push(prox_expr(left, right, SearchField::Abstract, 2, false));
    }

    let source = and_group(vec![source_title, source_abstract, kw0.clone()]);
    let target = and_group(vec![
        or_group(target_title_clauses),
        or_group(target_abstract_clauses),
        or_group(vec![kw0, kw1]),
    ]);

    (source, target, assumptions)
}

fn build_budget_stress_probe_workload() -> (QueryExpr, QueryExpr) {
    let first_half = or_group(vec![
        literal_term("stress_00", SearchField::Title),
        literal_term("stress_01", SearchField::Title),
        literal_term("stress_02", SearchField::Title),
        literal_term("stress_03", SearchField::Title),
        literal_term("stress_04", SearchField::Title),
        literal_term("stress_05", SearchField::Title),
    ]);
    let second_half = or_group(vec![
        literal_term("stress_06", SearchField::Title),
        literal_term("stress_07", SearchField::Title),
        literal_term("stress_08", SearchField::Title),
        literal_term("stress_09", SearchField::Title),
        literal_term("stress_10", SearchField::Title),
        literal_term("stress_11", SearchField::Title),
    ]);
    let source = and_group(vec![first_half.clone(), second_half]);
    let target = first_half;
    (source, target)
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
