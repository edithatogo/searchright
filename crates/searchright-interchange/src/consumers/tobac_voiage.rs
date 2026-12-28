//! Optional neutral `tobac` / `voiage` analytics handoff adapter.
//!
//! Exports a verified `CSL-JSON` corpus and its sidecars into a neutral,
//! non-canonical bibliographic handoff payload for downstream `tobac` or
//! `voiage` workflows. Downstream analytics tools own effect estimation,
//! risk-of-bias scoring, and value-of-information calculation; Searchright
//! refuses any request to compute those quantities before inspecting corpus
//! state.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use searchright_contracts::{
    CitationEdgeSidecarEntry, CitationEdgeStatus, ConsumerCrosswalkRow,
    ConsumerProjectionLossEntry, ConsumerProjectionReport, CslCorpusSidecars,
    DownstreamConsumerKind, FieldLossDisposition, Validate,
};
use serde::{Deserialize, Serialize};

use crate::csl_corpus::CslBibliography;

use super::{
    ConsumerExportArtifact, ConsumerExportPolicy, ConsumerInteropError, ExtractedCslItem,
    extract_csl_fields, payload_blake3_digest, preflight_corpus_export, u64_len,
};

/// Version identifier for the neutral `tobac` / `voiage` analytics handoff profile.
pub const TOBAC_VOIAGE_PROFILE_VERSION: &str = "tobac-voiage-neutral-handoff-v1";

/// Supported downstream analytics handoff target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DownstreamAnalyticsTarget {
    /// `tobac` evidence synthesis / analytics handoff target.
    Tobac,
    /// `voiage` value-of-information analytics handoff target.
    Voiage,
}

/// Options governing neutral `tobac` / `voiage` handoff exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnalyticsHandoffOptions {
    /// Fail-closed rights and classification policy for corpus export.
    pub export_policy: ConsumerExportPolicy,
    /// Refused request flag asking Searchright to estimate treatment or study effects.
    pub request_effect_estimation: bool,
    /// Refused request flag asking Searchright to score risk of bias.
    pub request_risk_of_bias_scoring: bool,
    /// Refused request flag asking Searchright to calculate value of information.
    pub request_voi_calculation: bool,
}

/// Neutral per-record bibliographic handoff row for downstream `tobac` or `voiage` workflows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NeutralAnalyticsRecord {
    /// Canonical `CSL-JSON` record identifier.
    pub csl_id: String,
    /// Deterministic downstream handoff identifier assigned by Searchright.
    pub consumer_record_id: String,
    /// `CSL-JSON` item type string.
    pub csl_type: String,
    /// Optional record title.
    pub title: Option<String>,
    /// Rendered author names in corpus order.
    pub authors: Vec<String>,
    /// Optional publication year extracted from `issued.date-parts`.
    pub year: Option<i64>,
    /// Optional journal or container title.
    pub container_title: Option<String>,
    /// Optional Digital Object Identifier.
    pub doi: Option<String>,
    /// Optional PubMed identifier.
    pub pmid: Option<String>,
    /// Optional record URL.
    pub url: Option<String>,
    /// Sorted unique access partition labels observed in the rights sidecar.
    pub access_partitions: Vec<String>,
    /// Count of observed citation edges originating from this record, or `null` when unobserved.
    pub citation_edge_count: Option<u64>,
    /// Count of affiliation rows linked to this record, or `null` when unobserved.
    pub affiliation_count: Option<u64>,
}

/// Neutral JSON handoff envelope exported for downstream `tobac` or `voiage` workflows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TobacVoiageHandoffPayload {
    /// Profile version identifier for this handoff payload.
    pub profile_version: String,
    /// Downstream analytics target receiving the neutral handoff.
    pub target: DownstreamAnalyticsTarget,
    /// Stable identifier of the exported `CSL` corpus.
    pub corpus_id: String,
    /// `BLAKE3` revision digest of the companion bibliography.
    pub bibliography_revision: String,
    /// `BLAKE3` revision digest of the verified corpus bundle.
    pub corpus_revision: String,
    /// Must remain `false`; consumer handoffs never authorize canonical writes.
    pub canonical_write_permitted: bool,
    /// Must remain `false`; Searchright never invents effect estimates or risk-of-bias scores.
    pub invented_effect_or_rob_calculation: bool,
    /// Must remain `false`; Searchright never performs value-of-information calculations.
    pub voi_calculation_performed: bool,
    /// Explicit statement documenting the Searchright / downstream analytics ownership boundary.
    pub ownership_boundary_note: String,
    /// Deterministically ordered neutral bibliographic records.
    pub records: Vec<NeutralAnalyticsRecord>,
}

