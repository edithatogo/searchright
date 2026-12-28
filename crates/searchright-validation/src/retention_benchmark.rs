//! Synthetic and corpus-backed retention benchmarking for strategy translations.
//!
//! Benchmarks pair [`QueryCompiler::analyze_declared_model`] semantic
//! classifications with AST-level evaluation via
//! [`evaluate_expr_on_witness`] across a declared document corpus. Results
//! evaluate only the portable query expression under declared model
//! assumptions; they never prove live provider retrieval equivalence or replace
//! expert-reviewed search translations.

use std::collections::BTreeSet;

use evidence_search_contracts::{
    DeclaredSemanticsAssumptions, RealizableDocumentWitness, SearchStrategy, SemanticClassification,
};
use evidence_search_core::{QueryCompiler, QueryEquivalenceBudget, evaluate_expr_on_witness};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

const MAX_WITNESS_ITEMS_PER_FIELD: usize = 128;
const SYNTHETIC_DOCUMENT_CLAIM_BOUNDARY: &str = "Synthetic retention-benchmark document.";
const EMPTY_BENCHMARK_CLAIM_BOUNDARY: &str = "No retention-benchmark cases were supplied; external expert-authored strategies and live provider retrieval validation remain required.";
const SYNTHETIC_BENCHMARK_CLAIM_BOUNDARY: &str = "Synthetic retention-benchmark evaluation under declared model assumptions only; external expert-authored strategies and live provider retrieval evidence remain required.";
const CORPUS_BENCHMARK_CLAIM_BOUNDARY: &str = "Retention benchmark evaluates portable query ASTs against corpus documents under declared model assumptions only; live provider retrieval equivalence is not proven.";

/// One document in a retention-benchmark corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionCorpusDocument {
    /// Unique document identifier within its benchmark case.
    pub doc_id: String,
    /// Ordered title token sequence.
    pub title_tokens: Vec<String>,
    /// Ordered abstract token sequence.
    pub abstract_tokens: Vec<String>,
    /// Keyword terms attached to the document.
    pub keyword_tokens: Vec<String>,
    /// Controlled-vocabulary subject headings attached to the document.
    pub subject_headings: Vec<String>,
}

/// One source-to-target translation case evaluated over a benchmark corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionBenchmarkCase {
    /// Unique identifier for this benchmark case.
    pub case_id: String,
    /// Original search strategy.
    pub source: SearchStrategy,
    /// Translated target search strategy.
    pub target: SearchStrategy,
    /// Explicit assumptions governing declared-model evaluation.
    pub assumptions: DeclaredSemanticsAssumptions,
    /// Corpus documents against which both strategies are evaluated.
    pub corpus: Vec<RetentionCorpusDocument>,
    /// Identifiers of known-relevant documents in `corpus`.
    pub known_relevant_ids: BTreeSet<String>,
    /// Whether this case uses synthetic corpus documents or test strategies.
    pub is_synthetic: bool,
}

/// Retention-benchmark outcome for a single translation case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionCaseOutcome {
    /// Benchmark case identifier.
    pub case_id: String,
    /// Five-way semantic comparison classification under declared assumptions.
    pub classification: SemanticClassification,
    /// Count of `known_relevant_ids` retrieved by `source`.
    pub source_retrieved_relevant: usize,
    /// Count of `known_relevant_ids` retrieved by `target`.
    pub target_retrieved_relevant: usize,
    /// Total count of `known_relevant_ids` declared for the case.
    pub known_relevant_total: usize,
    /// Fraction of `known_relevant_ids` retrieved by `source`.
    pub source_retention_rate: f64,
    /// Fraction of `known_relevant_ids` retrieved by `target`.
    pub target_retention_rate: f64,
    /// Sorted `doc_id` values in `known_relevant_ids` retrieved by `source` but not `target`.
    pub missed_known_studies: Vec<String>,
    /// True when the declared model classified `Equivalent` yet known studies were missed.
    pub silent_semantic_failure: bool,
    /// Whether this case is synthetic.
    pub is_synthetic: bool,
}

/// Aggregate retention-benchmark summary across all evaluated cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionBenchmarkSummary {
    /// Per-case outcomes in input order.
    pub case_outcomes: Vec<RetentionCaseOutcome>,
    /// Mean source retention rate across cases, or `None` when `case_outcomes` is empty.
    pub mean_source_retention_rate: Option<f64>,
    /// Mean target retention rate across cases, or `None` when `case_outcomes` is empty.
    pub mean_target_retention_rate: Option<f64>,
    /// Number of cases with `silent_semantic_failure == true`.
    pub silent_semantic_failures: usize,
    /// Number of cases classified as [`SemanticClassification::Unknown`].
    pub unknown_classifications: usize,
    /// True when `cases` is empty or any case has `is_synthetic == true`.
    pub external_expert_strategies_required: bool,
    /// Always `false`; AST corpus benchmarking never proves live provider retrieval.
    pub live_retrieval_proven: bool,
    /// Explicit epistemic claim boundary for this summary.
    pub claim_boundary: String,
}

