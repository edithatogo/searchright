//! Post-publication integrity notices (corrections, withdrawals, retractions,
//! and expressions of concern) propagated without mutating historical downstream
//! screening or synthesis conclusions.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::ContractError;
use serde::{Deserialize, Serialize};

use crate::LivingError;

/// Classification of a post-publication integrity notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrityNoticeKind {
    /// Published correction or erratum that updates metadata without invalidating the study.
    Correction,
    /// Explicit withdrawal of a preprint or record from circulation.
    Withdrawal,
    /// Formal retraction of a published record.
    Retraction,
    /// Editorial expression of concern regarding record integrity.
    ExpressionOfConcern,
}

/// Authoritative post-publication integrity notice targeting one or more records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrityNotice {
    /// Unique identifier for this integrity notice.
    pub notice_id: String,
    /// Classification of the integrity notice.
    pub kind: IntegrityNoticeKind,
    /// Target `record_id` values directly named by this notice.
    pub target_record_ids: Vec<String>,
    /// Target DOIs named by this notice (normalized before matching).
    pub target_dois: Vec<String>,
    /// Target PMIDs named by this notice (trimmed before matching).
    pub target_pmids: Vec<String>,
    /// Timestamp when the integrity notice was issued.
    pub issued_at: String,
    /// Issuing authority or publisher identifier.
    pub source_authority: String,
    /// Identifier of the source observation event that recorded this notice.
    pub source_observation_id: String,
    /// Human-auditable summary of the integrity notice.
    pub summary: String,
    /// Whether human adjudication is required before any downstream update.
    pub requires_human_adjudication: bool,
}

/// Immutable snapshot of a record's historical screening and synthesis conclusion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordConclusionSnapshot {
    /// Stable bibliographic record identifier.
    pub record_id: String,
    /// Optional DOI associated with the record.
    pub doi: Option<String>,
    /// Optional PubMed identifier associated with the record.
    pub pmid: Option<String>,
    /// Optional study identifier linking multi-report records to a common study.
    pub study_id: Option<String>,
    /// Historical screening status recorded prior to notice propagation.
    pub screening_status: String,
    /// Historical synthesis status recorded prior to notice propagation.
    pub synthesis_status: String,
    /// Content-addressed digest (`64` lowercase hex, optionally prefixed with `blake3:` or `sha256:`).
    pub conclusion_digest: String,
}

/// One propagated integrity-notice record attached to an affected snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropagatedNoticeRecord {
    /// Identifier of the propagated integrity notice.
    pub notice_id: String,
    /// Classification of the propagated integrity notice.
    pub kind: IntegrityNoticeKind,
    /// Identifier of the affected record.
    pub affected_record_id: String,
    /// Study identifier associated with the affected record, if linked to a study.
    pub affected_study_id: Option<String>,
    /// Deterministic match mechanism (`"record_id"`, `"doi"`, `"pmid"`, or `"study_link"`).
    pub matched_by: String,
    /// Verbatim historical conclusion digest preserved from the input snapshot.
    pub historical_conclusion_digest: String,
    /// Whether human adjudication is required for this propagated notice.
    pub requires_human_adjudication: bool,
    /// Always `false`; propagating a notice never mutates downstream conclusions.
    pub downstream_conclusion_mutated: bool,
}

/// Deterministic report summarizing integrity-notice propagation across a snapshot set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticePropagationReport {
    /// Total number of integrity notices evaluated.
    pub total_notices: usize,
    /// Canonically sorted and deduplicated propagated notice records.
    pub propagated_records: Vec<PropagatedNoticeRecord>,
    /// Sorted set of all record identifiers affected by at least one notice.
    pub affected_record_ids: BTreeSet<String>,
    /// Sorted set of all study identifiers affected by at least one notice.
    pub affected_study_ids: BTreeSet<String>,
    /// Sorted set of all snapshot record identifiers unaffected by any notice.
    pub unaffected_record_ids: BTreeSet<String>,
    /// Always `false`; propagating notices never mutates any downstream conclusion.
    pub downstream_conclusions_mutated: bool,
    /// Deterministic `blake3:<hex64>` digest over the canonicalized report payload.
    pub report_digest: String,
}

struct ValidatedSnapshot<'a> {
    raw: &'a RecordConclusionSnapshot,
    normalized_doi: Option<String>,
    normalized_pmid: Option<String>,
}

struct ValidatedNotice<'a> {
    raw: &'a IntegrityNotice,
    target_record_ids: BTreeSet<&'a str>,
    target_dois: BTreeSet<String>,
    target_pmids: BTreeSet<String>,
}

