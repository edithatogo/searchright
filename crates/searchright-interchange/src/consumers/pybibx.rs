//! Neutral `PyBibX` consumer export adapter.
//!
//! Exports a verified CSL-JSON corpus and its sidecars into a neutral,
//! non-impersonating JSON representation for downstream `PyBibX` consumption.
//! Impersonation of proprietary or external sources (`Scopus`, `Web of Science`,
//! `OpenAlex`) is refused explicitly.

use std::collections::BTreeMap;

use searchright_contracts::{
    AffiliationSidecarEntry, CitationEdgeSidecarEntry, CitationEdgeStatus, ConsumerCrosswalkRow,
    ConsumerProjectionLossEntry, ConsumerProjectionReport, CslCorpusSidecars,
    DownstreamConsumerKind, FieldLossDisposition, Validate,
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::csl_corpus::CslBibliography;

use super::{
    ConsumerExportArtifact, ConsumerExportPolicy, ConsumerInteropError, extract_csl_fields,
    payload_blake3_digest, preflight_corpus_export, u64_len,
};

/// Version identifier for the neutral `PyBibX` JSON export profile.
pub const PYBIBX_NEUTRAL_PROFILE_VERSION: &str = "pybibx-neutral-json-v1";

/// Source origin marker identifying neutral Searchright CSL exports.
const PYBIBX_SOURCE_ORIGIN: &str = "searchright_neutral_csl";

/// Output format identifier for neutral `PyBibX` exports.
const PYBIBX_EXPORT_FORMAT: &str = "pybibx_neutral_json";

/// Projection profile selector for `PyBibX` exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PybibxProfile {
    /// Truthful neutral JSON projection tagged as `searchright_neutral_csl`.
    NeutralJson,
    /// Refused profile attempting to impersonate `Scopus` export semantics.
    ImpersonateScopus,
    /// Refused profile attempting to impersonate `Web of Science` export semantics.
    ImpersonateWos,
    /// Refused profile attempting to impersonate `OpenAlex` export semantics.
    ImpersonateOpenAlex,
}

