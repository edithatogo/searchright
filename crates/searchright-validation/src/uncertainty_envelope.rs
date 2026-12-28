//! Track 43.3 record-set differences, known-study retention, and interpretation uncertainty envelopes.
//!
//! Computes deterministic, integer-basis-point summaries over multiple
//! retrieval scenario observations (such as query reformulations, threshold
//! choices, or index-epoch snapshots) alongside known-study retention bounds.
//!
//! Interpretation uncertainty envelopes characterize bounded variability across
//! declared retrieval scenarios; they are not frequentist confidence intervals
//! and cannot identify historical index drift without historical snapshots.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

const BASIS_POINTS_SCALE: u32 = 10_000;
const CLAIM_BOUNDARY_TEXT: &str = "Interpretation uncertainty envelopes describe bounded scenario variability across declared retrieval observations rather than frequentist confidence intervals, and do not identify historical index drift without historical snapshots.";

/// Retrieval record-set observation for a single analytical scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScenarioRetrievalObservation {
    /// Unique identifier for this scenario within the envelope report.
    pub scenario_id: String,
    /// Human-readable label for the retrieval mode or specification variant.
    pub mode_label: String,
    /// Snapshot or index-epoch identifier under which records were retrieved.
    pub snapshot_epoch: String,
    /// Canonical set of retrieved record identifiers for this scenario.
    pub retrieved_record_ids: BTreeSet<String>,
    /// Whether this observation was captured from an archived historical snapshot.
    pub is_historical_snapshot: bool,
}

/// Pairwise record-set comparison between two canonically ordered scenarios.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PairwiseRecordSetDiff {
    /// Lexicographically earlier scenario identifier in the comparison pair.
    pub left_scenario_id: String,
    /// Lexicographically later scenario identifier in the comparison pair.
    pub right_scenario_id: String,
    /// Number of record identifiers present in both scenarios.
    pub shared_count: usize,
    /// Number of record identifiers present only in the left scenario.
    pub left_only_count: usize,
    /// Number of record identifiers present only in the right scenario.
    pub right_only_count: usize,
    /// Total distinct record identifiers across the two scenarios.
    pub union_count: usize,
    /// Pairwise Jaccard similarity in integer basis points (`0..=10_000`, floor-rounded; `10_000` when both sets are empty).
    pub jaccard_bps: u32,
    /// Whether both scenarios share the exact same `snapshot_epoch`.
    pub same_snapshot_epoch: bool,
    /// Whether scenario differences are confounded by differing `snapshot_epoch` values.
    pub index_drift_confounded: bool,
}

/// Bounded interpretation uncertainty envelope across retrieval scenarios.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InterpretationUncertaintyEnvelope {
    /// Identifier of the uncertainty envelope report.
    pub report_id: String,
    /// Number of validated retrieval scenarios included in the envelope.
    pub scenario_count: usize,
    /// Minimum retrieved record count across all scenarios.
    pub min_retrieved_count: usize,
    /// Maximum retrieved record count across all scenarios.
    pub max_retrieved_count: usize,
    /// Number of record identifiers retrieved in every scenario.
    pub core_intersection_count: usize,
    /// Number of distinct record identifiers retrieved in at least one scenario.
    pub multiverse_union_count: usize,
    /// Number of declared known-seed record identifiers evaluated for retention.
    pub known_seed_count: usize,
    /// Minimum known-seed retention in basis points (`0..=10_000`, floor-rounded), or `None` when `known_seed_count == 0`.
    pub min_seed_retention_bps: Option<u32>,
    /// Maximum known-seed retention in basis points (`0..=10_000`, floor-rounded), or `None` when `known_seed_count == 0`.
    pub max_seed_retention_bps: Option<u32>,
    /// Canonically ordered pairwise record-set differences across all scenario pairs.
    pub pairwise_diffs: Vec<PairwiseRecordSetDiff>,
    /// Whether all scenarios share one `snapshot_epoch`, separating query effects from index drift.
    pub index_drift_separated: bool,
    /// Whether at least two distinct epochs are represented exclusively by historical snapshots.
    pub historical_drift_identifiable: bool,
    /// Always `false`; interpretation uncertainty envelopes are not frequentist confidence intervals.
    pub is_frequentist_confidence_interval: bool,
    /// Explicit epistemic claim boundary for this uncertainty envelope.
    pub claim_boundary: String,
}

