//! Evidence-location-aware PRESS and PRISMA-S strategy audit evaluation.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use searchright_contracts::{FindingSeverity, PressElement};
use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// Assessment outcome for one PRESS or PRISMA-S strategy audit item.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AuditItemStatus {
    /// Complete reporting is backed by at least one concrete evidence location.
    Present,
    /// Required reporting item is absent from the audited artifacts.
    Missing,
    /// Evidence is present in at least one location but leaves material ambiguity.
    Ambiguous,
    /// Two or more distinct evidence locations contain conflicting statements.
    Contradictory,
    /// Underlying artifact could not be inspected due to an access limitation.
    Inaccessible,
}

/// Concrete source location grounding an audit observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidenceLocation {
    /// Stable identifier for the inspected strategy artifact or supplement.
    pub artifact_id: String,
    /// Logical section or heading path inside the artifact.
    pub section_path: String,
    /// Optional 1-based inclusive start line number.
    pub line_start: Option<u32>,
    /// Optional 1-based inclusive end line number.
    pub line_end: Option<u32>,
    /// Optional 0-based inclusive start byte offset.
    pub byte_start: Option<usize>,
    /// Optional 0-based exclusive end byte offset.
    pub byte_end: Option<usize>,
    /// Optional 64-char lowercase hex digest with optional `blake3:` or `sha256:` prefix.
    pub excerpt_digest: Option<String>,
}

/// PRISMA-S checklist item assessed during strategy auditing.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PrismaSChecklistItem {
    /// Item 1: database name.
    DatabaseName,
    /// Item 2: multi-database platform searching.
    MultiDatabasePlatform,
    /// Item 3: study registries.
    StudyRegistries,
    /// Item 4: online resources and browsing.
    OnlineResourcesAndBrowsing,
    /// Item 5: citation searching.
    CitationSearching,
    /// Item 6: contacts.
    Contacts,
    /// Item 7: other methods.
    OtherMethods,
    /// Item 8: full search strategies.
    FullSearchStrategies,
    /// Item 9: limits and restrictions.
    LimitsAndRestrictions,
    /// Item 10: search filters.
    SearchFilters,
    /// Item 11: prior work.
    PriorWork,
    /// Item 12: updates.
    Updates,
    /// Item 13: dates of searches.
    DatesOfSearches,
    /// Item 14: peer review.
    PeerReview,
    /// Item 15: total records.
    TotalRecords,
    /// Item 16: deduplication.
    Deduplication,
}

/// One evidence-location-grounded PRESS or PRISMA-S audit observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyAuditObservation {
    /// Unique identifier for this observation within `report_id`.
    pub observation_id: String,
    /// Identifier of the parent audit report.
    pub report_id: String,
    /// Label identifying the audited source, platform, or artifact collection.
    pub source_label: String,
    /// Optional PRESS 2015 element assessed by this observation.
    pub press_element: Option<PressElement>,
    /// Optional PRISMA-S checklist item assessed by this observation.
    pub prisma_s_item: Option<PrismaSChecklistItem>,
    /// Audit status assigned to the observation.
    pub status: AuditItemStatus,
    /// Severity associated with the observation.
    pub severity: FindingSeverity,
    /// Concrete artifact locations grounding this observation.
    pub locations: Vec<EvidenceLocation>,
    /// Written rationale explaining the status and severity.
    pub rationale: String,
    /// Non-blank explanation when artifact access is restricted or unavailable.
    pub access_limitation_note: Option<String>,
}

