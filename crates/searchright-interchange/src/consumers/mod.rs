//! Downstream consumer projections and non-canonical return verification for CSL corpora.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{
    ConsumerCrosswalkRow, ConsumerProjectionReport, ContractError, CslConsumerReturnEvent,
    CslCorpusSidecars, RightsRedistributionStatus, Validate,
};
use serde_json::Value;

use crate::csl_corpus::{
    CslBibliography, CslCorpusBundleRevision, CslCorpusError, verify_csl_corpus_sidecars,
};

/// `ASReview` active-learning screening projection and return verification.
pub mod asreview;
/// `bibliometrix` and `VOSviewer` bibliometric network projections.
pub mod bibliometrics;
/// Consumer-neutral versioned CSL-JSON, sidecar, rights and identity handoff manifest.
pub mod generic;
/// `PyBibX` bibliometric analysis projection.
pub mod pybibx;
/// Bounded streaming producer for the `org.scholarly.stream` (`1.0.0-design.2`) contract.
pub mod scholarly_stream;
/// Non-canonical `Covidence` and `Rayyan` screening-decision `CSV` importers.
pub mod screening_tools;
/// Optional neutral `tobac` and `voiage` downstream analytics handoff adapter.
pub mod tobac_voiage;

const KNOWN_CSL_KEYS: [&str; 10] = [
    "id",
    "type",
    "title",
    "abstract",
    "author",
    "issued",
    "container-title",
    "DOI",
    "PMID",
    "URL",
];

/// Fail-closed policy governing downstream consumer corpus exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConsumerExportPolicy {
    /// Whether records with non-permitted rights classifications may be exported.
    pub allow_restricted: bool,
    /// Whether records lacking any rights sidecar entry may be exported.
    pub allow_unclassified_rights: bool,
}

/// Exported downstream consumer payload with its `BLAKE3` digest and projection report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerExportArtifact {
    /// Identifier of the serialized downstream format or profile.
    pub format: String,
    /// Serialized downstream consumer payload.
    pub payload: String,
    /// `BLAKE3` digest of `payload` formatted as `blake3:<hex64>`.
    pub payload_digest: String,
    /// Non-canonical projection report detailing crosswalk and field losses.
    pub report: ConsumerProjectionReport,
}

