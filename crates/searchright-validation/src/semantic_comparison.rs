//! Declared-model semantic comparison and translation-review preservation.

use evidence_search_contracts::{
    CompiledStrategy, DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, QueryExpr,
    SearchDialect, SearchStrategy,
};
use evidence_search_core::{QueryCompiler, QueryEquivalenceBudget, analyze_declared_query_model};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// Request to compile a target strategy and compare its portable query semantics
/// against a source strategy under explicit declared assumptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationComparisonRequest {
    /// Source portable strategy used as the comparison baseline.
    pub source: SearchStrategy,
    /// Target portable strategy to compile and compare against `source`.
    pub target: SearchStrategy,
    /// Target dialect into which `target` is compiled.
    pub target_dialect: SearchDialect,
    /// Explicit assumptions governing the declared semantic model.
    pub assumptions: DeclaredSemanticsAssumptions,
    /// Resource bounds for bounded semantic comparison.
    pub budget: QueryEquivalenceBudget,
}

/// Combined compilation and declared-model semantic comparison assessment.
///
/// Always keeps compiler loss warnings and review requirements intact and never
/// claims live provider retrieval equivalence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TranslationComparisonAssessment {
    /// Unmodified compiled strategy output from [`QueryCompiler::compile`].
    pub compiled: CompiledStrategy,
    /// Bounded declared-model comparison report for the strategy pair.
    pub report: DeclaredModelComparisonReport,
    /// Whether `compiled.review_required` matches the underlying compiler warnings.
    pub compiler_review_preserved: bool,
    /// Whether live provider retrieval equivalence is proven (always `false`).
    pub live_equivalence_proven: bool,
}

/// Compare two portable query expressions under explicit declared assumptions.
///
/// Delegates to [`analyze_declared_query_model`]. Even an `Equivalent` result
/// never proves live provider retrieval equivalence.
#[must_use]
pub fn classify_query_pair(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> DeclaredModelComparisonReport {
    analyze_declared_query_model(source, target, assumptions, budget)
}

/// Compile the target strategy and classify the portable semantic relation
/// between `source` and `target` under declared assumptions.
///
/// Preserves `compiled.review_required`, `compiled.loss_codes`,
/// `compiled.fidelity`, and `compiled.warnings` untouched, and always sets
/// `live_equivalence_proven` to `false`.
pub fn classify_translation(
    request: &TranslationComparisonRequest,
) -> Result<TranslationComparisonAssessment, ValidationError> {
    let compiled = QueryCompiler::compile(&request.target, request.target_dialect.clone())?;
    let report = QueryCompiler::analyze_declared_model(
        &request.source,
        &request.target,
        &request.assumptions,
        request.budget,
    );
    let compiler_review_preserved =
        compiled.review_required == compiled.warnings.iter().any(|w| w.review_required);

    Ok(TranslationComparisonAssessment {
        compiled,
        report,
        compiler_review_preserved,
        live_equivalence_proven: false,
    })
}