/// Aggregated, deterministic PRESS and PRISMA-S strategy audit report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrategyAuditReport {
    /// Audited report identifier.
    pub report_id: String,
    /// Total number of validated observations.
    pub total_observations: usize,
    /// Number of observations with [`AuditItemStatus::Present`].
    pub present_count: usize,
    /// Number of observations with [`AuditItemStatus::Missing`].
    pub missing_count: usize,
    /// Number of observations with [`AuditItemStatus::Ambiguous`].
    pub ambiguous_count: usize,
    /// Number of observations with [`AuditItemStatus::Contradictory`].
    pub contradictory_count: usize,
    /// Number of observations with [`AuditItemStatus::Inaccessible`].
    pub inaccessible_count: usize,
    /// Distinct PRESS elements assessed across all observations.
    pub press_elements_assessed: BTreeSet<PressElement>,
    /// Distinct PRISMA-S checklist items assessed across all observations.
    pub prisma_s_items_assessed: BTreeSet<PrismaSChecklistItem>,
    /// `true` iff at least one observation exists and all observations are `Present`.
    pub reconstructable_without_undocumented_assumptions: bool,
    /// Always `false`; artifact inaccessibility never implies poor reporting.
    pub poor_reporting_inferred_from_inaccessibility: bool,
    /// Validated observations sorted deterministically by `observation_id`.
    pub observations: Vec<StrategyAuditObservation>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct LocationIdentity<'a> {
    artifact_id: &'a str,
    section_path: &'a str,
    line_start: Option<u32>,
    line_end: Option<u32>,
    byte_start: Option<usize>,
    byte_end: Option<usize>,
    excerpt_digest: Option<&'a str>,
}

impl<'a> From<&'a EvidenceLocation> for LocationIdentity<'a> {
    fn from(location: &'a EvidenceLocation) -> Self {
        Self {
            artifact_id: location.artifact_id.as_str(),
            section_path: location.section_path.as_str(),
            line_start: location.line_start,
            line_end: location.line_end,
            byte_start: location.byte_start,
            byte_end: location.byte_end,
            excerpt_digest: location.excerpt_digest.as_deref(),
        }
    }
}

/// Validate strategy audit observations and build a deterministic [`StrategyAuditReport`].
///
/// Enforces fail-closed validation on identifiers, text fields, evidence location
/// ranges and digests, status-specific evidence location rules, and the invariant
/// that [`StrategyAuditReport::poor_reporting_inferred_from_inaccessibility`] is
/// always `false`.
pub fn evaluate_strategy_audit(
    report_id: &str,
    observations: &[StrategyAuditObservation],
) -> Result<StrategyAuditReport, ValidationError> {
    validate_non_blank_text(report_id, "report_id")?;

    let mut seen_ids = BTreeSet::new();
    for entry in observations {
        validate_observation(report_id, entry, &mut seen_ids)?;
    }

    let mut sorted_observations = observations.to_vec();
    sorted_observations.sort_by(|left, right| left.observation_id.cmp(&right.observation_id));

    let mut present_count = 0_usize;
    let mut missing_count = 0_usize;
    let mut ambiguous_count = 0_usize;
    let mut contradictory_count = 0_usize;
    let mut inaccessible_count = 0_usize;
    let mut press_elements_assessed = BTreeSet::new();
    let mut prisma_s_items_assessed = BTreeSet::new();

    for entry in &sorted_observations {
        match entry.status {
            AuditItemStatus::Present => present_count += 1,
            AuditItemStatus::Missing => missing_count += 1,
            AuditItemStatus::Ambiguous => ambiguous_count += 1,
            AuditItemStatus::Contradictory => contradictory_count += 1,
            AuditItemStatus::Inaccessible => inaccessible_count += 1,
        }
        if let Some(element) = entry.press_element {
            press_elements_assessed.insert(element);
        }
        if let Some(item) = entry.prisma_s_item {
            prisma_s_items_assessed.insert(item);
        }
    }

    let reconstructable_without_undocumented_assumptions = !sorted_observations.is_empty()
        && missing_count == 0
        && ambiguous_count == 0
        && contradictory_count == 0
        && inaccessible_count == 0;

    Ok(StrategyAuditReport {
        report_id: report_id.to_owned(),
        total_observations: sorted_observations.len(),
        present_count,
        missing_count,
        ambiguous_count,
        contradictory_count,
        inaccessible_count,
        press_elements_assessed,
        prisma_s_items_assessed,
        reconstructable_without_undocumented_assumptions,
        poor_reporting_inferred_from_inaccessibility: false,
        observations: sorted_observations,
    })
}

