//! Deterministic bibliometric consumer projections for `bibliometrix` and `VOSviewer`.

use std::collections::BTreeMap;
use std::io;

use searchright_contracts::{
    AffiliationSidecarEntry, CitationEdgeSidecarEntry, ConsumerCrosswalkRow,
    ConsumerProjectionLossEntry, ConsumerProjectionReport, CslCorpusSidecars,
    DownstreamConsumerKind, FieldLossDisposition, Validate,
};
use serde::Serialize;

use super::{
    ConsumerExportArtifact, ConsumerExportPolicy, ConsumerInteropError, ExtractedCslItem,
    extract_csl_fields, payload_blake3_digest, preflight_corpus_export, u64_len,
};
use crate::csl_corpus::CslBibliography;

/// Versioned export profile identifier for `bibliometrix` CSV projections.
pub const BIBLIOMETRIX_PROFILE_VERSION: &str = "bibliometrix-csv-profile-v1";

/// Versioned export profile identifier for `VOSviewer` network JSON projections.
pub const VOSVIEWER_PROFILE_VERSION: &str = "vosviewer-network-json-v1";

#[derive(Serialize)]
struct VosviewerDocument<'a> {
    metadata: VosviewerMetadata<'a>,
    network: VosviewerNetwork<'a>,
}

#[derive(Serialize)]
struct VosviewerMetadata<'a> {
    profile_version: &'static str,
    corpus_id: &'a str,
    bibliography_revision: &'a str,
    corpus_revision: &'a str,
    canonical_write_permitted: bool,
}

#[derive(Serialize)]
struct VosviewerNetwork<'a> {
    items: Vec<VosviewerItem<'a>>,
    links: Vec<VosviewerLink>,
}

#[derive(Serialize)]
struct VosviewerItem<'a> {
    id: u64,
    csl_id: &'a str,
    label: &'a str,
    year: Option<i64>,
    doi: Option<&'a str>,
    affiliations_count: Option<u64>,
}

#[derive(Serialize)]
struct VosviewerLink {
    source_id: u64,
    target_id: u64,
    strength: u64,
}

