//! Track 43.5 SEARCH-REPLAY (R7) protocol, sampling-frame, and publication validator.
//!
//! Validates structural, sampling, registration, and pre-confirmation readiness
//! invariants for the SEARCH-REPLAY metaresearch study without claiming
//! executed results, registration, or independent human assessor availability.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

const PILOT_QUOTA_PER_STRATUM: usize = 8;
const CONFIRMATION_QUOTA_PER_STRATUM: usize = 50;

const ALL_STRATA: [SearchReplayStratum; 3] = [
    SearchReplayStratum::Biomedical,
    SearchReplayStratum::SocialEnvironmental,
    SearchReplayStratum::BibliometricScientometric,
];

/// Stratified sampling domain for the SEARCH-REPLAY study.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SearchReplayStratum {
    /// Biomedical systematic reviews.
    Biomedical,
    /// Social and environmental systematic reviews.
    SocialEnvironmental,
    /// Bibliometric and scientometric studies.
    BibliometricScientometric,
}

/// Study phase assigned to a sampling-frame entry.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SearchReplayPhase {
    /// Calibration and precision-review pilot phase (target 24 reports: 8 per stratum).
    Pilot,
    /// Held-out confirmatory phase (target 150 reports: 50 per stratum).
    Confirmation,
}

/// One sampled report in a SEARCH-REPLAY sampling frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SamplingFrameEntry {
    /// Unique identifier of the sampled published report.
    pub report_id: String,
    /// Sampling stratum assigned to the report.
    pub stratum: SearchReplayStratum,
    /// Declared study phase (`pilot` or `confirmation`) for this entry.
    pub phase: SearchReplayPhase,
    /// Rights and licensing partition governing source and supplement handling.
    pub rights_partition: String,
    /// Whether declared search supplements are accessible for reconstruction audit.
    pub supplement_accessible: bool,
    /// Whether the report was replaced due to supplement or licence inaccessibility (forbidden).
    pub replaced_due_to_inaccessibility: bool,
}

/// Protocol, sampling-frame, and readiness-gate contract for SEARCH-REPLAY.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchReplayProtocolContract {
    /// Stable protocol identifier (e.g., `R7`).
    pub protocol_id: String,
    /// Semantic version of the protocol contract.
    pub protocol_version: String,
    /// Whether the protocol has been formally registered before confirmation.
    pub is_registered: bool,
    /// Formal registration identifier; required and non-blank when `is_registered` is `true`.
    pub registration_identifier: Option<String>,
    /// Whether the study owner approved and froze the protocol before confirmatory data access.
    pub owner_approved_before_confirmation: bool,
    /// Whether independent human assessors are assigned for blinded reconstruction.
    pub independent_human_assessors_assigned: bool,
    /// Whether blinded dual reconstruction passes are configured.
    pub blinded_dual_reconstruction: bool,
    /// Sampled entries assigned to the pilot phase.
    pub pilot_entries: Vec<SamplingFrameEntry>,
    /// Sampled entries assigned to the confirmation phase.
    pub confirmation_entries: Vec<SamplingFrameEntry>,
    /// Whether the linked publication contract remains in `draft` status.
    pub publication_status_draft: bool,
    /// Whether executed study results exist to justify non-draft publication status.
    pub has_executed_results: bool,
}

/// Validated summary and confirmatory readiness report for a SEARCH-REPLAY contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchReplayProtocolReport {
    /// Validated protocol identifier.
    pub protocol_id: String,
    /// Total number of entries in `pilot_entries`.
    pub pilot_total: usize,
    /// Total number of entries in `confirmation_entries`.
    pub confirmation_total: usize,
    /// Per-stratum counts across `pilot_entries`, pre-populated at `0` for all three strata.
    pub pilot_stratum_counts: BTreeMap<SearchReplayStratum, usize>,
    /// Per-stratum counts across `confirmation_entries`, pre-populated at `0` for all three strata.
    pub confirmation_stratum_counts: BTreeMap<SearchReplayStratum, usize>,
    /// Whether `pilot_entries` and `confirmation_entries` are disjoint by `report_id`.
    pub pilot_confirmation_disjoint: bool,
    /// Whether `pilot_stratum_counts` is exactly 8 per stratum (24 total).
    pub pilot_quota_exact_24: bool,
    /// Whether `confirmation_stratum_counts` is exactly 50 per stratum (150 total).
    pub confirmation_quota_exact_150: bool,
    /// Whether all six confirmatory readiness gates and pilot/confirmation disjointness pass.
    pub confirmatory_execution_ready: bool,
    /// Explicit descriptions of any unmet confirmatory execution gates.
    pub open_gates: Vec<String>,
}

