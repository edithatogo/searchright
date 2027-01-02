//! Non-canonical `Covidence` and `Rayyan` screening-decision CSV importers.
//!
//! Imports exported screening decisions from `Covidence` and `Rayyan`, matches
//! rows deterministically back to canonical `CSL-JSON` records, rejects
//! conflicting verdicts for the same record, and emits PRISMA 2020
//! exclusion-reason tallies. Imported decisions never overwrite canonical
//! screening authority (`canonical_write_permitted = false`,
//! `human_confirmation_required = true`).

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use searchright_contracts::CslCorpusSidecars;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::csl_corpus::{CslBibliography, verify_csl_corpus_sidecars};

use super::{ConsumerInteropError, payload_blake3_digest, u64_len};

/// External systematic-review screening tool producing the decision export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExternalScreeningTool {
    /// `Covidence` screening export (`CSV`).
    Covidence,
    /// `Rayyan` screening export (`CSV`).
    Rayyan,
}

/// Normalized screening verdict parsed from an external tool export.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScreeningVerdict {
    /// Record marked for inclusion.
    Included,
    /// Record marked for exclusion.
    Excluded,
    /// Record marked as undecided / maybe.
    Maybe,
    /// Multiple reviewers disagreed; requires human resolution.
    Conflict,
    /// Record has no recorded screening verdict.
    Unlabeled,
}

/// Parsed screening decision row linked (when possible) to a canonical `CSL` record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExternalScreeningRow {
    /// Matched canonical `CSL-JSON` identifier, if resolved.
    pub csl_id: Option<String>,
    /// External tool record identifier (`Covidence #`, `key`, `record_id`, etc.).
    pub external_id: Option<String>,
    /// Raw or normalized DOI supplied by the external export.
    pub doi: Option<String>,
    /// Title supplied by the external export.
    pub title: Option<String>,
    /// Normalized screening verdict.
    pub verdict: ScreeningVerdict,
    /// Exclusion reason supplied for excluded records, if present.
    pub exclusion_reason: Option<String>,
    /// Tags or labels associated with the row.
    pub labels: Vec<String>,
    /// Raw reviewer notes column text, if present.
    pub notes: Option<String>,
    /// Raw status or inclusion token before normalization.
    pub raw_status: String,
}

/// Non-canonical report emitted when importing external screening decisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExternalScreeningImportReport {
    /// Source screening tool.
    pub tool: ExternalScreeningTool,
    /// Verified corpus identifier.
    pub corpus_id: String,
    /// Verified bibliography revision digest.
    pub bibliography_revision: String,
    /// Verified corpus bundle revision digest.
    pub corpus_revision: String,
    /// Always `false`: external imports never overwrite canonical screening state.
    pub canonical_write_permitted: bool,
    /// Always `true`: imported decisions require human confirmation.
    pub human_confirmation_required: bool,
    /// `BLAKE3` digest of the raw `CSV` input formatted as `blake3:<hex64>`.
    pub payload_digest: String,
    /// Total data rows read from the `CSV` export.
    pub total_rows: u64,
    /// Number of rows matched to a canonical `CSL-JSON` record.
    pub matched_csl_records: u64,
    /// Number of rows that could not be matched to any canonical `CSL-JSON` record.
    pub unmatched_rows: u64,
    /// Count of rows with verdict [`ScreeningVerdict::Included`].
    pub included_count: u64,
    /// Count of rows with verdict [`ScreeningVerdict::Excluded`].
    pub excluded_count: u64,
    /// Count of rows with verdict [`ScreeningVerdict::Maybe`].
    pub maybe_count: u64,
    /// Count of rows with verdict [`ScreeningVerdict::Conflict`].
    pub conflict_count: u64,
    /// Count of rows with verdict [`ScreeningVerdict::Unlabeled`].
    pub unlabeled_count: u64,
    /// Deterministic PRISMA 2020 exclusion-reason tallies for excluded rows.
    pub exclusion_reason_tallies: BTreeMap<String, u64>,
    /// Normalized imported screening rows in input order.
    pub rows: Vec<ExternalScreeningRow>,
}

/// Canonical lookup index built from a [`CslBibliography`].
struct BibIndex {
    ids: BTreeSet<String>,
    by_doi: BTreeMap<String, String>,
    by_title: BTreeMap<String, String>,
}

