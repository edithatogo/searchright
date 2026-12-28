//! `ASReview` active-learning screening projection exports and non-canonical label return import.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{
    CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION, ConsumerCrosswalkRow, ConsumerProjectionLossEntry,
    ConsumerProjectionReport, ConsumerReturnEventKind, CslConsumerReturnEvent, CslCorpusSidecars,
    DownstreamConsumerKind, FieldLossDisposition, Validate,
};
use serde_json::Value;

use crate::csl_corpus::{CslBibliography, verify_csl_corpus_sidecars};

use super::{
    ConsumerExportArtifact, ConsumerExportPolicy, ConsumerInteropError, ExtractedCslItem,
    extract_csl_fields, payload_blake3_digest, preflight_corpus_export, u64_len,
    verify_consumer_return_event,
};

/// Projection profile version for `ASReview` `CSV` exports.
pub const ASREVIEW_CSV_PROFILE_VERSION: &str = "asreview-csv-profile-v1";
/// Projection profile version for `ASReview` `RIS` exports.
pub const ASREVIEW_RIS_PROFILE_VERSION: &str = "asreview-ris-profile-v1";

/// Project a canonical `CSL` corpus into a deterministic `ASReview` `CSV` dataset.
pub fn export_asreview_csv(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    policy: ConsumerExportPolicy,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    let bundle = preflight_corpus_export(bib, sidecars, policy)?;
    let items = extract_sorted_items(bib);
    let affiliated_ids = affiliated_csl_ids(sidecars);

    let mut writer = csv::WriterBuilder::new()
        .quote_style(csv::QuoteStyle::Always)
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    writer.write_record([
        "record_id",
        "title",
        "abstract",
        "authors",
        "year",
        "doi",
        "journal",
        "pmid",
        "url",
    ])?;

    let mut crosswalk = Vec::with_capacity(items.len());
    let mut losses = Vec::new();
    let mut missing_affiliations_count = 0_usize;

    for (idx, extracted) in items.iter().enumerate() {
        let consumer_record_id = format!("asreview-{:06}", idx.saturating_add(1));
        let authors_joined = extracted.authors.join("; ");
        let year_text = extracted
            .year
            .map_or_else(String::new, |year| year.to_string());

        writer.write_record([
            consumer_record_id.as_str(),
            extracted.title.as_deref().unwrap_or(""),
            extracted.abstract_text.as_deref().unwrap_or(""),
            authors_joined.as_str(),
            year_text.as_str(),
            extracted.doi.as_deref().unwrap_or(""),
            extracted.container_title.as_deref().unwrap_or(""),
            extracted.pmid.as_deref().unwrap_or(""),
            extracted.url.as_deref().unwrap_or(""),
        ])?;

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id,
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        for field in &extracted.extra_fields {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: field.clone(),
                disposition: FieldLossDisposition::Omitted,
                detail: "non-core CSL field omitted in ASReview CSV projection".to_owned(),
            });
        }
        if !extracted.authors.is_empty() {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "author".to_owned(),
                disposition: FieldLossDisposition::Flattened,
                detail: "CSL author list flattened into '; '-delimited CSV column".to_owned(),
            });
        }
        if !extracted.csl_type.is_empty() {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "type".to_owned(),
                disposition: FieldLossDisposition::Omitted,
                detail: "CSL item type omitted in ASReview CSV projection".to_owned(),
            });
        }
        if !affiliated_ids.contains(extracted.id.as_str()) {
            missing_affiliations_count = missing_affiliations_count.saturating_add(1);
        }
    }

    let bytes = writer
        .into_inner()
        .map_err(|error| csv::Error::from(error.into_error()))?;
    let payload = String::from_utf8(bytes).map_err(|error| {
        csv::Error::from(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    })?;

    let mut limitations = Vec::new();
    if !sidecars.citation_edges.is_empty() || !sidecars.affiliations.is_empty() {
        limitations.push(
            "Citation edges and author affiliations remain in canonical CSL corpus sidecars and are not exported in ASReview CSV."
                .to_owned(),
        );
    }

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::Asreview,
        profile_version: ASREVIEW_CSV_PROFILE_VERSION.to_owned(),
        corpus_id: bundle.corpus_id,
        bibliography_revision: bundle.bibliography_revision,
        corpus_revision: bundle.corpus_revision,
        canonical_write_permitted: false,
        exported_records: u64_len(crosswalk.len()),
        preserved_citation_edges: 0,
        unresolved_citation_edges: u64_len(sidecars.citation_edges.len()),
        preserved_affiliations: 0,
        missing_affiliations_records: u64_len(missing_affiliations_count),
        crosswalk,
        losses,
        limitations,
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: "asreview_csv".to_owned(),
        payload_digest: payload_blake3_digest(&payload),
        payload,
        report,
    })
}