/// Compute a deterministic interpretation uncertainty envelope across scenarios.
///
/// Enforces fail-closed validation on frequentist confidence-interval
/// misinterpretation, observation cardinality (`>= 2`), unique `scenario_id`s,
/// and non-blank control-character-free identifiers. Observations are sorted
/// canonically by `scenario_id` before computing pairwise comparisons so
/// outputs are invariant to input slice order.
///
/// All basis-point ratios (`jaccard_bps`, `min_seed_retention_bps`,
/// `max_seed_retention_bps`) use `u128` integer multiplication by `10_000`
/// followed by floor division. When `known_seed_ids` is empty, seed retention
/// bounds are `None`; when two compared record sets are both empty, pairwise
/// `jaccard_bps` is `10_000`.
pub fn compute_interpretation_envelope(
    report_id: &str,
    observations: &[ScenarioRetrievalObservation],
    known_seed_ids: &BTreeSet<String>,
    claim_as_confidence_interval: bool,
) -> Result<InterpretationUncertaintyEnvelope, ValidationError> {
    if claim_as_confidence_interval {
        return Err(ValidationError::Invariant(
            "an interpretation uncertainty envelope is not a frequentist confidence interval"
                .to_owned(),
        ));
    }

    validate_non_blank_text("report_id", report_id)?;

    if observations.len() < 2 {
        return Err(ValidationError::Invariant(
            "interpretation uncertainty envelope requires at least two scenario observations"
                .to_owned(),
        ));
    }

    for seed_id in known_seed_ids {
        validate_non_blank_text("known_seed_ids", seed_id)?;
    }

    let mut seen_scenarios = BTreeSet::new();
    for observation in observations {
        validate_non_blank_text("scenario_id", &observation.scenario_id)?;
        validate_non_blank_text("mode_label", &observation.mode_label)?;
        validate_non_blank_text("snapshot_epoch", &observation.snapshot_epoch)?;

        if !seen_scenarios.insert(observation.scenario_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "duplicate scenario_id `{}` in interpretation uncertainty envelope",
                observation.scenario_id
            )));
        }

        for record_id in &observation.retrieved_record_ids {
            validate_non_blank_text("retrieved_record_ids", record_id)?;
        }
    }

    let mut ordered_observations: Vec<&ScenarioRetrievalObservation> =
        observations.iter().collect();
    ordered_observations.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));

    let Some((first_observation, remaining_observations)) = ordered_observations.split_first()
    else {
        return Err(ValidationError::Invariant(
            "interpretation uncertainty envelope requires at least two scenario observations"
                .to_owned(),
        ));
    };

    let mut core_intersection = first_observation.retrieved_record_ids.clone();
    let mut multiverse_union = first_observation.retrieved_record_ids.clone();
    let mut min_retrieved_count = first_observation.retrieved_record_ids.len();
    let mut max_retrieved_count = first_observation.retrieved_record_ids.len();

    for observation in remaining_observations {
        let record_count = observation.retrieved_record_ids.len();
        min_retrieved_count = min_retrieved_count.min(record_count);
        max_retrieved_count = max_retrieved_count.max(record_count);
        core_intersection.retain(|record_id| observation.retrieved_record_ids.contains(record_id));
        multiverse_union.extend(observation.retrieved_record_ids.iter().cloned());
    }

    let core_intersection_count = core_intersection.len();
    let multiverse_union_count = multiverse_union.len();
    let known_seed_count = known_seed_ids.len();

    let (min_seed_retention_bps, max_seed_retention_bps) = if known_seed_ids.is_empty() {
        (None, None)
    } else {
        let mut lower_retention_bps = BASIS_POINTS_SCALE;
        let mut upper_retention_bps = 0_u32;
        for observation in &ordered_observations {
            let retained_count = observation
                .retrieved_record_ids
                .intersection(known_seed_ids)
                .count();
            let retention_bps = ratio_bps(retained_count, known_seed_count);
            lower_retention_bps = lower_retention_bps.min(retention_bps);
            upper_retention_bps = upper_retention_bps.max(retention_bps);
        }
        (Some(lower_retention_bps), Some(upper_retention_bps))
    };

    let mut pairwise_diffs = Vec::new();
    for (left_index, left_observation) in ordered_observations.iter().enumerate() {
        for right_observation in ordered_observations.iter().skip(left_index + 1) {
            let shared_count = left_observation
                .retrieved_record_ids
                .intersection(&right_observation.retrieved_record_ids)
                .count();
            let left_only_count = left_observation
                .retrieved_record_ids
                .difference(&right_observation.retrieved_record_ids)
                .count();
            let right_only_count = right_observation
                .retrieved_record_ids
                .difference(&left_observation.retrieved_record_ids)
                .count();
            let union_count = shared_count + left_only_count + right_only_count;
            let jaccard_bps = ratio_bps(shared_count, union_count);
            let same_snapshot_epoch =
                left_observation.snapshot_epoch == right_observation.snapshot_epoch;
            let index_drift_confounded = !same_snapshot_epoch;

            pairwise_diffs.push(PairwiseRecordSetDiff {
                left_scenario_id: left_observation.scenario_id.clone(),
                right_scenario_id: right_observation.scenario_id.clone(),
                shared_count,
                left_only_count,
                right_only_count,
                union_count,
                jaccard_bps,
                same_snapshot_epoch,
                index_drift_confounded,
            });
        }
    }

    let distinct_epochs = ordered_observations
        .iter()
        .map(|observation| observation.snapshot_epoch.as_str())
        .collect::<BTreeSet<&str>>()
        .len();
    let index_drift_separated = distinct_epochs == 1;
    let historical_drift_identifiable = distinct_epochs >= 2
        && ordered_observations
            .iter()
            .all(|observation| observation.is_historical_snapshot);

    Ok(InterpretationUncertaintyEnvelope {
        report_id: report_id.to_owned(),
        scenario_count: ordered_observations.len(),
        min_retrieved_count,
        max_retrieved_count,
        core_intersection_count,
        multiverse_union_count,
        known_seed_count,
        min_seed_retention_bps,
        max_seed_retention_bps,
        pairwise_diffs,
        index_drift_separated,
        historical_drift_identifiable,
        is_frequentist_confidence_interval: false,
        claim_boundary: CLAIM_BOUNDARY_TEXT.to_owned(),
    })
}

fn validate_non_blank_text(field_name: &str, value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        return Err(ValidationError::Invariant(format!(
            "{field_name} must not be blank"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(ValidationError::Invariant(format!(
            "{field_name} must not contain control characters"
        )));
    }
    Ok(())
}

/// Compute floor-rounded integer basis points (`0..=10_000`) via `u128` arithmetic.
///
/// When `denominator == 0` (such as Jaccard similarity over two empty sets),
/// returns `10_000`.
fn ratio_bps(numerator: usize, denominator: usize) -> u32 {
    if denominator == 0 {
        return BASIS_POINTS_SCALE;
    }
    let Ok(num_u128) = u128::try_from(numerator) else {
        return BASIS_POINTS_SCALE;
    };
    let Ok(den_u128) = u128::try_from(denominator) else {
        return 0;
    };
    let Some(scaled) = num_u128.checked_mul(u128::from(BASIS_POINTS_SCALE)) else {
        return BASIS_POINTS_SCALE;
    };
    u32::try_from(scaled / den_u128)
        .unwrap_or(BASIS_POINTS_SCALE)
        .min(BASIS_POINTS_SCALE)
}