impl BibIndex {
    fn from_bibliography(bib: &CslBibliography) -> Self {
        let mut ids = BTreeSet::new();
        let mut by_doi = BTreeMap::new();
        let mut by_title = BTreeMap::new();

        for item in &bib.references {
            let Some(id) = item.get("id").and_then(Value::as_str).map(str::trim) else {
                continue;
            };
            if id.is_empty() {
                continue;
            }
            ids.insert(id.to_owned());

            if let Some(doi) = item.get("DOI").and_then(Value::as_str) {
                let normalized = normalize_doi(doi);
                if !normalized.is_empty() {
                    by_doi.entry(normalized).or_insert_with(|| id.to_owned());
                }
            }
            if let Some(title) = item.get("title").and_then(Value::as_str) {
                let normalized = normalize_title(title);
                if !normalized.is_empty() {
                    by_title.entry(normalized).or_insert_with(|| id.to_owned());
                }
            }
        }

        Self {
            ids,
            by_doi,
            by_title,
        }
    }

    fn resolve(
        &self,
        external_id: Option<&str>,
        doi: Option<&str>,
        title: Option<&str>,
    ) -> Option<String> {
        if let Some(id) = external_id.map(str::trim).filter(|id| !id.is_empty())
            && self.ids.contains(id)
        {
            return Some(id.to_owned());
        }
        if let Some(raw_doi) = doi {
            let normalized = normalize_doi(raw_doi);
            if !normalized.is_empty()
                && let Some(id) = self.by_doi.get(&normalized)
            {
                return Some(id.clone());
            }
        }
        if let Some(raw_title) = title {
            let normalized = normalize_title(raw_title);
            if !normalized.is_empty()
                && let Some(id) = self.by_title.get(&normalized)
            {
                return Some(id.clone());
            }
        }
        None
    }
}

/// Column indices resolved from a `CSV` header row.
#[derive(Default)]
struct ResolvedColumns {
    csl_id: Option<usize>,
    external_id: Option<usize>,
    doi: Option<usize>,
    title: Option<usize>,
    status: Option<usize>,
    exclusion_reason: Option<usize>,
    labels: Option<usize>,
    notes: Option<usize>,
}

/// Import a `Covidence` screening-decision `CSV` export as a non-canonical report.
pub fn import_covidence_decisions_csv(
    csv_input: &str,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
) -> Result<ExternalScreeningImportReport, ConsumerInteropError> {
    import_external_screening_csv(ExternalScreeningTool::Covidence, csv_input, bib, sidecars)
}

/// Import a `Rayyan` screening-decision `CSV` export as a non-canonical report.
pub fn import_rayyan_decisions_csv(
    csv_input: &str,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
) -> Result<ExternalScreeningImportReport, ConsumerInteropError> {
    import_external_screening_csv(ExternalScreeningTool::Rayyan, csv_input, bib, sidecars)
}