/// Export a canonical `CSL-JSON` bibliography and verified sidecars into `bibliometrix` `CSV`.
///
/// Unobserved `C1` (affiliations) and `CR` (cited references) cells emit `"NA"` explicitly and
/// record [`FieldLossDisposition::MissingExplicit`] entries instead of fabricating empty or
/// zero values.
pub fn export_bibliometrix_csv(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    policy: ConsumerExportPolicy,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    let bundle = preflight_corpus_export(bib, sidecars, policy)?;

    let mut affiliations_by_csl: BTreeMap<&str, Vec<&AffiliationSidecarEntry>> = BTreeMap::new();
    for entry in &sidecars.affiliations {
        affiliations_by_csl
            .entry(entry.csl_id.as_str())
            .or_default()
            .push(entry);
    }

    let mut edges_by_csl: BTreeMap<&str, Vec<&CitationEdgeSidecarEntry>> = BTreeMap::new();
    for entry in &sidecars.citation_edges {
        edges_by_csl
            .entry(entry.citing_csl_id.as_str())
            .or_default()
            .push(entry);
    }

    let mut writer = csv::WriterBuilder::new()
        .quote_style(csv::QuoteStyle::Always)
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    writer.write_record(["csl_id", "AU", "TI", "SO", "PY", "DI", "AB", "C1", "CR"])?;

    let mut crosswalk = Vec::with_capacity(bib.references.len());
    let mut losses = Vec::new();
    let mut preserved_citation_edges = 0_u64;
    let mut unresolved_citation_edges = 0_u64;
    let mut preserved_affiliations = 0_u64;
    let mut missing_affiliations_records = 0_u64;

    for (idx, item) in bib.references.iter().enumerate() {
        let extracted = extract_csl_fields(item);
        let consumer_record_id = format!("bibx-{:06}", idx.saturating_add(1));

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id,
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        let authors_joined = extracted.authors.join("; ");
        if !extracted.authors.is_empty() {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "/author".to_owned(),
                disposition: FieldLossDisposition::Flattened,
                detail: "CSL author array flattened into semicolon-delimited AU column".to_owned(),
            });
        }

        let affiliations_cell = match affiliations_by_csl.get_mut(extracted.id.as_str()) {
            Some(entries) if !entries.is_empty() => {
                entries.sort_by(|left, right| {
                    (
                        left.author_index,
                        left.institution_name.as_str(),
                        left.source_observation_id.as_str(),
                    )
                        .cmp(&(
                            right.author_index,
                            right.institution_name.as_str(),
                            right.source_observation_id.as_str(),
                        ))
                });
                preserved_affiliations =
                    preserved_affiliations.saturating_add(u64_len(entries.len()));
                entries
                    .iter()
                    .map(|entry| format!("{} [{}]", entry.institution_name, entry.author_surface))
                    .collect::<Vec<_>>()
                    .join("; ")
            }
            _ => {
                missing_affiliations_records = missing_affiliations_records.saturating_add(1);
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: extracted.id.clone(),
                    field_path: "/affiliations".to_owned(),
                    disposition: FieldLossDisposition::MissingExplicit,
                    detail: "no affiliation sidecar entries observed; emitted NA".to_owned(),
                });
                "NA".to_owned()
            }
        };

        let cited_refs_cell = match edges_by_csl.get_mut(extracted.id.as_str()) {
            Some(edges) if !edges.is_empty() => {
                edges.sort_by(|left, right| {
                    (
                        left.cited_csl_id.as_deref(),
                        left.cited_external_id.as_deref(),
                        left.source_observation_id.as_str(),
                    )
                        .cmp(&(
                            right.cited_csl_id.as_deref(),
                            right.cited_external_id.as_deref(),
                            right.source_observation_id.as_str(),
                        ))
                });
                let mut rendered_refs = Vec::with_capacity(edges.len());
                for edge in &*edges {
                    if let Some(target) = &edge.cited_csl_id {
                        rendered_refs.push(format!("csl:{target}"));
                        preserved_citation_edges = preserved_citation_edges.saturating_add(1);
                    } else if let Some(ext) = &edge.cited_external_id {
                        rendered_refs.push(ext.clone());
                        unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
                    }
                }
                if rendered_refs.is_empty() {
                    "NA".to_owned()
                } else {
                    rendered_refs.join("; ")
                }
            }
            _ => {
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: extracted.id.clone(),
                    field_path: "/citation_edges".to_owned(),
                    disposition: FieldLossDisposition::MissingExplicit,
                    detail: "no citation edge sidecar entries observed; emitted NA".to_owned(),
                });
                "NA".to_owned()
            }
        };

        for field_name in &extracted.extra_fields {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: format!("/{field_name}"),
                disposition: FieldLossDisposition::Omitted,
                detail: format!("CSL field `{field_name}` is omitted by bibliometrix CSV profile"),
            });
        }

        let year_text = extracted
            .year
            .as_ref()
            .map_or_else(String::new, ToString::to_string);

        writer.write_record([
            extracted.id.as_str(),
            authors_joined.as_str(),
            extracted.title.as_deref().unwrap_or_default(),
            extracted.container_title.as_deref().unwrap_or_default(),
            year_text.as_str(),
            extracted.doi.as_deref().unwrap_or_default(),
            extracted.abstract_text.as_deref().unwrap_or_default(),
            affiliations_cell.as_str(),
            cited_refs_cell.as_str(),
        ])?;
    }

    let raw_bytes = writer
        .into_inner()
        .map_err(|error| csv::Error::from(error.into_error()))?;
    let payload = String::from_utf8(raw_bytes)
        .map_err(|error| csv::Error::from(io::Error::new(io::ErrorKind::InvalidData, error)))?;
    let payload_digest = payload_blake3_digest(&payload);

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::Bibliometrix,
        profile_version: BIBLIOMETRIX_PROFILE_VERSION.to_owned(),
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
            "bibliometrix CSV keeps \"NA\" for unobserved C1 (affiliations) and CR (cited references) rather than emitting empty or zero values."
                .to_owned(),
        ],
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: "bibliometrix_csv".to_owned(),
        payload,
        payload_digest,
        report,
    })
}