#[derive(Serialize)]
struct CanonicalReportDigestInput<'a> {
    total_notices: usize,
    propagated_records: &'a [PropagatedNoticeRecord],
    affected_record_ids: &'a BTreeSet<String>,
    affected_study_ids: &'a BTreeSet<String>,
    unaffected_record_ids: &'a BTreeSet<String>,
    downstream_conclusions_mutated: bool,
}

/// Validate snapshots and integrity notices fail-closed and propagate matching
/// notices (including sibling reports sharing an affected `study_id`) without
/// mutating any historical downstream conclusion.
pub fn propagate_integrity_notices(
    snapshots: &[RecordConclusionSnapshot],
    notices: &[IntegrityNotice],
) -> Result<NoticePropagationReport, LivingError> {
    let mut snapshots_by_id: BTreeMap<String, ValidatedSnapshot<'_>> = BTreeMap::new();
    for snapshot in snapshots {
        validate_non_blank_no_control("snapshot.record_id", &snapshot.record_id)?;
        validate_non_blank_no_control("snapshot.screening_status", &snapshot.screening_status)?;
        validate_non_blank_no_control("snapshot.synthesis_status", &snapshot.synthesis_status)?;
        validate_conclusion_digest(&snapshot.conclusion_digest)?;

        let normalized_doi = snapshot
            .doi
            .as_deref()
            .map(|value| normalize_doi("snapshot.doi", value))
            .transpose()?;
        let normalized_pmid = snapshot
            .pmid
            .as_deref()
            .map(|value| normalize_pmid("snapshot.pmid", value))
            .transpose()?;
        if let Some(study_id) = snapshot.study_id.as_deref() {
            validate_non_blank_no_control("snapshot.study_id", study_id)?;
        }

        if snapshots_by_id
            .insert(
                snapshot.record_id.clone(),
                ValidatedSnapshot {
                    raw: snapshot,
                    normalized_doi,
                    normalized_pmid,
                },
            )
            .is_some()
        {
            return Err(LivingError::DuplicateRecord(snapshot.record_id.clone()));
        }
    }

    let mut notices_by_id: BTreeMap<String, ValidatedNotice<'_>> = BTreeMap::new();
    for notice in notices {
        validate_non_blank_no_control("notice.notice_id", &notice.notice_id)?;
        validate_non_blank_no_control("notice.issued_at", &notice.issued_at)?;
        validate_non_blank_no_control("notice.source_authority", &notice.source_authority)?;
        validate_non_blank_no_control(
            "notice.source_observation_id",
            &notice.source_observation_id,
        )?;
        validate_non_blank_no_control("notice.summary", &notice.summary)?;

        match notice.kind {
            IntegrityNoticeKind::Retraction
            | IntegrityNoticeKind::Withdrawal
            | IntegrityNoticeKind::ExpressionOfConcern => {
                if !notice.requires_human_adjudication {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "integrity notice `{}` of kind `{:?}` must require human adjudication",
                        notice.notice_id, notice.kind
                    ))));
                }
            }
            IntegrityNoticeKind::Correction => {}
        }

        if notice.target_record_ids.is_empty()
            && notice.target_dois.is_empty()
            && notice.target_pmids.is_empty()
        {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "integrity notice `{}` must specify at least one target",
                notice.notice_id
            ))));
        }

        let mut target_record_ids = BTreeSet::new();
        for entry in &notice.target_record_ids {
            validate_non_blank_no_control("notice.target_record_ids", entry)?;
            target_record_ids.insert(entry.as_str());
        }

        let mut target_dois = BTreeSet::new();
        for entry in &notice.target_dois {
            target_dois.insert(normalize_doi("notice.target_dois", entry)?);
        }

        let mut target_pmids = BTreeSet::new();
        for entry in &notice.target_pmids {
            target_pmids.insert(normalize_pmid("notice.target_pmids", entry)?);
        }

        if notices_by_id
            .insert(
                notice.notice_id.clone(),
                ValidatedNotice {
                    raw: notice,
                    target_record_ids,
                    target_dois,
                    target_pmids,
                },
            )
            .is_some()
        {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "duplicate notice_id `{}`",
                notice.notice_id
            ))));
        }
    }

    let mut propagated_records = Vec::new();
    let mut affected_record_ids = BTreeSet::new();
    let mut affected_study_ids = BTreeSet::new();

    for (notice_id, notice) in &notices_by_id {
        let mut direct_matches: BTreeMap<&str, &'static str> = BTreeMap::new();
        let mut matched_study_ids: BTreeSet<&str> = BTreeSet::new();

        for (record_id, snapshot) in &snapshots_by_id {
            let direct_match = if notice.target_record_ids.contains(record_id.as_str()) {
                Some("record_id")
            } else if snapshot
                .normalized_doi
                .as_ref()
                .is_some_and(|doi| notice.target_dois.contains(doi))
            {
                Some("doi")
            } else if snapshot
                .normalized_pmid
                .as_ref()
                .is_some_and(|pmid| notice.target_pmids.contains(pmid))
            {
                Some("pmid")
            } else {
                None
            };

            if let Some(matched_by) = direct_match {
                direct_matches.insert(record_id.as_str(), matched_by);
                if let Some(study_id) = snapshot.raw.study_id.as_deref() {
                    matched_study_ids.insert(study_id);
                }
            }
        }

        for (record_id, snapshot) in &snapshots_by_id {
            let resolved_match = if let Some(direct) = direct_matches.get(record_id.as_str()) {
                Some(*direct)
            } else if snapshot
                .raw
                .study_id
                .as_deref()
                .is_some_and(|study_id| matched_study_ids.contains(study_id))
            {
                Some("study_link")
            } else {
                None
            };

            if let Some(matched_by) = resolved_match {
                propagated_records.push(PropagatedNoticeRecord {
                    notice_id: notice_id.clone(),
                    kind: notice.raw.kind.clone(),
                    affected_record_id: record_id.clone(),
                    affected_study_id: snapshot.raw.study_id.clone(),
                    matched_by: matched_by.to_owned(),
                    historical_conclusion_digest: snapshot.raw.conclusion_digest.clone(),
                    requires_human_adjudication: notice.raw.requires_human_adjudication,
                    downstream_conclusion_mutated: false,
                });
                affected_record_ids.insert(record_id.clone());
                if let Some(study_id) = snapshot.raw.study_id.as_ref() {
                    affected_study_ids.insert(study_id.clone());
                }
            }
        }
    }

    propagated_records.sort_by(|left, right| {
        left.notice_id
            .cmp(&right.notice_id)
            .then_with(|| left.affected_record_id.cmp(&right.affected_record_id))
    });

    let untouched_record_ids: BTreeSet<String> = snapshots_by_id
        .keys()
        .filter(|record_id| !affected_record_ids.contains(*record_id))
        .cloned()
        .collect();

    let total_notices = notices.len();
    let downstream_conclusions_mutated = false;

    let digest_input = CanonicalReportDigestInput {
        total_notices,
        propagated_records: &propagated_records,
        affected_record_ids: &affected_record_ids,
        affected_study_ids: &affected_study_ids,
        unaffected_record_ids: &untouched_record_ids,
        downstream_conclusions_mutated,
    };
    let canonical_bytes = serde_json::to_vec(&digest_input)?;
    let report_digest = format!("blake3:{}", blake3::hash(&canonical_bytes).to_hex());

    Ok(NoticePropagationReport {
        total_notices,
        propagated_records,
        affected_record_ids,
        affected_study_ids,
        unaffected_record_ids: untouched_record_ids,
        downstream_conclusions_mutated,
        report_digest,
    })
}