fn import_external_screening_csv(
    tool: ExternalScreeningTool,
    csv_input: &str,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
) -> Result<ExternalScreeningImportReport, ConsumerInteropError> {
    let bundle = verify_csl_corpus_sidecars(bib, sidecars)?;
    let index = BibIndex::from_bibliography(bib);

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(csv_input.as_bytes());
    let headers = reader.headers()?;
    if headers.is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "external screening CSV header is missing",
        ));
    }
    let cols = resolve_columns(tool, headers);

    let mut rows = Vec::new();
    let mut seen_verdicts: BTreeMap<String, ScreeningVerdict> = BTreeMap::new();
    let mut matched_csl_records = 0_usize;
    let mut unmatched_rows = 0_usize;
    let mut included_count = 0_usize;
    let mut excluded_count = 0_usize;
    let mut maybe_count = 0_usize;
    let mut conflict_count = 0_usize;
    let mut unlabeled_count = 0_usize;
    let mut exclusion_reason_tallies: BTreeMap<String, u64> = BTreeMap::new();

    for record in reader.records() {
        let row = record?;
        let csl_id_col = get_trimmed(&row, cols.csl_id);
        let external_id = get_trimmed(&row, cols.external_id);
        let doi = get_trimmed(&row, cols.doi);
        let title = get_trimmed(&row, cols.title);
        let explicit_status = get_trimmed(&row, cols.status);
        let explicit_reason = get_trimmed(&row, cols.exclusion_reason);
        let explicit_labels = get_trimmed(&row, cols.labels);
        let notes = get_trimmed(&row, cols.notes);

        let (verdict, raw_status, exclusion_reason, labels) = match tool {
            ExternalScreeningTool::Covidence => {
                let raw = explicit_status.unwrap_or_default();
                let verdict = parse_status_token(&raw)?;
                let labels = explicit_labels
                    .as_deref()
                    .map(split_multi_value)
                    .unwrap_or_default();
                (verdict, raw, explicit_reason, labels)
            }
            ExternalScreeningTool::Rayyan => parse_rayyan_row(
                explicit_status,
                explicit_reason,
                explicit_labels,
                notes.as_deref(),
            )?,
        };

        let resolved_id = index.resolve(
            csl_id_col.as_deref().or(external_id.as_deref()),
            doi.as_deref(),
            title.as_deref(),
        );
        if let Some(ref csl_id) = resolved_id {
            if let Some(&prior) = seen_verdicts.get(csl_id)
                && prior != verdict
            {
                return Err(ConsumerInteropError::ConflictingConsumerLabel);
            }
            seen_verdicts.insert(csl_id.clone(), verdict);
            matched_csl_records = matched_csl_records.saturating_add(1);
        } else {
            unmatched_rows = unmatched_rows.saturating_add(1);
        }

        match verdict {
            ScreeningVerdict::Included => {
                included_count = included_count.saturating_add(1);
            }
            ScreeningVerdict::Excluded => {
                excluded_count = excluded_count.saturating_add(1);
                let reason_key = exclusion_reason
                    .as_deref()
                    .map(str::trim)
                    .filter(|r| !r.is_empty())
                    .unwrap_or("Unspecified")
                    .to_owned();
                let entry = exclusion_reason_tallies.entry(reason_key).or_insert(0);
                *entry = entry.saturating_add(1);
            }
            ScreeningVerdict::Maybe => {
                maybe_count = maybe_count.saturating_add(1);
            }
            ScreeningVerdict::Conflict => {
                conflict_count = conflict_count.saturating_add(1);
            }
            ScreeningVerdict::Unlabeled => {
                unlabeled_count = unlabeled_count.saturating_add(1);
            }
        }

        rows.push(ExternalScreeningRow {
            csl_id: resolved_id,
            external_id: external_id.or(csl_id_col),
            doi,
            title,
            verdict,
            exclusion_reason,
            labels,
            notes,
            raw_status,
        });
    }

    Ok(ExternalScreeningImportReport {
        tool,
        corpus_id: bundle.corpus_id,
        bibliography_revision: bundle.bibliography_revision,
        corpus_revision: bundle.corpus_revision,
        canonical_write_permitted: false,
        human_confirmation_required: true,
        payload_digest: payload_blake3_digest(csv_input),
        total_rows: u64_len(rows.len()),
        matched_csl_records: u64_len(matched_csl_records),
        unmatched_rows: u64_len(unmatched_rows),
        included_count: u64_len(included_count),
        excluded_count: u64_len(excluded_count),
        maybe_count: u64_len(maybe_count),
        conflict_count: u64_len(conflict_count),
        unlabeled_count: u64_len(unlabeled_count),
        exclusion_reason_tallies,
        rows,
    })
}

fn resolve_columns(tool: ExternalScreeningTool, headers: &csv::StringRecord) -> ResolvedColumns {
    let mut cols = ResolvedColumns::default();
    for (idx, header) in headers.iter().enumerate() {
        let name = header.trim().to_ascii_lowercase();
        match (tool, name.as_str()) {
            (_, "csl_id") if cols.csl_id.is_none() => cols.csl_id = Some(idx),
            (ExternalScreeningTool::Covidence, "covidence #" | "covidence_id" | "record_id")
            | (ExternalScreeningTool::Rayyan, "key" | "record_id")
                if cols.external_id.is_none() =>
            {
                cols.external_id = Some(idx);
            }
            (_, "doi") if cols.doi.is_none() => cols.doi = Some(idx),
            (_, "title") if cols.title.is_none() => cols.title = Some(idx),
            (
                ExternalScreeningTool::Covidence,
                "status" | "decision" | "screening decision" | "include",
            )
            | (ExternalScreeningTool::Rayyan, "decision" | "status" | "inclusion")
                if cols.status.is_none() =>
            {
                cols.status = Some(idx);
            }
            (
                ExternalScreeningTool::Covidence,
                "exclusion reason" | "reason for exclusion" | "exclusion reasons",
            )
            | (
                ExternalScreeningTool::Rayyan,
                "exclusion_reasons" | "exclusion reason" | "exclusion reasons",
            ) if cols.exclusion_reason.is_none() => {
                cols.exclusion_reason = Some(idx);
            }
            (_, "tags" | "labels") if cols.labels.is_none() => cols.labels = Some(idx),
            (_, "notes") if cols.notes.is_none() => cols.notes = Some(idx),
            _ => {}
        }
    }
    cols
}