/// Evaluate declared-model classification and corpus retention across benchmark cases.
///
/// Rejects blank or duplicate `case_id` values, empty `known_relevant_ids`,
/// blank or duplicate `doc_id` values within a case, malformed corpus witness
/// tokens, and `known_relevant_ids` entries absent from `corpus`.
///
/// When [`QueryCompiler::analyze_declared_model`] returns
/// [`SemanticClassification::Unknown`] and [`evaluate_expr_on_witness`] fails
/// due to an unmapped or unsupported construct, `unknown_classifications` is
/// incremented and the case records conservative zero counts
/// (`source_retrieved_relevant = 0`, `target_retrieved_relevant = 0`,
/// `source_retention_rate = 0.0`, `target_retention_rate = 0.0`, empty
/// `missed_known_studies`, and `silent_semantic_failure = false`) rather than
/// failing the entire benchmark batch.
pub fn evaluate_retention_benchmark(
    cases: &[RetentionBenchmarkCase],
    budget: QueryEquivalenceBudget,
) -> Result<RetentionBenchmarkSummary, ValidationError> {
    let mut seen_case_ids = BTreeSet::new();
    for case in cases {
        validate_case(case, &mut seen_case_ids)?;
    }

    let mut case_outcomes = Vec::with_capacity(cases.len());
    let mut silent_semantic_failures = 0_usize;
    let mut unknown_classifications = 0_usize;

    for case in cases {
        let outcome = evaluate_case(case, budget)?;
        if outcome.silent_semantic_failure {
            silent_semantic_failures += 1;
        }
        if matches!(
            outcome.classification,
            SemanticClassification::Unknown { .. }
        ) {
            unknown_classifications += 1;
        }
        case_outcomes.push(outcome);
    }

    let external_expert_strategies_required =
        cases.is_empty() || cases.iter().any(|case| case.is_synthetic);
    let (mean_source_retention_rate, mean_target_retention_rate) = if case_outcomes.is_empty() {
        (None, None)
    } else {
        let source_sum: f64 = case_outcomes
            .iter()
            .map(|outcome| outcome.source_retention_rate)
            .sum();
        let target_sum: f64 = case_outcomes
            .iter()
            .map(|outcome| outcome.target_retention_rate)
            .sum();
        let count = case_outcomes.len();
        (
            Some(source_sum / count_as_f64(count)),
            Some(target_sum / count_as_f64(count)),
        )
    };

    let claim_boundary = if cases.is_empty() {
        EMPTY_BENCHMARK_CLAIM_BOUNDARY.to_owned()
    } else if external_expert_strategies_required {
        SYNTHETIC_BENCHMARK_CLAIM_BOUNDARY.to_owned()
    } else {
        CORPUS_BENCHMARK_CLAIM_BOUNDARY.to_owned()
    };

    Ok(RetentionBenchmarkSummary {
        case_outcomes,
        mean_source_retention_rate,
        mean_target_retention_rate,
        silent_semantic_failures,
        unknown_classifications,
        external_expert_strategies_required,
        live_retrieval_proven: false,
        claim_boundary,
    })
}

fn validate_case<'a>(
    case: &'a RetentionBenchmarkCase,
    seen_case_ids: &mut BTreeSet<&'a str>,
) -> Result<(), ValidationError> {
    if case.case_id.trim().is_empty() {
        return Err(ValidationError::Invariant(
            "retention benchmark case_id must not be blank".to_owned(),
        ));
    }
    if !seen_case_ids.insert(case.case_id.as_str()) {
        return Err(ValidationError::Invariant(format!(
            "duplicate retention benchmark case_id `{}`",
            case.case_id
        )));
    }
    if case.known_relevant_ids.is_empty() {
        return Err(ValidationError::Invariant(format!(
            "retention benchmark case `{}` must declare non-empty known_relevant_ids",
            case.case_id
        )));
    }

    let mut corpus_ids = BTreeSet::new();
    for doc in &case.corpus {
        if doc.doc_id.trim().is_empty() {
            return Err(ValidationError::Invariant(format!(
                "retention benchmark case `{}` contains a corpus document with a blank doc_id",
                case.case_id
            )));
        }
        if !corpus_ids.insert(doc.doc_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "retention benchmark case `{}` contains duplicate doc_id `{}`",
                case.case_id, doc.doc_id
            )));
        }
        validate_document_tokens(&case.case_id, doc)?;
    }

    for relevant_id in &case.known_relevant_ids {
        if !corpus_ids.contains(relevant_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "retention benchmark case `{}` references known_relevant_id `{relevant_id}` not present in corpus",
                case.case_id
            )));
        }
    }

    Ok(())
}