fn validate_non_blank_no_control(field: &str, value: &str) -> Result<(), LivingError> {
    if value.trim().is_empty() {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "`{field}` must not be blank"
        ))));
    }
    if value.chars().any(char::is_control) {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "`{field}` must not contain control characters"
        ))));
    }
    Ok(())
}

fn validate_conclusion_digest(digest: &str) -> Result<(), LivingError> {
    validate_non_blank_no_control("snapshot.conclusion_digest", digest)?;
    let hex_part = digest
        .strip_prefix("blake3:")
        .or_else(|| digest.strip_prefix("sha256:"))
        .unwrap_or(digest);
    if !is_lowercase_hex_64(hex_part) {
        return Err(LivingError::Contract(ContractError::Invariant(
            "`snapshot.conclusion_digest` must be 64 lowercase hexadecimal characters (optionally prefixed with `blake3:` or `sha256:`)"
                .to_owned(),
        )));
    }
    Ok(())
}

fn is_lowercase_hex_64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn normalize_doi(field: &str, raw: &str) -> Result<String, LivingError> {
    validate_non_blank_no_control(field, raw)?;
    let lowered = raw.trim().to_ascii_lowercase();
    let stripped = lowered
        .strip_prefix("https://doi.org/")
        .or_else(|| lowered.strip_prefix("http://doi.org/"))
        .or_else(|| lowered.strip_prefix("doi:"))
        .unwrap_or(lowered.as_str())
        .trim();
    if stripped.is_empty() {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "`{field}` must contain a non-empty DOI"
        ))));
    }
    Ok(stripped.to_owned())
}

fn normalize_pmid(field: &str, raw: &str) -> Result<String, LivingError> {
    validate_non_blank_no_control(field, raw)?;
    Ok(raw.trim().to_owned())
}