/// Export a canonical `CSL-JSON` bibliography and verified sidecars into `VOSviewer` network `JSON`.
///
/// Internal corpus citation edges are aggregated by `(source_id, target_id)` into link
/// `strength`. External-only citation edges are omitted and recorded as
/// [`FieldLossDisposition::Unsupported`]. Unobserved per-record `affiliations_count` values
/// are emitted as `null` rather than fabricating `0`.
pub fn export_vosviewer_json(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    policy: ConsumerExportPolicy,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    let bundle = preflight_corpus_export(bib, sidecars, policy)?;

    let extracted_items: Vec<ExtractedCslItem> =
        bib.references.iter().map(extract_csl_fields).collect();

    let mut node_ids: BTreeMap<&str, u64> = BTreeMap::new();
    for (idx, item) in extracted_items.iter().enumerate() {
        let node_id = u64_len(idx).saturating_add(1);
        node_ids.insert(item.id.as_str(), node_id);
    }

    let mut affiliation_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in &sidecars.affiliations {
        let count = affiliation_counts.entry(entry.csl_id.as_str()).or_insert(0);
        *count = count.saturating_add(1);
    }

    let mut crosswalk = Vec::with_capacity(extracted_items.len());
    let mut losses = Vec::new();
    let mut items = Vec::with_capacity(extracted_items.len());
    let mut preserved_affiliations = 0_u64;
    let mut missing_affiliations_records = 0_u64;

    for (idx, extracted) in extracted_items.iter().enumerate() {
        let node_id = u64_len(idx).saturating_add(1);
        let consumer_record_id = format!("vos-{node_id}");

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id,
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        let affiliations_count = match affiliation_counts.get(extracted.id.as_str()).copied() {
            Some(count) if count > 0 => {
                let count_u64 = u64_len(count);
                preserved_affiliations = preserved_affiliations.saturating_add(count_u64);
                Some(count_u64)
            }
            _ => {
                missing_affiliations_records = missing_affiliations_records.saturating_add(1);
                losses.push(ConsumerProjectionLossEntry {
                    csl_id: extracted.id.clone(),
                    field_path: "/affiliations".to_owned(),
                    disposition: FieldLossDisposition::MissingExplicit,
                    detail:
                        "no affiliation sidecar entries observed; emitted null affiliations_count"
                            .to_owned(),
                });
                None
            }
        };

        for field_name in &extracted.extra_fields {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: format!("/{field_name}"),
                disposition: FieldLossDisposition::Omitted,
                detail: format!(
                    "CSL field `{field_name}` is omitted by VOSviewer network JSON profile"
                ),
            });
        }

        let label = extracted
            .title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(extracted.id.as_str());

        items.push(VosviewerItem {
            id: node_id,
            csl_id: extracted.id.as_str(),
            label,
            year: extracted.year,
            doi: extracted.doi.as_deref(),
            affiliations_count,
        });
    }

    let mut sorted_edges: Vec<&CitationEdgeSidecarEntry> = sidecars.citation_edges.iter().collect();
    sorted_edges.sort_by(|left, right| {
        (
            left.citing_csl_id.as_str(),
            left.cited_csl_id.as_deref(),
            left.cited_external_id.as_deref(),
            left.source_observation_id.as_str(),
        )
            .cmp(&(
                right.citing_csl_id.as_str(),
                right.cited_csl_id.as_deref(),
                right.cited_external_id.as_deref(),
                right.source_observation_id.as_str(),
            ))
    });

    let mut link_strengths: BTreeMap<(u64, u64), u64> = BTreeMap::new();
    let mut preserved_citation_edges = 0_u64;
    let mut unresolved_citation_edges = 0_u64;

    for edge in sorted_edges {
        if let Some(target) = &edge.cited_csl_id {
            if let (Some(source_id), Some(target_id)) = (
                node_ids.get(edge.citing_csl_id.as_str()).copied(),
                node_ids.get(target.as_str()).copied(),
            ) {
                let strength = link_strengths.entry((source_id, target_id)).or_insert(0);
                *strength = strength.saturating_add(1);
                preserved_citation_edges = preserved_citation_edges.saturating_add(1);
            } else {
                unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
            }
        } else {
            unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
            losses.push(ConsumerProjectionLossEntry {
                csl_id: edge.citing_csl_id.clone(),
                field_path: "/citation_edges".to_owned(),
                disposition: FieldLossDisposition::Unsupported,
                detail: "external-only citation edge omitted from VOSviewer internal network links"
                    .to_owned(),
            });
        }
    }

    let links: Vec<VosviewerLink> = link_strengths
        .into_iter()
        .map(|((source_id, target_id), strength)| VosviewerLink {
            source_id,
            target_id,
            strength,
        })
        .collect();

    let document = VosviewerDocument {
        metadata: VosviewerMetadata {
            profile_version: VOSVIEWER_PROFILE_VERSION,
            corpus_id: bundle.corpus_id.as_str(),
            bibliography_revision: bundle.bibliography_revision.as_str(),
            corpus_revision: bundle.corpus_revision.as_str(),
            canonical_write_permitted: false,
        },
        network: VosviewerNetwork { items, links },
    };

    let payload = serde_json::to_string_pretty(&document)?;
    let payload_digest = payload_blake3_digest(&payload);

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::Vosviewer,
        profile_version: VOSVIEWER_PROFILE_VERSION.to_owned(),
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
            "VOSviewer network JSON retains only internal corpus citation links and emits null affiliations_count when affiliations are unobserved; external-only citation edges are omitted."
                .to_owned(),
        ],
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: "vosviewer_json".to_owned(),
        payload,
        payload_digest,
        report,
    })
}
