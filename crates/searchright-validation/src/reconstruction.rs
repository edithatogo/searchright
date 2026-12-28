//! Track 43.2 literal and plausible query reconstruction scenarios.
//!
//! Validates sets of published-query reconstruction scenarios with frozen
//! pre-execution assumptions and fail-closed rejection of silent auto-repair.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// How a reconstructed search query relates to the published native strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReconstructionMode {
    /// Exact verbatim query string as published, without repair or normalization.
    LiteralAsPublished,
    /// Plausible, defensible analyst interpretation of an ambiguous published strategy.
    PlausibleDefensible,
    /// Query clarified directly through corresponding-author correspondence.
    AuthorClarified,
    /// Explicitly labelled correction of a syntactically defective published query.
    LabelledCorrected,
}

/// Explicit assumption frozen prior to executing a reconstructed search scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FrozenAssumption {
    /// Unique identifier for this assumption within its scenario.
    pub assumption_id: String,
    /// Classification of the assumption (for example, `field_mapping` or `syntax_repair`).
    pub category: String,
    /// Human-readable description of the assumption and its rationale.
    pub description: String,
    /// Whether the assumption was frozen prior to any execution attempt.
    pub frozen_before_execution: bool,
    /// Optional reference to the source evidence location supporting this assumption.
    pub evidence_location_ref: Option<String>,
}

/// One literal or reconstructed search scenario evaluated against a published report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReconstructionScenario {
    /// Unique identifier for this reconstruction scenario within the scenario set.
    pub scenario_id: String,
    /// Identifier of the published review or audit report under reconstruction.
    pub report_id: String,
    /// Label identifying the target database or source interface.
    pub source_label: String,
    /// Reconstruction mode governing how `reconstructed_query` relates to `published_native_query`.
    pub mode: ReconstructionMode,
    /// Verbatim native query string extracted from the published report or supplement.
    pub published_native_query: String,
    /// Query string associated with this scenario; must match `published_native_query` verbatim for `LiteralAsPublished`.
    pub reconstructed_query: String,
    /// Explicit pre-execution assumptions explaining any divergence or interpretation.
    pub assumptions: Vec<FrozenAssumption>,
    /// Whether any silent auto-repair was applied; must always be `false`.
    pub silently_auto_repaired: bool,
    /// Whether `reconstructed_query` is syntactically executable as written.
    pub executable_as_written: bool,
    /// Optional note documenting syntax defects when a query is not executable as written.
    pub syntax_defect_note: Option<String>,
}

/// Deterministic validation summary for a set of query reconstruction scenarios.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReconstructionScenarioSetReport {
    /// Report identifier bound to every scenario in the validated set.
    pub report_id: String,
    /// Total number of validated scenarios in the set.
    pub scenario_count: usize,
    /// Whether at least one `LiteralAsPublished` baseline scenario is present.
    pub has_literal_baseline: bool,
    /// `true` if and only if every `LiteralAsPublished` scenario is executable as written.
    pub literal_executable: bool,
    /// Number of `PlausibleDefensible` scenarios in the set.
    pub plausible_scenario_count: usize,
    /// Number of `LabelledCorrected` scenarios in the set.
    pub corrected_scenario_count: usize,
    /// Total count of frozen assumptions across all scenarios in the set.
    pub total_frozen_assumptions: usize,
    /// Whether silent auto-repair was detected (always `false` on valid sets).
    pub silent_auto_repair_detected: bool,
    /// Deterministic sorted list of validated `scenario_id` values.
    pub scenario_ids: Vec<String>,
}

/// Validate a set of literal and plausible query reconstruction scenarios for a report.
///
/// Fails closed if `report_id` or any text field is blank or contains disallowed
/// control characters, if `scenarios` is empty, if any scenario belongs to a
/// different report, if duplicate scenario or per-scenario assumption identifiers
/// appear, if `silently_auto_repaired` is `true`, if any assumption is not frozen
/// before execution, if a `LiteralAsPublished` scenario mutates
/// `published_native_query` or omits `syntax_defect_note` when non-executable, if a
/// non-literal reconstruction diverges from `published_native_query` without frozen
/// assumptions, or if the scenario set lacks a `LiteralAsPublished` baseline.
pub fn validate_reconstruction_scenarios(
    report_id: &str,
    scenarios: &[ReconstructionScenario],
) -> Result<ReconstructionScenarioSetReport, ValidationError> {
    require_single_line_text(report_id, "report_id")?;
    if scenarios.is_empty() {
        return Err(ValidationError::Invariant(
            "reconstruction scenario set must not be empty".to_owned(),
        ));
    }

    let mut seen_scenario_ids = BTreeSet::new();
    let mut has_literal_baseline = false;
    let mut literal_executable = true;
    let mut plausible_scenario_count = 0_usize;
    let mut corrected_scenario_count = 0_usize;
    let mut total_frozen_assumptions = 0_usize;

    for scenario in scenarios {
        validate_single_scenario(report_id, scenario, &mut seen_scenario_ids)?;

        match scenario.mode {
            ReconstructionMode::LiteralAsPublished => {
                has_literal_baseline = true;
                if !scenario.executable_as_written {
                    literal_executable = false;
                }
            }
            ReconstructionMode::PlausibleDefensible => {
                plausible_scenario_count += 1;
            }
            ReconstructionMode::AuthorClarified => {}
            ReconstructionMode::LabelledCorrected => {
                corrected_scenario_count += 1;
            }
        }

        total_frozen_assumptions += scenario.assumptions.len();
    }

    if !has_literal_baseline {
        return Err(ValidationError::Invariant(
            "scenario set must retain a literal_as_published baseline".to_owned(),
        ));
    }

    let scenario_ids = seen_scenario_ids.into_iter().map(str::to_owned).collect();

    Ok(ReconstructionScenarioSetReport {
        report_id: report_id.to_owned(),
        scenario_count: scenarios.len(),
        has_literal_baseline,
        literal_executable,
        plausible_scenario_count,
        corrected_scenario_count,
        total_frozen_assumptions,
        silent_auto_repair_detected: false,
        scenario_ids,
    })
}

