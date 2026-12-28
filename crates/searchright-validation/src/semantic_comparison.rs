//! Declared-model semantic comparison and translation-review preservation.

use schemars::JsonSchema;
use searchright_contracts::{CompiledStrategy, DeclaredModelComparisonReport, Validate};
use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// Combined compilation and declared-model semantic comparison assessment.
///
/// Always keeps compiler loss warnings and review requirements intact and never
/// claims live provider retrieval equivalence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TranslationComparisonAssessment {
    /// Compiled strategy whose warnings and review flags are preserved.
    pub compiled: CompiledStrategy,
    /// Bounded declared-model comparison report for the strategy pair.
    pub report: DeclaredModelComparisonReport,
    /// Whether `compiled.review_required` matches the underlying compiler warnings.
    pub compiler_review_preserved: bool,
    /// Whether live provider retrieval equivalence is proven (always `false`).
    pub live_equivalence_proven: bool,
}

/// Assess a compiled translation alongside a declared-model comparison report.
///
/// Validates `report`, checks that `compiled.review_required` agrees with
/// `compiled.warnings`, preserves `compiled` and `report` verbatim, and always
/// sets `live_equivalence_proven` to `false`.
pub fn assess_translation_comparison(
    compiled: &CompiledStrategy,
    report: &DeclaredModelComparisonReport,
) -> Result<TranslationComparisonAssessment, ValidationError> {
    report.validate()?;
    let compiler_review_preserved =
        compiled.review_required == compiled.warnings.iter().any(|w| w.review_required);

    Ok(TranslationComparisonAssessment {
        compiled: compiled.clone(),
        report: report.clone(),
        compiler_review_preserved,
        live_equivalence_proven: false,
    })
}