fn validate_non_blank_text(value: &str, field: &str) -> Result<(), ValidationError> {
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

fn validate_excerpt_digest(digest: &str) -> Result<(), ValidationError> {
    validate_non_blank_text(digest, "location.excerpt_digest")?;
    let hex_part = digest
        .strip_prefix("blake3:")
        .or_else(|| digest.strip_prefix("sha256:"))
        .unwrap_or(digest);
    if hex_part.len() != 64
        || !hex_part
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ValidationError::Invariant(
            "location.excerpt_digest must be 64 lowercase hexadecimal characters with optional `blake3:` or `sha256:` prefix"
                .to_owned(),
        ));
    }
    Ok(())
}

fn validate_location(location: &EvidenceLocation) -> Result<(), ValidationError> {
    validate_non_blank_text(&location.artifact_id, "location.artifact_id")?;
    validate_non_blank_text(&location.section_path, "location.section_path")?;

    if location.line_start == Some(0) {
        return Err(ValidationError::Invariant(
            "location.line_start must be >= 1".to_owned(),
        ));
    }
    if location.line_end == Some(0) {
        return Err(ValidationError::Invariant(
            "location.line_end must be >= 1".to_owned(),
        ));
    }
    if let (Some(start), Some(end)) = (location.line_start, location.line_end)
        && start > end
    {
        return Err(ValidationError::Invariant(format!(
            "location line range must satisfy line_start <= line_end ({start} > {end})"
        )));
    }
    if let (Some(start), Some(end)) = (location.byte_start, location.byte_end)
        && start >= end
    {
        return Err(ValidationError::Invariant(format!(
            "location byte range must satisfy byte_start < byte_end ({start} >= {end})"
        )));
    }
    if let Some(digest) = &location.excerpt_digest {
        validate_excerpt_digest(digest)?;
    }

    Ok(())
}

fn validate_observation<'a>(
    expected_report_id: &str,
    observation: &'a StrategyAuditObservation,
    seen_ids: &mut BTreeSet<&'a str>,
) -> Result<(), ValidationError> {
    validate_non_blank_text(&observation.observation_id, "observation.observation_id")?;
    validate_non_blank_text(&observation.report_id, "observation.report_id")?;
    if observation.report_id != expected_report_id {
        return Err(ValidationError::Invariant(format!(
            "observation `{}` report_id `{}` does not match expected `{expected_report_id}`",
            observation.observation_id, observation.report_id
        )));
    }
    if !seen_ids.insert(observation.observation_id.as_str()) {
        return Err(ValidationError::Invariant(format!(
            "duplicate strategy audit observation_id `{}`",
            observation.observation_id
        )));
    }

    validate_non_blank_text(&observation.source_label, "observation.source_label")?;
    validate_non_blank_text(&observation.rationale, "observation.rationale")?;
    if let Some(note) = &observation.access_limitation_note {
        validate_non_blank_text(note, "observation.access_limitation_note")?;
    }

    if observation.press_element.is_none() && observation.prisma_s_item.is_none() {
        return Err(ValidationError::Invariant(format!(
            "observation `{}` must specify at least one of press_element or prisma_s_item",
            observation.observation_id
        )));
    }

    for location in &observation.locations {
        validate_location(location)?;
    }

    match observation.status {
        AuditItemStatus::Present | AuditItemStatus::Ambiguous => {
            if observation.locations.is_empty() {
                return Err(ValidationError::Invariant(format!(
                    "observation `{}` with status `{:?}` requires at least one evidence location",
                    observation.observation_id, observation.status
                )));
            }
        }
        AuditItemStatus::Contradictory => {
            let distinct_locations: BTreeSet<LocationIdentity<'_>> = observation
                .locations
                .iter()
                .map(LocationIdentity::from)
                .collect();
            if distinct_locations.len() < 2 {
                return Err(ValidationError::Invariant(format!(
                    "observation `{}` with contradictory status requires at least two distinct evidence locations",
                    observation.observation_id
                )));
            }
        }
        AuditItemStatus::Inaccessible => {
            if observation.access_limitation_note.is_none() {
                return Err(ValidationError::Invariant(format!(
                    "observation `{}` with inaccessible status requires a non-blank access_limitation_note",
                    observation.observation_id
                )));
            }
        }
        AuditItemStatus::Missing => {}
    }

    Ok(())
}