/// Project a canonical `CSL` corpus into a deterministic `ASReview` `RIS` dataset.
pub fn export_asreview_ris(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    policy: ConsumerExportPolicy,
) -> Result<ConsumerExportArtifact, ConsumerInteropError> {
    let bundle = preflight_corpus_export(bib, sidecars, policy)?;
    let items = extract_sorted_items(bib);
    let affiliated_ids = affiliated_csl_ids(sidecars);

    let mut payload = String::new();
    let mut crosswalk = Vec::with_capacity(items.len());
    let mut losses = Vec::new();
    let mut missing_affiliations_count = 0_usize;

    for (idx, extracted) in items.iter().enumerate() {
        let consumer_record_id = format!("asreview-{:06}", idx.saturating_add(1));
        let ris_ty = ris_type_for_csl(&extracted.csl_type);

        push_ris_line(&mut payload, "TY", ris_ty);
        push_ris_line(&mut payload, "ID", &consumer_record_id);

        if let Some(title) = extracted.title.as_deref() {
            push_sanitized_ris_line(
                &mut payload,
                "TI",
                title,
                &extracted.id,
                "title",
                &mut losses,
            );
        }
        for (author_idx, author) in extracted.authors.iter().enumerate() {
            let field_path = format!("author[{author_idx}]");
            push_sanitized_ris_line(
                &mut payload,
                "AU",
                author,
                &extracted.id,
                &field_path,
                &mut losses,
            );
        }
        if let Some(container) = extracted.container_title.as_deref() {
            push_sanitized_ris_line(
                &mut payload,
                "JO",
                container,
                &extracted.id,
                "container-title",
                &mut losses,
            );
        }
        if let Some(year) = extracted.year {
            push_ris_line(&mut payload, "PY", &year.to_string());
        }
        if let Some(abstract_text) = extracted.abstract_text.as_deref() {
            push_sanitized_ris_line(
                &mut payload,
                "AB",
                abstract_text,
                &extracted.id,
                "abstract",
                &mut losses,
            );
        }
        if let Some(doi) = extracted.doi.as_deref() {
            push_sanitized_ris_line(&mut payload, "DO", doi, &extracted.id, "DOI", &mut losses);
        }
        if let Some(pmid) = extracted.pmid.as_deref() {
            push_sanitized_ris_line(&mut payload, "AN", pmid, &extracted.id, "PMID", &mut losses);
        }
        if let Some(url) = extracted.url.as_deref() {
            push_sanitized_ris_line(&mut payload, "UR", url, &extracted.id, "URL", &mut losses);
        }

        push_ris_line(&mut payload, "ER", "");
        payload.push('\n');

        crosswalk.push(ConsumerCrosswalkRow {
            csl_id: extracted.id.clone(),
            consumer_record_id,
            bibliography_revision: bundle.bibliography_revision.clone(),
        });

        for field in &extracted.extra_fields {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: field.clone(),
                disposition: FieldLossDisposition::Omitted,
                detail: "non-core CSL field omitted in ASReview RIS projection".to_owned(),
            });
        }
        if !extracted.csl_type.is_empty()
            && !matches!(
                extracted.csl_type.as_str(),
                "article-journal" | "book" | "chapter" | "report"
            )
        {
            losses.push(ConsumerProjectionLossEntry {
                csl_id: extracted.id.clone(),
                field_path: "type".to_owned(),
                disposition: FieldLossDisposition::Flattened,
                detail: "CSL item type mapped to generic RIS type GEN".to_owned(),
            });
        }
        if !affiliated_ids.contains(extracted.id.as_str()) {
            missing_affiliations_count = missing_affiliations_count.saturating_add(1);
        }
    }

    let mut limitations = Vec::new();
    if !sidecars.citation_edges.is_empty() || !sidecars.affiliations.is_empty() {
        limitations.push(
            "Citation edges and author affiliations remain in canonical CSL corpus sidecars and are not exported in ASReview RIS."
                .to_owned(),
        );
    }

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::Asreview,
        profile_version: ASREVIEW_RIS_PROFILE_VERSION.to_owned(),
        corpus_id: bundle.corpus_id,
        bibliography_revision: bundle.bibliography_revision,
        corpus_revision: bundle.corpus_revision,
        canonical_write_permitted: false,
        exported_records: u64_len(crosswalk.len()),
        preserved_citation_edges: 0,
        unresolved_citation_edges: u64_len(sidecars.citation_edges.len()),
        preserved_affiliations: 0,
        missing_affiliations_records: u64_len(missing_affiliations_count),
        crosswalk,
        losses,
        limitations,
    };
    report.validate()?;

    Ok(ConsumerExportArtifact {
        format: "asreview_ris".to_owned(),
        payload_digest: payload_blake3_digest(&payload),
        payload,
        report,
    })
}