/// Redacted failure modes for downstream consumer export and return verification.
#[derive(Debug, thiserror::Error)]
pub enum ConsumerInteropError {
    /// Underlying CSL corpus canonicalization or sidecar verification failed.
    #[error(transparent)]
    Corpus(#[from] CslCorpusError),
    /// Canonical contract validation failed.
    #[error(transparent)]
    Contract(#[from] ContractError),
    /// JSON serialization or deserialization failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// CSV serialization or deserialization failed.
    #[error(transparent)]
    Csv(#[from] csv::Error),
    /// Export was denied because at least one record has restricted or non-permitted rights.
    #[error("consumer export denied: restricted or non-permitted record rights")]
    RestrictedRecord,
    /// Export was denied because at least one record lacks a rights classification.
    #[error("consumer export denied: record lacks rights classification")]
    MissingRightsClassification,
    /// Requested consumer export profile is not supported.
    #[error("unsupported consumer export profile: {0}")]
    UnsupportedProfile(&'static str),
    /// Corpus, bibliography, or bundle revision did not match the expected digest or identifier.
    #[error("consumer revision mismatch: expected {expected}, got {actual}")]
    RevisionMismatch {
        /// Expected revision digest or identifier.
        expected: String,
        /// Actual revision digest or identifier supplied by the consumer or crosswalk.
        actual: String,
    },
    /// Consumer crosswalk does not match the canonical bibliography or contains duplicate mappings.
    #[error("consumer crosswalk does not match canonical bibliography")]
    CrosswalkMismatch,
    /// Consumer return stream contained conflicting labels for the same record.
    #[error("conflicting consumer return labels for record")]
    ConflictingConsumerLabel,
    /// Consumer input payload or metadata was malformed.
    #[error("malformed consumer input: {0}")]
    MalformedConsumerInput(&'static str),
}

/// Normalized top-level fields extracted from a canonical `CSL-JSON` item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExtractedCslItem {
    /// Canonical CSL reference identifier.
    pub(crate) id: String,
    /// CSL item type string.
    pub(crate) csl_type: String,
    /// Optional title string.
    pub(crate) title: Option<String>,
    /// Optional abstract text.
    pub(crate) abstract_text: Option<String>,
    /// Rendered author names in corpus order.
    pub(crate) authors: Vec<String>,
    /// Optional publication year extracted from `issued.date-parts`.
    pub(crate) year: Option<i64>,
    /// Optional journal or container title.
    pub(crate) container_title: Option<String>,
    /// Optional DOI string.
    pub(crate) doi: Option<String>,
    /// Optional PMID string.
    pub(crate) pmid: Option<String>,
    /// Optional URL string.
    pub(crate) url: Option<String>,
    /// Sorted top-level CSL keys outside the core extracted field set.
    pub(crate) extra_fields: Vec<String>,
}

/// Verify CSL corpus sidecars and enforce `ConsumerExportPolicy` prior to projection.
pub(crate) fn preflight_corpus_export(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    policy: ConsumerExportPolicy,
) -> Result<CslCorpusBundleRevision, ConsumerInteropError> {
    let bundle = verify_csl_corpus_sidecars(bib, sidecars)?;

    let mut rights_by_id: BTreeMap<&str, Vec<RightsRedistributionStatus>> = BTreeMap::new();
    for entry in &sidecars.rights {
        rights_by_id
            .entry(entry.csl_id.as_str())
            .or_default()
            .push(entry.redistribution_status.clone());
    }

    for item in &bib.references {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            if !policy.allow_unclassified_rights {
                return Err(ConsumerInteropError::MissingRightsClassification);
            }
            continue;
        };
        if !rights_by_id.contains_key(id) && !policy.allow_unclassified_rights {
            return Err(ConsumerInteropError::MissingRightsClassification);
        }
    }

    for entry in &sidecars.rights {
        if entry.redistribution_status != RightsRedistributionStatus::Permitted
            && !policy.allow_restricted
        {
            return Err(ConsumerInteropError::RestrictedRecord);
        }
    }

    Ok(bundle)
}

fn extract_optional_str(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Extract core bibliographic fields and sorted extra top-level keys from a `CSL-JSON` item.
pub(crate) fn extract_csl_fields(item: &Value) -> ExtractedCslItem {
    let id = extract_optional_str(item, "id").unwrap_or_default();
    let csl_type = extract_optional_str(item, "type").unwrap_or_default();
    let title = extract_optional_str(item, "title");
    let abstract_text = extract_optional_str(item, "abstract");
    let container_title = extract_optional_str(item, "container-title");
    let doi = extract_optional_str(item, "DOI");
    let pmid = extract_optional_str(item, "PMID");
    let url = extract_optional_str(item, "URL");

    let authors = item
        .get("author")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |authors| {
            authors
                .iter()
                .filter_map(|author| {
                    let literal = author.get("literal").and_then(Value::as_str).unwrap_or("");
                    if !literal.is_empty() {
                        return Some(literal.to_owned());
                    }
                    let family = author.get("family").and_then(Value::as_str).unwrap_or("");
                    let given = author.get("given").and_then(Value::as_str).unwrap_or("");
                    let rendered = format!("{family}, {given}")
                        .trim_matches([',', ' '])
                        .to_owned();
                    (!rendered.is_empty()).then_some(rendered)
                })
                .collect()
        });

    let year = item
        .get("issued")
        .and_then(|issued| issued.get("date-parts"))
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .and_then(Value::as_i64);

    let mut extra_fields: Vec<String> = item.as_object().map_or_else(Vec::new, |obj| {
        obj.keys()
            .filter(|key| !KNOWN_CSL_KEYS.contains(&key.as_str()))
            .cloned()
            .collect()
    });
    extra_fields.sort();

    ExtractedCslItem {
        id,
        csl_type,
        title,
        abstract_text,
        authors,
        year,
        container_title,
        doi,
        pmid,
        url,
        extra_fields,
    }
}

/// Compute a `BLAKE3` digest formatted as `blake3:<hex64>` for a serialized payload.
pub(crate) fn payload_blake3_digest(payload: &str) -> String {
    format!("blake3:{}", blake3::hash(payload.as_bytes()).to_hex())
}

/// Convert a `usize` count into `u64`, saturating at `u64::MAX`.
pub(crate) fn u64_len(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// Verify a non-canonical `CslConsumerReturnEvent` against the canonical bibliography, sidecars, and crosswalk.
pub fn verify_consumer_return_event(
    event: &CslConsumerReturnEvent,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    crosswalk: &[ConsumerCrosswalkRow],
) -> Result<(), ConsumerInteropError> {
    event.validate()?;
    let bundle = verify_csl_corpus_sidecars(bib, sidecars)?;

    if event.corpus_id != bundle.corpus_id {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: bundle.corpus_id,
            actual: event.corpus_id.clone(),
        });
    }
    if event.bibliography_revision != bundle.bibliography_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: bundle.bibliography_revision,
            actual: event.bibliography_revision.clone(),
        });
    }
    if event.corpus_revision != bundle.corpus_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: bundle.corpus_revision,
            actual: event.corpus_revision.clone(),
        });
    }

    let mut seen_csl_ids = BTreeSet::new();
    let mut seen_consumer_ids = BTreeSet::new();
    for row in crosswalk {
        row.validate()?;
        if !seen_csl_ids.insert(row.csl_id.as_str())
            || !seen_consumer_ids.insert(row.consumer_record_id.as_str())
        {
            return Err(ConsumerInteropError::CrosswalkMismatch);
        }
        if row.bibliography_revision != bundle.bibliography_revision {
            return Err(ConsumerInteropError::RevisionMismatch {
                expected: bundle.bibliography_revision,
                actual: row.bibliography_revision.clone(),
            });
        }
    }

    let bib_ids: BTreeSet<&str> = bib
        .references
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect();

    if !bib_ids.contains(event.csl_id.as_str())
        || !crosswalk.iter().any(|row| {
            row.csl_id == event.csl_id && row.consumer_record_id == event.consumer_record_id
        })
    {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }

    Ok(())
}