/// Export a verified CSL-JSON corpus and sidecars into the neutral `PyBibX` JSON profile.
///
/// Refuses source-impersonation profiles (`Scopus`, `Web of Science`, `OpenAlex`)
/// before inspecting corpus state. Missing affiliations and citation edges are
/// emitted explicitly as JSON `null` rather than empty arrays or zero counts,
/// and source citation counts are never summed across heterogeneous sources.
pub fn export_pybibx(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    profile: PybibxProfile,
    policy: ConsumerExportPolicy,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    match profile {
        PybibxProfile::ImpersonateScopus => {
            return Err(ConsumerInteropError::UnsupportedProfile(
                "pybibx Scopus impersonation refused; supply genuine permitted Scopus snapshots instead",
            ));
        }
        PybibxProfile::ImpersonateWos => {
            return Err(ConsumerInteropError::UnsupportedProfile(
                "pybibx Web of Science impersonation refused; supply genuine permitted WoS snapshots instead",
            ));
        }
        PybibxProfile::ImpersonateOpenAlex => {
            return Err(ConsumerInteropError::UnsupportedProfile(
                "pybibx OpenAlex impersonation refused; supply genuine permitted OpenAlex snapshots instead",
            ));
        }
        PybibxProfile::NeutralJson => {}
    }

    let bundle = preflight_corpus_export(bib, sidecars, policy)?;

    let mut affiliations_by_csl_id: BTreeMap<&str, Vec<&AffiliationSidecarEntry>> = BTreeMap::new();
    for entry in &sidecars.affiliations {
        affiliations_by_csl_id
            .entry(entry.csl_id.as_str())
            .or_default()
            .push(entry);
    }
    for entries in affiliations_by_csl_id.values_mut() {
        entries.sort_by(|left, right| {
            (
                left.author_index,
                left.author_surface.as_str(),
                left.institution_name.as_str(),
                left.ror_id.as_deref(),
                left.orcid.as_deref(),
                left.country_code.as_deref(),
                left.source_observation_id.as_str(),
            )
                .cmp(&(
                    right.author_index,
                    right.author_surface.as_str(),
                    right.institution_name.as_str(),
                    right.ror_id.as_deref(),
                    right.orcid.as_deref(),
                    right.country_code.as_deref(),
                    right.source_observation_id.as_str(),
                ))
        });
    }

    let mut citation_edges_by_csl_id: BTreeMap<&str, Vec<&CitationEdgeSidecarEntry>> =
        BTreeMap::new();
    for entry in &sidecars.citation_edges {
        citation_edges_by_csl_id
            .entry(entry.citing_csl_id.as_str())
            .or_default()
            .push(entry);
    }
    for edges in citation_edges_by_csl_id.values_mut() {
        edges.sort_by(|left, right| {
            (
                left.cited_csl_id.as_deref(),
                left.cited_external_id.as_deref(),
                left.source_observation_id.as_str(),
                citation_edge_status_rank(&left.status),
            )
                .cmp(&(
                    right.cited_csl_id.as_deref(),
                    right.cited_external_id.as_deref(),
                    right.source_observation_id.as_str(),
                    citation_edge_status_rank(&right.status),
                ))
        });
    }

    let mut records = Vec::with_capacity(bib.references.len());
    let mut crosswalk = Vec::with_capacity(bib.references.len());
    let mut losses = Vec::new();
    let mut preserved_citation_edges = 0_u64;
    let mut unresolved_citation_edges = 0_u64;
    let mut preserved_affiliations = 0_u64;
    let mut missing_affiliations_records = 0_u64;

    for (idx, item) in bib.references.iter().enumerate() {
        let extracted = extract_csl_fields(item);
        let record_num = idx.saturating_add(1);
        let consumer_record_id = format!("pybibx-{record_num:06}");

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id: consumer_record_id.clone(),
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        let affiliations: Option<Vec<Value>> = affiliations_by_csl_id
            .get(extracted.id.as_str())
            .map(|rows| {
                preserved_affiliations = preserved_affiliations.saturating_add(u64_len(rows.len()));
                rows.iter()
                    .map(|entry| {
                        json!({
                            "author_index": entry.author_index,
                            "author_surface": entry.author_surface,
                            "institution_name": entry.institution_name,
                            "ror_id": entry.ror_id,
                            "orcid": entry.orcid,
                            "country_code": entry.country_code,
                            "source_observation_id": entry.source_observation_id,
                        })
                    })
                    .collect()
            });
        if affiliations.is_none() {
            missing_affiliations_records = missing_affiliations_records.saturating_add(1);
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "/affiliations".to_owned(),
                disposition: FieldLossDisposition::MissingExplicit,
                detail: "no affiliation sidecar rows exist for this CSL record; emitted explicit null rather than empty array or zero".to_owned(),
            });
        }

        let citation_edges: Option<Vec<Value>> = citation_edges_by_csl_id
            .get(extracted.id.as_str())
            .map(|edges| {
                edges
                    .iter()
                    .map(|edge| {
                        if edge.cited_csl_id.is_some() {
                            preserved_citation_edges = preserved_citation_edges.saturating_add(1);
                        } else {
                            unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
                        }
                        json!({
                            "cited_csl_id": edge.cited_csl_id,
                            "cited_external_id": edge.cited_external_id,
                            "source_observation_id": edge.source_observation_id,
                            "status": edge.status,
                        })
                    })
                    .collect()
            });

        record_omitted_extra_fields(&extracted.id, &extracted.extra_fields, &mut losses)?;

        records.push(json!({
            "consumer_record_id": consumer_record_id,
            "csl_id": extracted.id,
            "csl_type": extracted.csl_type,
            "source_origin": PYBIBX_SOURCE_ORIGIN,
            "title": extracted.title,
            "abstract_text": extracted.abstract_text,
            "authors": extracted.authors,
            "year": extracted.year,
            "container_title": extracted.container_title,
            "doi": extracted.doi,
            "pmid": extracted.pmid,
            "url": extracted.url,
            "affiliations": affiliations,
            "citation_edges": citation_edges,
            "citation_counts_by_source": json!({}),
        }));
    }

    let document = json!({
        "profile_version": PYBIBX_NEUTRAL_PROFILE_VERSION,
        "source_origin": PYBIBX_SOURCE_ORIGIN,
        "corpus_id": bundle.corpus_id,
        "bibliography_revision": bundle.bibliography_revision,
        "corpus_revision": bundle.corpus_revision,
        "records": records,
    });
    let payload = serde_json::to_string_pretty(&document)?;
    let payload_digest = payload_blake3_digest(&payload);

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::Pybibx,
        profile_version: PYBIBX_NEUTRAL_PROFILE_VERSION.to_owned(),
        corpus_id: bundle.corpus_id,
        bibliography_revision: bundle.bibliography_revision,
        corpus_revision: bundle.corpus_revision,
        canonical_write_permitted: false,
        exported_records: u64_len(crosswalk.len()),
        preserved_citation_edges,
        unresolved_citation_edges,
        preserved_affiliations,
        missing_affiliations_records,
        crosswalk,
        losses,
        limitations: vec![
            "citation_counts_by_source is never summed across heterogeneous sources.".to_owned(),
            "missing affiliations and citation_edges are emitted as explicit null rather than empty arrays or zero.".to_owned(),
            "preserved_citation_edges counts resolved internal corpus links (cited_csl_id present); unresolved_citation_edges counts external-only citation targets (cited_csl_id absent).".to_owned(),
            "pybibx neutral JSON export identifies source_origin as searchright_neutral_csl and does not impersonate Scopus, Web of Science, or OpenAlex.".to_owned(),
        ],
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: PYBIBX_EXPORT_FORMAT.to_owned(),
        payload,
        payload_digest,
        report,
    })
}

const fn citation_edge_status_rank(status: &CitationEdgeStatus) -> u8 {
    match status {
        CitationEdgeStatus::Observed => 0,
        CitationEdgeStatus::Unresolved => 1,
        CitationEdgeStatus::Withdrawn => 2,
    }
}

fn record_omitted_extra_fields<T: Serialize>(
    csl_id: &str,
    extra_fields: &T,
    losses: &mut Vec<ConsumerProjectionLossEntry>,
) -> Result<(), ConsumerInteropError> {
    match serde_json::to_value(extra_fields)? {
        Value::Array(items) => {
            for item in items {
                let maybe_key = match &item {
                    Value::String(key) => Some(key.as_str()),
                    Value::Array(pair) => pair.first().and_then(Value::as_str),
                    _ => None,
                };
                if let Some(key) = maybe_key {
                    losses.push(ConsumerProjectionLossEntry {
                        csl_id: csl_id.to_owned(),
                        field_path: format!("/{key}"),
                        disposition: FieldLossDisposition::Omitted,
                        detail: format!(
                            "extra CSL field `{key}` omitted from neutral PyBibX projection"
                        ),
                    });
                }
            }
        }
        Value::Object(map) => {
            for key in map.keys() {
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: csl_id.to_owned(),
                    field_path: format!("/{key}"),
                    disposition: FieldLossDisposition::Omitted,
                    detail: format!(
                        "extra CSL field `{key}` omitted from neutral PyBibX projection"
                    ),
                });
            }
        }
        _ => {}
    }
    Ok(())
}