/// Import `ASReview` screening label `CSV` rows as non-canonical [`CslConsumerReturnEvent`] proposals.
pub fn import_asreview_labels_csv(
    csv_input: &str,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    crosswalk: &[ConsumerCrosswalkRow],
    consumer_version: &str,
    actor: &str,
    recorded_at: &str,
) -> Result<Vec<CslConsumerReturnEvent>, ConsumerInteropError> {
    let bundle = verify_csl_corpus_sidecars(bib, sidecars)?;

    if consumer_version.trim().is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "consumer_version must not be empty",
        ));
    }
    if actor.trim().is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "actor must not be empty",
        ));
    }
    if recorded_at.trim().is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "recorded_at must not be empty",
        ));
    }

    let bib_ids: BTreeSet<&str> = bib
        .references
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect();

    let mut seen_csl_ids = BTreeSet::new();
    let mut crosswalk_map: BTreeMap<&str, &str> = BTreeMap::new();
    for row in crosswalk {
        row.validate()?;
        if row.bibliography_revision != bundle.bibliography_revision {
            return Err(ConsumerInteropError::RevisionMismatch {
                expected: bundle.bibliography_revision,
                actual: row.bibliography_revision.clone(),
            });
        }
        if !bib_ids.contains(row.csl_id.as_str()) {
            return Err(ConsumerInteropError::CrosswalkMismatch);
        }
        if !seen_csl_ids.insert(row.csl_id.as_str()) {
            return Err(ConsumerInteropError::CrosswalkMismatch);
        }
        if crosswalk_map
            .insert(row.consumer_record_id.as_str(), row.csl_id.as_str())
            .is_some()
        {
            return Err(ConsumerInteropError::CrosswalkMismatch);
        }
    }

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .from_reader(csv_input.as_bytes());
    let (record_id_col, label_col) = resolve_label_csv_columns(reader.headers()?)?;

    let mut seen_labels: BTreeMap<String, &'static str> = BTreeMap::new();
    let mut events = Vec::new();

    for record in reader.records() {
        let row = record?;
        let raw_record_id =
            row.get(record_id_col)
                .ok_or(ConsumerInteropError::MalformedConsumerInput(
                    "ASReview label CSV row missing record_id column",
                ))?;
        let raw_label = row
            .get(label_col)
            .ok_or(ConsumerInteropError::MalformedConsumerInput(
                "ASReview label CSV row missing label column",
            ))?;

        let consumer_record_id = raw_record_id.trim();
        let Some(&csl_id) = crosswalk_map.get(consumer_record_id) else {
            return Err(ConsumerInteropError::CrosswalkMismatch);
        };

        let normalized_label = match raw_label.trim() {
            "1" => "included",
            "0" => "excluded",
            "" | "null" | "unlabeled" => "unlabeled",
            _ => {
                return Err(ConsumerInteropError::MalformedConsumerInput(
                    "invalid ASReview label token",
                ));
            }
        };

        if let Some(&existing_label) = seen_labels.get(consumer_record_id) {
            if existing_label != normalized_label {
                return Err(ConsumerInteropError::ConflictingConsumerLabel);
            }
            continue;
        }
        seen_labels.insert(consumer_record_id.to_owned(), normalized_label);

        let id_seed = format!(
            "{}\n{}\n{}\n{}",
            bundle.corpus_revision, csl_id, consumer_record_id, normalized_label
        );
        let id_hex: String = blake3::hash(id_seed.as_bytes())
            .to_hex()
            .chars()
            .take(16)
            .collect();
        let event_id = format!("asreview-lbl-{id_hex}");
        let payload_digest =
            payload_blake3_digest(&format!("{consumer_record_id},{normalized_label}"));

        let event = CslConsumerReturnEvent {
            schema_version: CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION.to_owned(),
            event_id,
            consumer: DownstreamConsumerKind::Asreview,
            consumer_version: consumer_version.to_owned(),
            corpus_id: bundle.corpus_id.clone(),
            bibliography_revision: bundle.bibliography_revision.clone(),
            corpus_revision: bundle.corpus_revision.clone(),
            csl_id: csl_id.to_owned(),
            consumer_record_id: consumer_record_id.to_owned(),
            kind: ConsumerReturnEventKind::ScreeningLabelProposal,
            actor: actor.to_owned(),
            recorded_at: recorded_at.to_owned(),
            canonical_write_permitted: false,
            human_confirmation_required: true,
            payload_digest,
            summary: format!(
                "ASReview label proposal '{normalized_label}'; requires human confirmation and never overwrites canonical CSL."
            ),
        };
        verify_consumer_return_event(&event, bib, sidecars, crosswalk)?;
        events.push(event);
    }

    events.sort_by(|left, right| left.csl_id.cmp(&right.csl_id));
    Ok(events)
}