fn validate_single_scenario<'a>(
    expected_report_id: &str,
    scenario: &'a ReconstructionScenario,
    seen_scenario_ids: &mut BTreeSet<&'a str>,
) -> Result<(), ValidationError> {
    require_single_line_text(&scenario.scenario_id, "scenario.scenario_id")?;
    require_single_line_text(&scenario.report_id, "scenario.report_id")?;
    require_single_line_text(&scenario.source_label, "scenario.source_label")?;
    require_multiline_text(
        &scenario.published_native_query,
        "scenario.published_native_query",
    )?;
    require_multiline_text(
        &scenario.reconstructed_query,
        "scenario.reconstructed_query",
    )?;

    if let Some(defect_note) = scenario.syntax_defect_note.as_deref() {
        require_multiline_text(defect_note, "scenario.syntax_defect_note")?;
    }

    if scenario.report_id != expected_report_id {
        return Err(ValidationError::Invariant(format!(
            "scenario `{}` report_id `{}` does not match expected `{expected_report_id}`",
            scenario.scenario_id, scenario.report_id
        )));
    }

    if !seen_scenario_ids.insert(scenario.scenario_id.as_str()) {
        return Err(ValidationError::Invariant(format!(
            "duplicate reconstruction scenario_id `{}`",
            scenario.scenario_id
        )));
    }

    if scenario.silently_auto_repaired {
        return Err(ValidationError::Invariant(format!(
            "scenario `{}` must not apply silent auto-repair",
            scenario.scenario_id
        )));
    }

    validate_scenario_assumptions(&scenario.scenario_id, &scenario.assumptions)?;

    match scenario.mode {
        ReconstructionMode::LiteralAsPublished => {
            if scenario.reconstructed_query != scenario.published_native_query {
                return Err(ValidationError::Invariant(format!(
                    "literal_as_published scenario `{}` must preserve published_native_query verbatim without silent auto-repair",
                    scenario.scenario_id
                )));
            }
            if !scenario.executable_as_written && scenario.syntax_defect_note.is_none() {
                return Err(ValidationError::Invariant(format!(
                    "non-executable literal_as_published scenario `{}` requires a non-blank syntax_defect_note",
                    scenario.scenario_id
                )));
            }
        }
        ReconstructionMode::PlausibleDefensible
        | ReconstructionMode::AuthorClarified
        | ReconstructionMode::LabelledCorrected => {
            if scenario.reconstructed_query != scenario.published_native_query
                && scenario.assumptions.is_empty()
            {
                return Err(ValidationError::Invariant(format!(
                    "reconstructed scenario `{}` diverges from published_native_query without frozen assumptions",
                    scenario.scenario_id
                )));
            }
        }
    }

    Ok(())
}

fn validate_scenario_assumptions(
    scenario_id: &str,
    assumptions: &[FrozenAssumption],
) -> Result<(), ValidationError> {
    let mut seen_assumption_ids = BTreeSet::new();
    for assumption in assumptions {
        require_single_line_text(&assumption.assumption_id, "assumption.assumption_id")?;
        if !seen_assumption_ids.insert(assumption.assumption_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "scenario `{scenario_id}` contains duplicate assumption_id `{}`",
                assumption.assumption_id
            )));
        }
        require_single_line_text(&assumption.category, "assumption.category")?;
        require_multiline_text(&assumption.description, "assumption.description")?;
        if let Some(evidence_ref) = assumption.evidence_location_ref.as_deref() {
            require_single_line_text(evidence_ref, "assumption.evidence_location_ref")?;
        }
        if !assumption.frozen_before_execution {
            return Err(ValidationError::Invariant(format!(
                "scenario `{scenario_id}` assumption `{}` must be frozen_before_execution",
                assumption.assumption_id
            )));
        }
    }
    Ok(())
}

fn require_single_line_text(value: &str, field: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        return Err(ValidationError::Invariant(format!(
            "{field} must not be blank"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(ValidationError::Invariant(format!(
            "{field} must not contain control characters"
        )));
    }
    Ok(())
}

fn require_multiline_text(value: &str, field: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        return Err(ValidationError::Invariant(format!(
            "{field} must not be blank"
        )));
    }
    if value
        .chars()
        .any(|character| character.is_control() && character != '\n' && character != '\t')
    {
        return Err(ValidationError::Invariant(format!(
            "{field} must not contain control characters"
        )));
    }
    Ok(())
}