/// Validate a SEARCH-REPLAY protocol, sampling-frame, and publication contract.
///
/// Fails closed with [`ValidationError::Invariant`] on blank or control-character
/// identifiers, missing registration identifiers when `is_registered` is `true`,
/// non-draft publication claims without executed results, entries replaced due to
/// inaccessibility, mismatched phase tags, duplicate `report_id` values, or any
/// overlap between pilot and confirmation entries.
pub fn validate_search_replay_protocol(
    contract: &SearchReplayProtocolContract,
) -> Result<SearchReplayProtocolReport, ValidationError> {
    validate_non_blank_no_control(&contract.protocol_id, "protocol_id")?;
    validate_non_blank_no_control(&contract.protocol_version, "protocol_version")?;

    if let Some(reg_id) = &contract.registration_identifier {
        validate_non_blank_no_control(reg_id, "registration_identifier")?;
    } else if contract.is_registered {
        return Err(ValidationError::Invariant(
            "registered protocol requires a non-blank registration_identifier".to_owned(),
        ));
    }

    if !contract.publication_status_draft && !contract.has_executed_results {
        return Err(ValidationError::Invariant(
            "publication outside draft status requires executed results".to_owned(),
        ));
    }

    let mut pilot_counts = empty_stratum_counts();
    let mut confirmation_counts = empty_stratum_counts();
    let mut seen_pilot_ids = BTreeSet::new();
    let mut seen_confirmation_ids = BTreeSet::new();

    for entry in &contract.pilot_entries {
        validate_non_blank_no_control(&entry.report_id, "pilot_entries.report_id")?;
        validate_non_blank_no_control(&entry.rights_partition, "pilot_entries.rights_partition")?;
        if entry.phase != SearchReplayPhase::Pilot {
            return Err(ValidationError::Invariant(format!(
                "pilot entry `{}` has wrong phase tag",
                entry.report_id
            )));
        }
        if entry.replaced_due_to_inaccessibility {
            return Err(ValidationError::Invariant(format!(
                "pilot report `{}` must not be replaced due to supplement or licence inaccessibility",
                entry.report_id
            )));
        }
        if !seen_pilot_ids.insert(entry.report_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "duplicate pilot report_id `{}`",
                entry.report_id
            )));
        }
        *pilot_counts.entry(entry.stratum).or_insert(0) += 1;
    }

    for entry in &contract.confirmation_entries {
        validate_non_blank_no_control(&entry.report_id, "confirmation_entries.report_id")?;
        validate_non_blank_no_control(
            &entry.rights_partition,
            "confirmation_entries.rights_partition",
        )?;
        if entry.phase != SearchReplayPhase::Confirmation {
            return Err(ValidationError::Invariant(format!(
                "confirmation entry `{}` has wrong phase tag",
                entry.report_id
            )));
        }
        if entry.replaced_due_to_inaccessibility {
            return Err(ValidationError::Invariant(format!(
                "confirmation report `{}` must not be replaced due to supplement or licence inaccessibility",
                entry.report_id
            )));
        }
        if !seen_confirmation_ids.insert(entry.report_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "duplicate confirmation report_id `{}`",
                entry.report_id
            )));
        }
        if seen_pilot_ids.contains(entry.report_id.as_str()) {
            return Err(ValidationError::Invariant(format!(
                "pilot report `{}` must not enter confirmation",
                entry.report_id
            )));
        }
        *confirmation_counts.entry(entry.stratum).or_insert(0) += 1;
    }

    let pilot_total = contract.pilot_entries.len();
    let confirmation_total = contract.confirmation_entries.len();
    let pilot_confirmation_disjoint = true;
    let pilot_quota_exact_24 = has_exact_stratum_quota(&pilot_counts, PILOT_QUOTA_PER_STRATUM);
    let confirmation_quota_exact_150 =
        has_exact_stratum_quota(&confirmation_counts, CONFIRMATION_QUOTA_PER_STRATUM);

    let mut open_gates = Vec::new();
    if !pilot_quota_exact_24 {
        open_gates.push(
            "pilot_quota_exact_24: pilot sampling frame must contain 8 reports per stratum (24 total)"
                .to_owned(),
        );
    }
    if !confirmation_quota_exact_150 {
        open_gates.push(
            "confirmation_quota_exact_150: confirmation sampling frame must contain 50 reports per stratum (150 total)"
                .to_owned(),
        );
    }
    if !contract.is_registered {
        open_gates.push(
            "is_registered: protocol must be registered with a non-blank registration_identifier"
                .to_owned(),
        );
    }
    if !contract.owner_approved_before_confirmation {
        open_gates.push(
            "owner_approved_before_confirmation: owner approval and protocol freeze required before confirmation"
                .to_owned(),
        );
    }
    if !contract.independent_human_assessors_assigned {
        open_gates.push(
            "independent_human_assessors_assigned: independent human assessors must be assigned"
                .to_owned(),
        );
    }
    if !contract.blinded_dual_reconstruction {
        open_gates.push(
            "blinded_dual_reconstruction: blinded dual reconstruction passes must be configured"
                .to_owned(),
        );
    }

    let confirmatory_execution_ready = pilot_quota_exact_24
        && confirmation_quota_exact_150
        && contract.is_registered
        && contract.owner_approved_before_confirmation
        && contract.independent_human_assessors_assigned
        && contract.blinded_dual_reconstruction
        && pilot_confirmation_disjoint;

    Ok(SearchReplayProtocolReport {
        protocol_id: contract.protocol_id.clone(),
        pilot_total,
        confirmation_total,
        pilot_stratum_counts: pilot_counts,
        confirmation_stratum_counts: confirmation_counts,
        pilot_confirmation_disjoint,
        pilot_quota_exact_24,
        confirmation_quota_exact_150,
        confirmatory_execution_ready,
        open_gates,
    })
}

fn validate_non_blank_no_control(value: &str, field: &str) -> Result<(), ValidationError> {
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

fn empty_stratum_counts() -> BTreeMap<SearchReplayStratum, usize> {
    let mut counts = BTreeMap::new();
    for stratum in ALL_STRATA {
        counts.insert(stratum, 0);
    }
    counts
}

fn has_exact_stratum_quota(
    counts: &BTreeMap<SearchReplayStratum, usize>,
    expected_per_stratum: usize,
) -> bool {
    ALL_STRATA
        .iter()
        .all(|stratum| counts.get(stratum).copied() == Some(expected_per_stratum))
}