fn extract_sorted_items(bib: &CslBibliography) -> Vec<ExtractedCslItem> {
    let mut items: Vec<ExtractedCslItem> = bib.references.iter().map(extract_csl_fields).collect();
    items.sort_by(|left, right| left.id.cmp(&right.id));
    items
}

fn affiliated_csl_ids(sidecars: &CslCorpusSidecars) -> BTreeSet<&str> {
    sidecars
        .affiliations
        .iter()
        .map(|entry| entry.csl_id.as_str())
        .collect()
}

const fn ris_type_for_csl(csl_type: &str) -> &'static str {
    match csl_type.as_bytes() {
        b"article-journal" => "JOUR",
        b"book" => "BOOK",
        b"chapter" => "CHAP",
        b"report" => "RPRT",
        _ => "GEN",
    }
}

fn push_ris_line(output: &mut String, tag: &str, value: &str) {
    output.push_str(tag);
    output.push_str("  - ");
    output.push_str(value);
    output.push('\n');
}

fn push_sanitized_ris_line(
    output: &mut String,
    tag: &str,
    value: &str,
    csl_id: &str,
    field_path: &str,
    losses: &mut Vec<ConsumerProjectionLossEntry>,
) {
    if value.contains(['\r', '\n']) {
        let sanitized = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
        push_ris_line(output, tag, &sanitized);
        losses.push(ConsumerProjectionLossEntry {
            csl_id: csl_id.to_owned(),
            field_path: field_path.to_owned(),
            disposition: FieldLossDisposition::Flattened,
            detail:
                "embedded line breaks replaced with spaces to preserve single-line RIS tag syntax"
                    .to_owned(),
        });
    } else {
        push_ris_line(output, tag, value);
    }
}

fn resolve_label_csv_columns(
    headers: &csv::StringRecord,
) -> Result<(usize, usize), ConsumerInteropError> {
    if headers.is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "ASReview label CSV header is missing",
        ));
    }

    let mut record_id_idx = None;
    let mut label_included_idx = None;
    let mut included_idx = None;
    let mut label_idx = None;

    for (idx, header) in headers.iter().enumerate() {
        let name = header.trim();
        if name.eq_ignore_ascii_case("record_id") {
            if record_id_idx.replace(idx).is_some() {
                return Err(ConsumerInteropError::MalformedConsumerInput(
                    "duplicate record_id column in ASReview label CSV",
                ));
            }
        } else if name.eq_ignore_ascii_case("label_included") {
            if label_included_idx.replace(idx).is_some() {
                return Err(ConsumerInteropError::MalformedConsumerInput(
                    "duplicate label_included column in ASReview label CSV",
                ));
            }
        } else if name.eq_ignore_ascii_case("included") {
            if included_idx.replace(idx).is_some() {
                return Err(ConsumerInteropError::MalformedConsumerInput(
                    "duplicate included column in ASReview label CSV",
                ));
            }
        } else if name.eq_ignore_ascii_case("label") && label_idx.replace(idx).is_some() {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "duplicate label column in ASReview label CSV",
            ));
        }
    }

    let Some(record_id_col) = record_id_idx else {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "ASReview label CSV missing required record_id column",
        ));
    };
    let Some(label_col) = label_included_idx.or(included_idx).or(label_idx) else {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "ASReview label CSV missing required label column",
        ));
    };

    Ok((record_id_col, label_col))
}