const fn target_prefix(target: DownstreamAnalyticsTarget) -> &'static str {
    match target {
        DownstreamAnalyticsTarget::Tobac => "tobac",
        DownstreamAnalyticsTarget::Voiage => "voiage",
    }
}

/// Export a verified `CSL-JSON` corpus and sidecars as a neutral `tobac` or `voiage` handoff.
///
/// Refuses requests for effect estimation, risk-of-bias scoring, or value-of-information
/// calculation before inspecting corpus state. Missing citation-edge and affiliation counts are
/// emitted explicitly as `null` alongside [`FieldLossDisposition::MissingExplicit`] entries,
/// while full abstract text and extra `CSL` fields are omitted with
/// [`FieldLossDisposition::Omitted`] entries.
pub fn export_tobac_voiage_handoff(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    target: DownstreamAnalyticsTarget,
    options: AnalyticsHandoffOptions,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    if options.request_effect_estimation
        || options.request_risk_of_bias_scoring
        || options.request_voi_calculation
    {
        return Err(ConsumerInteropError::UnsupportedProfile(
            "tobac/voiage own effect estimation, risk-of-bias scoring and value-of-information calculation; Searchright exports neutral bibliographic handoffs only",
        ));
    }

    let bundle = preflight_corpus_export(bib, sidecars, options.export_policy)?;

    let mut partitions_by_csl_id: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entry in &sidecars.rights {
        partitions_by_csl_id
            .entry(entry.csl_id.as_str())
            .or_default()
            .insert(entry.access_partition.as_str());
    }

    let mut edges_by_csl_id: BTreeMap<&str, Vec<&CitationEdgeSidecarEntry>> = BTreeMap::new();
    for entry in &sidecars.citation_edges {
        edges_by_csl_id
            .entry(entry.citing_csl_id.as_str())
            .or_default()
            .push(entry);
    }

    let mut affiliation_counts_by_csl_id: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in &sidecars.affiliations {
        let count = affiliation_counts_by_csl_id
            .entry(entry.csl_id.as_str())
            .or_insert(0);
        *count = count.saturating_add(1);
    }

    let mut extracted_items: Vec<ExtractedCslItem> =
        bib.references.iter().map(extract_csl_fields).collect();
    extracted_items.sort_by(|left, right| left.id.cmp(&right.id));

    let prefix = target_prefix(target);
    let mut records = Vec::with_capacity(extracted_items.len());
    let mut crosswalk = Vec::with_capacity(extracted_items.len());
    let mut losses = Vec::new();
    let mut preserved_citation_edges = 0_u64;
    let mut unresolved_citation_edges = 0_u64;
    let mut preserved_affiliations = 0_u64;
    let mut missing_affiliations_records = 0_u64;

    for (idx, extracted) in extracted_items.into_iter().enumerate() {
        let record_num = idx.saturating_add(1);
        let consumer_record_id = format!("{prefix}-{record_num:06}");

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id: consumer_record_id.clone(),
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        let access_partitions = partitions_by_csl_id
            .get(extracted.id.as_str())
            .map_or_else(Vec::new, |partitions| {
                partitions.iter().copied().map(str::to_owned).collect()
            });

        let citation_edge_count = match edges_by_csl_id.get(extracted.id.as_str()) {
            Some(edges) if !edges.is_empty() => {
                for edge in edges {
                    match edge.status {
                        CitationEdgeStatus::Observed => {
                            preserved_citation_edges = preserved_citation_edges.saturating_add(1);
                        }
                        CitationEdgeStatus::Unresolved => {
                            unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
                        }
                        CitationEdgeStatus::Withdrawn => {}
                    }
                }
                Some(u64_len(edges.len()))
            }
            _ => {
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: extracted.id.clone(),
                    field_path: "citation_edges".to_owned(),
                    disposition: FieldLossDisposition::MissingExplicit,
                    detail: "no citation edge sidecar entries observed for this record; emitted explicit null rather than zero".to_owned(),
                });
                None
            }
        };

        let affiliation_count = match affiliation_counts_by_csl_id
            .get(extracted.id.as_str())
            .copied()
        {
            Some(count) if count > 0 => {
                let count_u64 = u64_len(count);
                preserved_affiliations = preserved_affiliations.saturating_add(count_u64);
                Some(count_u64)
            }
            _ => {
                missing_affiliations_records = missing_affiliations_records.saturating_add(1);
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: extracted.id.clone(),
                    field_path: "affiliations".to_owned(),
                    disposition: FieldLossDisposition::MissingExplicit,
                    detail: "no affiliation sidecar entries observed for this record; emitted explicit null rather than zero".to_owned(),
                });
                None
            }
        };

        if extracted.abstract_text.is_some() {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "abstract".to_owned(),
                disposition: FieldLossDisposition::Omitted,
                detail: "neutral tobac/voiage analytics handoff omits full abstract text"
                    .to_owned(),
            });
        }

        for field in &extracted.extra_fields {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: field.clone(),
                disposition: FieldLossDisposition::Omitted,
                detail: format!(
                    "extra CSL field `{field}` omitted from neutral tobac/voiage analytics handoff"
                ),
            });
        }

        records.push(NeutralAnalyticsRecord {
            csl_id: extracted.id,
            consumer_record_id,
            csl_type: extracted.csl_type,
            title: extracted.title,
            authors: extracted.authors,
            year: extracted.year,
            container_title: extracted.container_title,
            doi: extracted.doi,
            pmid: extracted.pmid,
            url: extracted.url,
            access_partitions,
            citation_edge_count,
            affiliation_count,
        });
    }

    let handoff_payload = TobacVoiageHandoffPayload {
        profile_version: TOBAC_VOIAGE_PROFILE_VERSION.to_owned(),
        target,
        corpus_id: bundle.corpus_id.clone(),
        bibliography_revision: bundle.bibliography_revision.clone(),
        corpus_revision: bundle.corpus_revision.clone(),
        canonical_write_permitted: false,
        invented_effect_or_rob_calculation: false,
        voi_calculation_performed: false,
        ownership_boundary_note: "Searchright exports neutral bibliographic handoffs only; tobac and voiage own effect estimation, risk-of-bias scoring, and value-of-information calculation.".to_owned(),
        records,
    };

    let mut payload_value = serde_json::to_value(&handoff_payload)?;
    payload_value.sort_all_objects();
    let payload = serde_json::to_string(&payload_value)?;
    let payload_digest = payload_blake3_digest(&payload);

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::GenericCsl,
        profile_version: TOBAC_VOIAGE_PROFILE_VERSION.to_owned(),
        corpus_id: bundle.corpus_id,
        bibliography_revision: bundle.bibliography_revision,
        corpus_revision: bundle.corpus_revision,
        canonical_write_permitted: false,
        exported_records: u64_len(handoff_payload.records.len()),
        preserved_citation_edges,
        unresolved_citation_edges,
        preserved_affiliations,
        missing_affiliations_records,
        crosswalk,
        losses,
        limitations: vec![
            "Searchright exports neutral bibliographic handoffs only; tobac and voiage own effect estimation, risk-of-bias scoring, and value-of-information calculation.".to_owned(),
            "Unobserved citation_edge_count and affiliation_count values are emitted as explicit null rather than zero.".to_owned(),
            "Full abstract text and extra CSL fields are omitted from the neutral analytics handoff.".to_owned(),
        ],
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: format!("{prefix}_neutral_handoff_json"),
        payload,
        payload_digest,
        report,
    })
}