fn parse_rayyan_row(
    explicit_status: Option<String>,
    explicit_reason: Option<String>,
    explicit_labels: Option<String>,
    notes: Option<&str>,
) -> Result<(ScreeningVerdict, String, Option<String>, Vec<String>), ConsumerInteropError> {
    let rayyan_inclusion = notes.and_then(|text| extract_rayyan_field(text, "RAYYAN-INCLUSION:"));
    let rayyan_reasons =
        notes.and_then(|text| extract_rayyan_field(text, "RAYYAN-EXCLUSION-REASONS:"));
    let rayyan_labels = notes.and_then(|text| extract_rayyan_field(text, "RAYYAN-LABELS:"));

    let (verdict, raw_status) = if let Some(raw_inc) = rayyan_inclusion {
        (parse_rayyan_inclusion(&raw_inc)?, raw_inc)
    } else if let Some(status) = explicit_status {
        let verdict = parse_status_token(&status)?;
        (verdict, status)
    } else {
        (ScreeningVerdict::Unlabeled, String::new())
    };

    let exclusion_reason = explicit_reason
        .filter(|value| !value.is_empty())
        .or_else(|| rayyan_reasons.map(|value| value.trim().to_owned()))
        .filter(|value| !value.is_empty());

    let labels = explicit_labels
        .as_deref()
        .map(split_multi_value)
        .filter(|values| !values.is_empty())
        .or_else(|| rayyan_labels.as_deref().map(split_multi_value))
        .unwrap_or_default();

    Ok((verdict, raw_status, exclusion_reason, labels))
}

fn extract_rayyan_field(notes: &str, prefix: &str) -> Option<String> {
    let start = notes.find(prefix)?;
    let rest = notes.get(start.saturating_add(prefix.len())..)?;
    let trimmed = rest.trim_start();
    let end = trimmed.find('|').unwrap_or(trimmed.len());
    let value = trimmed
        .get(..end)
        .unwrap_or_default()
        .lines()
        .next()
        .unwrap_or_default()
        .trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_rayyan_inclusion(raw: &str) -> Result<ScreeningVerdict, ConsumerInteropError> {
    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}');
    if inner.trim().is_empty() {
        return Ok(ScreeningVerdict::Unlabeled);
    }

    let mut verdicts = BTreeSet::new();
    for entry in inner.split(',') {
        let Some((_, rhs)) = entry.split_once("=>") else {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "malformed RAYYAN-INCLUSION entry",
            ));
        };
        let token = rhs.trim().trim_matches('"').trim_matches('\'');
        verdicts.insert(parse_status_token(token)?);
    }

    if verdicts.is_empty() {
        Ok(ScreeningVerdict::Unlabeled)
    } else if verdicts.len() == 1 {
        Ok(verdicts
            .into_iter()
            .next()
            .unwrap_or(ScreeningVerdict::Unlabeled))
    } else {
        Ok(ScreeningVerdict::Conflict)
    }
}

fn parse_status_token(raw: &str) -> Result<ScreeningVerdict, ConsumerInteropError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "include" | "included" | "yes" | "1" => Ok(ScreeningVerdict::Included),
        "exclude" | "excluded" | "no" | "0" => Ok(ScreeningVerdict::Excluded),
        "maybe" | "unclear" | "undecided" => Ok(ScreeningVerdict::Maybe),
        "conflict" => Ok(ScreeningVerdict::Conflict),
        "" | "unlabeled" | "null" => Ok(ScreeningVerdict::Unlabeled),
        _ => Err(ConsumerInteropError::MalformedConsumerInput(
            "invalid external screening decision token",
        )),
    }
}

fn get_trimmed(row: &csv::StringRecord, col: Option<usize>) -> Option<String> {
    col.and_then(|idx| row.get(idx))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn split_multi_value(raw: &str) -> Vec<String> {
    raw.split([';', ',', '|'])
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

fn normalize_doi(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("https://doi.org/")
        .or_else(|| lower.strip_prefix("http://doi.org/"))
        .or_else(|| lower.strip_prefix("https://dx.doi.org/"))
        .or_else(|| lower.strip_prefix("http://dx.doi.org/"))
        .or_else(|| lower.strip_prefix("doi:"))
        .unwrap_or(&lower);
    stripped.trim().to_owned()
}

fn normalize_title(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}