fn validate_document_tokens(
    case_id: &str,
    doc: &RetentionCorpusDocument,
) -> Result<(), ValidationError> {
    for (field_name, tokens) in [
        ("title_tokens", &doc.title_tokens),
        ("abstract_tokens", &doc.abstract_tokens),
        ("keyword_tokens", &doc.keyword_tokens),
        ("subject_headings", &doc.subject_headings),
    ] {
        if tokens.len() > MAX_WITNESS_ITEMS_PER_FIELD {
            return Err(ValidationError::Invariant(format!(
                "retention benchmark case `{case_id}` document `{}` field `{field_name}` exceeds {MAX_WITNESS_ITEMS_PER_FIELD} entries",
                doc.doc_id
            )));
        }
        for token in tokens {
            if token.trim().is_empty() {
                return Err(ValidationError::Invariant(format!(
                    "retention benchmark case `{case_id}` document `{}` field `{field_name}` must not contain blank tokens",
                    doc.doc_id
                )));
            }
            if token.chars().any(char::is_control) {
                return Err(ValidationError::Invariant(format!(
                    "retention benchmark case `{case_id}` document `{}` field `{field_name}` must not contain control characters",
                    doc.doc_id
                )));
            }
        }
    }
    Ok(())
}

fn evaluate_case(
    case: &RetentionBenchmarkCase,
    budget: QueryEquivalenceBudget,
) -> Result<RetentionCaseOutcome, ValidationError> {
    let report = QueryCompiler::analyze_declared_model(
        &case.source,
        &case.target,
        &case.assumptions,
        budget,
    );
    let is_unknown = matches!(
        report.classification,
        SemanticClassification::Unknown { .. }
    );
    let known_relevant_total = case.known_relevant_ids.len();

    let mut source_retrieved_relevant = 0_usize;
    let mut target_retrieved_relevant = 0_usize;
    let mut missed = BTreeSet::new();

    for doc in &case.corpus {
        let witness = RealizableDocumentWitness {
            title_tokens: doc.title_tokens.clone(),
            abstract_tokens: doc.abstract_tokens.clone(),
            keyword_tokens: doc.keyword_tokens.clone(),
            subject_headings: doc.subject_headings.clone(),
            matched_source: true,
            matched_target: false,
            realizability_verified: true,
            claim_boundary: SYNTHETIC_DOCUMENT_CLAIM_BOUNDARY.to_owned(),
        };

        let source_match =
            match evaluate_expr_on_witness(&case.source.query, &case.assumptions, &witness) {
                Ok(matched) => matched,
                Err(_) if is_unknown => {
                    return Ok(unknown_fallback_outcome(
                        case,
                        report.classification,
                        known_relevant_total,
                    ));
                }
                Err(err) => return Err(ValidationError::Equivalence(err)),
            };
        let target_match =
            match evaluate_expr_on_witness(&case.target.query, &case.assumptions, &witness) {
                Ok(matched) => matched,
                Err(_) if is_unknown => {
                    return Ok(unknown_fallback_outcome(
                        case,
                        report.classification,
                        known_relevant_total,
                    ));
                }
                Err(err) => return Err(ValidationError::Equivalence(err)),
            };

        if case.known_relevant_ids.contains(&doc.doc_id) {
            if source_match {
                source_retrieved_relevant += 1;
                if !target_match {
                    missed.insert(doc.doc_id.clone());
                }
            }
            if target_match {
                target_retrieved_relevant += 1;
            }
        }
    }

    let missed_known_studies: Vec<String> = missed.into_iter().collect();
    let silent_semantic_failure =
        matches!(report.classification, SemanticClassification::Equivalent)
            && !missed_known_studies.is_empty();

    Ok(RetentionCaseOutcome {
        case_id: case.case_id.clone(),
        classification: report.classification,
        source_retrieved_relevant,
        target_retrieved_relevant,
        known_relevant_total,
        source_retention_rate: ratio(source_retrieved_relevant, known_relevant_total),
        target_retention_rate: ratio(target_retrieved_relevant, known_relevant_total),
        missed_known_studies,
        silent_semantic_failure,
        is_synthetic: case.is_synthetic,
    })
}

fn unknown_fallback_outcome(
    case: &RetentionBenchmarkCase,
    classification: SemanticClassification,
    known_relevant_total: usize,
) -> RetentionCaseOutcome {
    RetentionCaseOutcome {
        case_id: case.case_id.clone(),
        classification,
        source_retrieved_relevant: 0,
        target_retrieved_relevant: 0,
        known_relevant_total,
        source_retention_rate: 0.0,
        target_retention_rate: 0.0,
        missed_known_studies: Vec::new(),
        silent_semantic_failure: false,
        is_synthetic: case.is_synthetic,
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "retention benchmark intentionally projects bounded integer counts into f64 ratios"
)]
const fn count_as_f64(value: usize) -> f64 {
    value as f64
}

#[allow(
    clippy::cast_precision_loss,
    reason = "retention benchmark intentionally projects bounded integer counts into f64 ratios"
)]
const fn ratio(numerator: usize, denominator: usize) -> f64 {
    numerator as f64 / denominator as f64
}