#[cfg(test)]
mod tests {
    use searchright_contracts::{
        AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
        CitationEdgeStatus, RightsRedistributionStatus, RightsSidecarEntry,
    };

    use crate::csl_corpus::canonical_csl_bibliography;

    use super::*;

    fn sample_bibliography() -> Result<CslBibliography, ConsumerInteropError> {
        Ok(canonical_csl_bibliography(
            r#"[
                {
                    "id": "csl-b",
                    "type": "article-journal",
                    "title": "Second study\nwith break",
                    "abstract": "Abstract B",
                    "author": [{"family": "Smith", "given": "Alex"}, {"literal": "Org Team"}],
                    "issued": {"date-parts": [[2024]]},
                    "container-title": "Journal B",
                    "DOI": "10.1000/b",
                    "PMID": "12345",
                    "URL": "https://example.org/b",
                    "note": "extra metadata"
                },
                {
                    "id": "csl-a",
                    "type": "paper-conference",
                    "title": "First study",
                    "issued": {"date-parts": [[2023]]}
                }
            ]"#,
        )?)
    }

    fn sample_sidecars(bib: &CslBibliography) -> CslCorpusSidecars {
        CslCorpusSidecars {
            schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
            corpus_id: "corpus-1".to_owned(),
            bibliography_revision: bib.revision.clone(),
            canonical_write_permitted: false,
            rights: vec![
                RightsSidecarEntry {
                    csl_id: "csl-a".to_owned(),
                    source_observation_id: "obs-a".to_owned(),
                    redistribution_status: RightsRedistributionStatus::Permitted,
                    licence_expression: Some("CC-BY-4.0".to_owned()),
                    access_partition: "open".to_owned(),
                    full_text_retained: false,
                    policy_note: None,
                },
                RightsSidecarEntry {
                    csl_id: "csl-b".to_owned(),
                    source_observation_id: "obs-b".to_owned(),
                    redistribution_status: RightsRedistributionStatus::Permitted,
                    licence_expression: Some("CC-BY-4.0".to_owned()),
                    access_partition: "open".to_owned(),
                    full_text_retained: false,
                    policy_note: None,
                },
            ],
            lineage: Vec::new(),
            source_records: Vec::new(),
            citation_edges: vec![CitationEdgeSidecarEntry {
                citing_csl_id: "csl-b".to_owned(),
                cited_csl_id: Some("csl-a".to_owned()),
                cited_external_id: None,
                source_observation_id: "obs-b".to_owned(),
                status: CitationEdgeStatus::Observed,
            }],
            affiliations: vec![AffiliationSidecarEntry {
                csl_id: "csl-b".to_owned(),
                author_index: 0,
                author_surface: "Smith, Alex".to_owned(),
                institution_name: "Example University".to_owned(),
                ror_id: None,
                orcid: None,
                country_code: Some("AU".to_owned()),
                source_observation_id: "obs-b".to_owned(),
            }],
            identities: Vec::new(),
        }
    }

    #[test]
    fn csv_export_produces_deterministic_crosswalk_and_losses() -> Result<(), ConsumerInteropError>
    {
        let bib = sample_bibliography()?;
        let sidecars = sample_sidecars(&bib);
        let artifact = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;

        assert_eq!(artifact.format, "asreview_csv");
        assert_eq!(
            artifact.report.profile_version,
            ASREVIEW_CSV_PROFILE_VERSION
        );
        assert_eq!(artifact.report.exported_records, 2);
        assert_eq!(artifact.report.preserved_citation_edges, 0);
        assert_eq!(artifact.report.unresolved_citation_edges, 1);
        assert_eq!(artifact.report.preserved_affiliations, 0);
        assert_eq!(artifact.report.missing_affiliations_records, 1);
        assert!(!artifact.report.canonical_write_permitted);
        assert!(!artifact.report.limitations.is_empty());

        let first_row = artifact.report.crosswalk.first();
        assert_eq!(first_row.map(|row| row.csl_id.as_str()), Some("csl-a"));
        assert_eq!(
            first_row.map(|row| row.consumer_record_id.as_str()),
            Some("asreview-000001")
        );
        let second_row = artifact.report.crosswalk.get(1);
        assert_eq!(second_row.map(|row| row.csl_id.as_str()), Some("csl-b"));
        assert_eq!(
            second_row.map(|row| row.consumer_record_id.as_str()),
            Some("asreview-000002")
        );

        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "csl-b"
                && loss.field_path == "note"
                && loss.disposition == FieldLossDisposition::Omitted
        }));
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "csl-b"
                && loss.field_path == "author"
                && loss.disposition == FieldLossDisposition::Flattened
        }));
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "csl-a"
                && loss.field_path == "type"
                && loss.disposition == FieldLossDisposition::Omitted
        }));
        assert!(artifact.payload.contains("\"Smith, Alex; Org Team\""));
        Ok(())
    }

    #[test]
    fn ris_export_sanitizes_embedded_newlines_and_prevents_injection()
    -> Result<(), ConsumerInteropError> {
        let bib = sample_bibliography()?;
        let sidecars = sample_sidecars(&bib);
        let artifact = export_asreview_ris(&bib, &sidecars, ConsumerExportPolicy::default())?;

        assert_eq!(artifact.format, "asreview_ris");
        assert_eq!(
            artifact.report.profile_version,
            ASREVIEW_RIS_PROFILE_VERSION
        );
        assert!(
            artifact
                .payload
                .contains("TY  - GEN\nID  - asreview-000001\n")
        );
        assert!(artifact.payload.contains("TI  - Second study with break\n"));
        assert!(
            artifact
                .payload
                .contains("AU  - Smith, Alex\nAU  - Org Team\n")
        );
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "csl-b"
                && loss.field_path == "title"
                && loss.disposition == FieldLossDisposition::Flattened
        }));
        Ok(())
    }

    #[test]
    fn label_import_emits_non_canonical_proposals_and_rejects_conflicts()
    -> Result<(), ConsumerInteropError> {
        let bib = sample_bibliography()?;
        let sidecars = sample_sidecars(&bib);
        let artifact = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;

        let csv_ok =
            "RECORD_ID,LABEL_INCLUDED\nasreview-000002,1\nasreview-000001,0\nasreview-000002,1\n";
        let events = import_asreview_labels_csv(
            csv_ok,
            &bib,
            &sidecars,
            &artifact.report.crosswalk,
            "1.6.2",
            "reviewer-1",
            "2026-12-28T00:00:00Z",
        )?;
        assert_eq!(events.len(), 2);
        assert_eq!(events.first().map(|e| e.csl_id.as_str()), Some("csl-a"));
        assert_eq!(events.get(1).map(|e| e.csl_id.as_str()), Some("csl-b"));
        assert!(events.iter().all(|event| {
            !event.canonical_write_permitted
                && event.human_confirmation_required
                && event.kind == ConsumerReturnEventKind::ScreeningLabelProposal
        }));

        let csv_conflict = "record_id,included\nasreview-000001,1\nasreview-000001,0\n";
        assert!(matches!(
            import_asreview_labels_csv(
                csv_conflict,
                &bib,
                &sidecars,
                &artifact.report.crosswalk,
                "1.6.2",
                "reviewer-1",
                "2026-12-28T00:00:00Z",
            ),
            Err(ConsumerInteropError::ConflictingConsumerLabel)
        ));

        let csv_bad_token = "record_id,label\nasreview-000001,maybe\n";
        assert!(matches!(
            import_asreview_labels_csv(
                csv_bad_token,
                &bib,
                &sidecars,
                &artifact.report.crosswalk,
                "1.6.2",
                "reviewer-1",
                "2026-12-28T00:00:00Z",
            ),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));

        let csv_missing_crosswalk = "record_id,label\nasreview-999999,1\n";
        assert!(matches!(
            import_asreview_labels_csv(
                csv_missing_crosswalk,
                &bib,
                &sidecars,
                &artifact.report.crosswalk,
                "1.6.2",
                "reviewer-1",
                "2026-12-28T00:00:00Z",
            ),
            Err(ConsumerInteropError::CrosswalkMismatch)
        ));

        Ok(())
    }
}
