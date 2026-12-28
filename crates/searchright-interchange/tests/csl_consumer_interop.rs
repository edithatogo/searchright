//! Integration tests for Track 40.3–40.6 downstream CSL consumer projections and return verification.

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
    CitationEdgeStatus, ConsumerCrosswalkRow, ConsumerReturnEventKind, CslConsumerReturnEvent,
    CslCorpusSidecars, DownstreamConsumerKind, FieldLossDisposition, IdentityReconciliationStatus,
    IdentitySidecarEntry, LineageSidecarEntry, RightsRedistributionStatus, RightsSidecarEntry,
    SourceRecordSidecarEntry,
};
use searchright_interchange::consumers::asreview::{
    ASREVIEW_CSV_PROFILE_VERSION, ASREVIEW_RIS_PROFILE_VERSION, export_asreview_csv,
    export_asreview_ris, import_asreview_labels_csv,
};
use searchright_interchange::consumers::bibliometrics::{
    BIBLIOMETRIX_PROFILE_VERSION, VOSVIEWER_PROFILE_VERSION, export_bibliometrix_csv,
    export_vosviewer_json,
};
use searchright_interchange::consumers::pybibx::{
    PYBIBX_NEUTRAL_PROFILE_VERSION, PybibxProfile, export_pybibx,
};
use searchright_interchange::consumers::{
    ConsumerExportPolicy, ConsumerInteropError, verify_consumer_return_event,
};
use searchright_interchange::csl_corpus::{CslBibliography, canonical_csl_bibliography};
use serde_json::Value;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn two_item_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    // Provide `"b"` before `"a"` to also exercise canonical ID sorting.
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "id": "b",
                "type": "paper-conference",
                "title": "Second study\nTY  - JOUR\r\nER  - ",
                "issued": {"date-parts": [[2024]]}
            },
            {
                "id": "a",
                "type": "article-journal",
                "title": "First study",
                "abstract": "Abstract for A\nwith line break",
                "author": [
                    {"family": "Ada", "given": "Example"},
                    {"literal": "Consortium Group"}
                ],
                "issued": {"date-parts": [[2023]]},
                "container-title": "Journal of Evidence",
                "DOI": "10.1000/study-a",
                "PMID": "987654",
                "URL": "https://example.org/a",
                "publisher": "Neutral Press"
            }
        ]"#,
    )?;
    Ok(bib)
}

fn two_item_sidecars(bib: &CslBibliography) -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-interop-001".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public-test".to_owned(),
                full_text_retained: false,
                policy_note: Some("Permitted synthetic fixture.".to_owned()),
            },
            RightsSidecarEntry {
                csl_id: "b".to_owned(),
                source_observation_id: "obs-b".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC0-1.0".to_owned()),
                access_partition: "public-test".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
        ],
        lineage: vec![
            LineageSidecarEntry {
                csl_id: "a".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-a".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-27T00:00:00Z".to_owned(),
                transform_note: None,
            },
            LineageSidecarEntry {
                csl_id: "b".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-b".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-27T00:00:00Z".to_owned(),
                transform_note: None,
            },
        ],
        source_records: vec![
            SourceRecordSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a".to_owned(),
                source_receipt_id: "rcpt-a".to_owned(),
                provider_id: "synthetic".to_owned(),
                native_id: "nat-a".to_owned(),
                raw_payload_digest:
                    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                        .to_owned(),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
            SourceRecordSidecarEntry {
                csl_id: "b".to_owned(),
                source_observation_id: "obs-b".to_owned(),
                source_receipt_id: "rcpt-b".to_owned(),
                provider_id: "synthetic".to_owned(),
                native_id: "nat-b".to_owned(),
                raw_payload_digest:
                    "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                        .to_owned(),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
        ],
        citation_edges: vec![
            CitationEdgeSidecarEntry {
                citing_csl_id: "a".to_owned(),
                cited_csl_id: Some("b".to_owned()),
                cited_external_id: None,
                source_observation_id: "obs-a".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "a".to_owned(),
                cited_csl_id: None,
                cited_external_id: Some("doi:10.1000/external-cited".to_owned()),
                source_observation_id: "obs-a".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
        ],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "a".to_owned(),
            author_index: 0,
            author_surface: "Ada, Example".to_owned(),
            institution_name: "Open Science Institute".to_owned(),
            ror_id: Some("https://ror.org/000000000".to_owned()),
            orcid: None,
            country_code: Some("AU".to_owned()),
            source_observation_id: "obs-a".to_owned(),
        }],
        identities: vec![IdentitySidecarEntry {
            csl_id: "a".to_owned(),
            source_system: "synthetic".to_owned(),
            external_id: "nat-a".to_owned(),
            reconciliation_owner: "searchright_local".to_owned(),
            status: IdentityReconciliationStatus::Exact,
        }],
    }
}

#[test]
fn track_40_3_asreview_csv_and_ris_exports_are_deterministic_and_non_canonical() -> TestResult {
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);

    let csv_first = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let csv_second = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    assert_eq!(csv_first, csv_second);
    assert_eq!(csv_first.format, "asreview_csv");
    assert_eq!(csv_first.report.consumer, DownstreamConsumerKind::Asreview);
    assert_eq!(
        csv_first.report.profile_version,
        ASREVIEW_CSV_PROFILE_VERSION
    );
    assert!(!csv_first.report.canonical_write_permitted);
    assert_eq!(csv_first.report.exported_records, 2);
    assert_eq!(csv_first.report.preserved_citation_edges, 0);
    assert_eq!(csv_first.report.unresolved_citation_edges, 2);
    assert_eq!(csv_first.report.preserved_affiliations, 0);
    assert_eq!(csv_first.report.missing_affiliations_records, 1);

    assert_eq!(
        csv_first.report.crosswalk,
        vec![
            ConsumerCrosswalkRow {
                csl_id: "a".to_owned(),
                consumer_record_id: "asreview-000001".to_owned(),
                bibliography_revision: bib.revision.clone(),
            },
            ConsumerCrosswalkRow {
                csl_id: "b".to_owned(),
                consumer_record_id: "asreview-000002".to_owned(),
                bibliography_revision: bib.revision.clone(),
            },
        ]
    );

    assert!(csv_first.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "publisher"
            && loss.disposition == FieldLossDisposition::Omitted
    }));
    assert!(csv_first.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "author"
            && loss.disposition == FieldLossDisposition::Flattened
    }));
    assert!(csv_first.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "type"
            && loss.disposition == FieldLossDisposition::Omitted
    }));
    assert!(csv_first.report.losses.iter().any(|loss| {
        loss.csl_id == "b"
            && loss.field_path == "type"
            && loss.disposition == FieldLossDisposition::Omitted
    }));

    let mut csv_reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_first.payload.as_bytes());
    let headers: Vec<String> = csv_reader.headers()?.iter().map(str::to_owned).collect();
    assert_eq!(
        headers,
        vec![
            "record_id",
            "title",
            "abstract",
            "authors",
            "year",
            "doi",
            "journal",
            "pmid",
            "url",
        ]
    );
    let csv_rows: Vec<csv::StringRecord> = csv_reader.records().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(csv_rows.len(), 2);
    assert_eq!(
        csv_rows.first().and_then(|row| row.get(0)),
        Some("asreview-000001")
    );
    assert_eq!(
        csv_rows.first().and_then(|row| row.get(3)),
        Some("Ada, Example; Consortium Group")
    );
    assert_eq!(
        csv_rows.get(1).and_then(|row| row.get(0)),
        Some("asreview-000002")
    );

    let ris_first = export_asreview_ris(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let ris_second = export_asreview_ris(&bib, &sidecars, ConsumerExportPolicy::default())?;
    assert_eq!(ris_first, ris_second);
    assert_eq!(ris_first.format, "asreview_ris");
    assert_eq!(
        ris_first.report.profile_version,
        ASREVIEW_RIS_PROFILE_VERSION
    );
    assert!(!ris_first.report.canonical_write_permitted);
    assert_eq!(ris_first.report.missing_affiliations_records, 1);
    assert_eq!(ris_first.report.crosswalk, csv_first.report.crosswalk);
    assert!(ris_first.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "publisher"
            && loss.disposition == FieldLossDisposition::Omitted
    }));
    assert!(ris_first.report.losses.iter().any(|loss| {
        loss.csl_id == "b"
            && loss.field_path == "type"
            && loss.disposition == FieldLossDisposition::Flattened
    }));
    assert!(ris_first.report.losses.iter().any(|loss| {
        loss.csl_id == "b"
            && loss.field_path == "title"
            && loss.disposition == FieldLossDisposition::Flattened
    }));
    assert!(ris_first.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "abstract"
            && loss.disposition == FieldLossDisposition::Flattened
    }));

    // Every non-empty RIS line must have a clean 2-letter tag followed by `  - `,
    // and embedded newlines must not inject extra `TY` or `ER` lines.
    let mut ty_count = 0_usize;
    let mut er_count = 0_usize;
    for line in ris_first.payload.lines() {
        if line.is_empty() {
            continue;
        }
        let (tag, _value) = line
            .split_once("  - ")
            .ok_or("RIS line missing tag separator `  - `")?;
        assert_eq!(tag.len(), 2, "unexpected RIS tag length: {tag}");
        assert!(
            tag.bytes().all(|byte| byte.is_ascii_uppercase()),
            "RIS tag must be uppercase ASCII: {tag}"
        );
        if tag == "TY" {
            ty_count = ty_count.saturating_add(1);
        } else if tag == "ER" {
            er_count = er_count.saturating_add(1);
        }
    }
    assert_eq!(ty_count, 2);
    assert_eq!(er_count, 2);
    assert!(
        ris_first
            .payload
            .contains("TI  - Second study TY  - JOUR ER  - \n")
    );
    assert!(
        ris_first
            .payload
            .contains("AB  - Abstract for A with line break\n")
    );

    Ok(())
}

#[test]
fn track_40_3_asreview_label_import_positive_and_negative_cases() -> TestResult {
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);
    let csv_export = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;

    // Valid CSV + idempotent duplicate row for asreview-000001.
    let valid_labels = "\
record_id,label_included
asreview-000002,0
asreview-000001,1
asreview-000001,1
";
    let events = import_asreview_labels_csv(
        valid_labels,
        &bib,
        &sidecars,
        &csv_export.report.crosswalk,
        "asreview-1.6.2",
        "reviewer:alice",
        "2026-12-28T00:00:00Z",
    )?;
    assert_eq!(events.len(), 2);
    for event in &events {
        assert_eq!(event.kind, ConsumerReturnEventKind::ScreeningLabelProposal);
        assert!(!event.canonical_write_permitted);
        assert!(event.human_confirmation_required);
        verify_consumer_return_event(event, &bib, &sidecars, &csv_export.report.crosswalk)?;
    }
    assert_eq!(events.first().map(|e| e.csl_id.as_str()), Some("a"));
    assert!(
        events
            .first()
            .is_some_and(|e| e.summary.contains("'included'"))
    );
    assert_eq!(events.get(1).map(|e| e.csl_id.as_str()), Some("b"));
    assert!(
        events
            .get(1)
            .is_some_and(|e| e.summary.contains("'excluded'"))
    );

    // Conflicting duplicate labels -> ConflictingConsumerLabel.
    let conflicting_labels = "\
record_id,label_included
asreview-000001,1
asreview-000001,0
";
    assert!(matches!(
        import_asreview_labels_csv(
            conflicting_labels,
            &bib,
            &sidecars,
            &csv_export.report.crosswalk,
            "asreview-1.6.2",
            "reviewer:alice",
            "2026-12-28T00:00:00Z",
        ),
        Err(ConsumerInteropError::ConflictingConsumerLabel)
    ));

    // Unknown consumer record ID -> CrosswalkMismatch.
    let unknown_id = "\
record_id,label_included
asreview-999999,1
";
    assert!(matches!(
        import_asreview_labels_csv(
            unknown_id,
            &bib,
            &sidecars,
            &csv_export.report.crosswalk,
            "asreview-1.6.2",
            "reviewer:alice",
            "2026-12-28T00:00:00Z",
        ),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    // Invalid label token -> MalformedConsumerInput.
    let bad_token = "\
record_id,label_included
asreview-000001,uncertain
";
    assert!(matches!(
        import_asreview_labels_csv(
            bad_token,
            &bib,
            &sidecars,
            &csv_export.report.crosswalk,
            "asreview-1.6.2",
            "reviewer:alice",
            "2026-12-28T00:00:00Z",
        ),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    Ok(())
}

#[test]
fn track_40_4_pybibx_neutral_json_and_impersonation_refusal() -> TestResult {
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);

    let artifact = export_pybibx(
        &bib,
        &sidecars,
        PybibxProfile::NeutralJson,
        ConsumerExportPolicy::default(),
    )?;
    assert_eq!(artifact.format, "pybibx_neutral_json");
    assert_eq!(artifact.report.consumer, DownstreamConsumerKind::Pybibx);
    assert_eq!(
        artifact.report.profile_version,
        PYBIBX_NEUTRAL_PROFILE_VERSION
    );
    assert!(!artifact.report.canonical_write_permitted);
    assert_eq!(artifact.report.exported_records, 2);
    assert_eq!(artifact.report.preserved_citation_edges, 1);
    assert_eq!(artifact.report.unresolved_citation_edges, 1);
    assert_eq!(artifact.report.preserved_affiliations, 1);
    assert_eq!(artifact.report.missing_affiliations_records, 1);

    let doc: Value = serde_json::from_str(&artifact.payload)?;
    assert_eq!(
        doc.get("source_origin").and_then(Value::as_str),
        Some("searchright_neutral_csl")
    );
    let records = doc
        .get("records")
        .and_then(Value::as_array)
        .ok_or("pybibx payload missing records array")?;
    assert_eq!(records.len(), 2);

    let rec_a = records.first().ok_or("missing record a")?;
    assert_eq!(rec_a.get("csl_id").and_then(Value::as_str), Some("a"));
    assert_eq!(
        rec_a.get("source_origin").and_then(Value::as_str),
        Some("searchright_neutral_csl")
    );
    assert_eq!(
        rec_a
            .get("citation_counts_by_source")
            .and_then(Value::as_object)
            .map(serde_json::Map::len),
        Some(0)
    );
    let aff_a = rec_a
        .get("affiliations")
        .and_then(Value::as_array)
        .ok_or("record a affiliations should be an array")?;
    assert_eq!(aff_a.len(), 1);
    let edges_a = rec_a
        .get("citation_edges")
        .and_then(Value::as_array)
        .ok_or("record a citation_edges should be an array")?;
    assert_eq!(edges_a.len(), 2);
    assert!(
        edges_a
            .iter()
            .any(|edge| edge.get("cited_csl_id").and_then(Value::as_str) == Some("b"))
    );
    assert!(edges_a.iter().any(|edge| {
        edge.get("cited_external_id").and_then(Value::as_str) == Some("doi:10.1000/external-cited")
    }));

    let rec_b = records.get(1).ok_or("missing record b")?;
    assert_eq!(rec_b.get("csl_id").and_then(Value::as_str), Some("b"));
    assert_eq!(
        rec_b.get("source_origin").and_then(Value::as_str),
        Some("searchright_neutral_csl")
    );
    assert_eq!(
        rec_b
            .get("citation_counts_by_source")
            .and_then(Value::as_object)
            .map(serde_json::Map::len),
        Some(0)
    );
    assert_eq!(rec_b.get("affiliations"), Some(&Value::Null));
    assert_eq!(rec_b.get("citation_edges"), Some(&Value::Null));

    // Fail-closed rejection of source impersonation profiles.
    for forbidden in [
        PybibxProfile::ImpersonateScopus,
        PybibxProfile::ImpersonateWos,
        PybibxProfile::ImpersonateOpenAlex,
    ] {
        assert!(matches!(
            export_pybibx(&bib, &sidecars, forbidden, ConsumerExportPolicy::default()),
            Err(ConsumerInteropError::UnsupportedProfile(_))
        ));
    }

    Ok(())
}

#[test]
fn track_40_5_bibliometrix_csv_export_handles_na_and_edges() -> TestResult {
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);

    let artifact = export_bibliometrix_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    assert_eq!(artifact.format, "bibliometrix_csv");
    assert_eq!(
        artifact.report.consumer,
        DownstreamConsumerKind::Bibliometrix
    );
    assert_eq!(
        artifact.report.profile_version,
        BIBLIOMETRIX_PROFILE_VERSION
    );
    assert!(!artifact.report.canonical_write_permitted);
    assert_eq!(artifact.report.exported_records, 2);
    assert_eq!(artifact.report.preserved_citation_edges, 1);
    assert_eq!(artifact.report.unresolved_citation_edges, 1);
    assert_eq!(artifact.report.preserved_affiliations, 1);
    assert_eq!(artifact.report.missing_affiliations_records, 1);

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(artifact.payload.as_bytes());
    let headers: Vec<String> = reader.headers()?.iter().map(str::to_owned).collect();
    assert_eq!(
        headers,
        vec!["csl_id", "AU", "TI", "SO", "PY", "DI", "AB", "C1", "CR"]
    );
    let rows: Vec<csv::StringRecord> = reader.records().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(rows.len(), 2);

    let row_a = rows.first().ok_or("missing row a")?;
    assert_eq!(row_a.get(0), Some("a"));
    assert_eq!(row_a.get(7), Some("Open Science Institute [Ada, Example]"));
    assert_eq!(row_a.get(8), Some("doi:10.1000/external-cited; csl:b"));

    let row_b = rows.get(1).ok_or("missing row b")?;
    assert_eq!(row_b.get(0), Some("b"));
    assert_eq!(row_b.get(7), Some("NA"));
    assert_eq!(row_b.get(8), Some("NA"));

    assert!(artifact.report.losses.iter().any(|loss| {
        loss.csl_id == "b"
            && loss.field_path == "/affiliations"
            && loss.disposition == FieldLossDisposition::MissingExplicit
    }));
    assert!(artifact.report.losses.iter().any(|loss| {
        loss.csl_id == "b"
            && loss.field_path == "/citation_edges"
            && loss.disposition == FieldLossDisposition::MissingExplicit
    }));

    Ok(())
}

#[test]
fn track_40_5_vosviewer_json_export_and_link_strength_aggregation() -> TestResult {
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);

    let artifact = export_vosviewer_json(&bib, &sidecars, ConsumerExportPolicy::default())?;
    assert_eq!(artifact.format, "vosviewer_json");
    assert_eq!(artifact.report.consumer, DownstreamConsumerKind::Vosviewer);
    assert_eq!(artifact.report.profile_version, VOSVIEWER_PROFILE_VERSION);
    assert!(!artifact.report.canonical_write_permitted);
    assert_eq!(artifact.report.exported_records, 2);
    assert_eq!(artifact.report.preserved_citation_edges, 1);
    assert_eq!(artifact.report.unresolved_citation_edges, 1);
    assert_eq!(artifact.report.preserved_affiliations, 1);
    assert_eq!(artifact.report.missing_affiliations_records, 1);

    let doc: Value = serde_json::from_str(&artifact.payload)?;
    let network = doc
        .get("network")
        .ok_or("vosviewer payload missing network object")?;
    let items = network
        .get("items")
        .and_then(Value::as_array)
        .ok_or("vosviewer network missing items")?;
    assert_eq!(items.len(), 2);

    let item_1 = items.first().ok_or("missing item 1")?;
    assert_eq!(item_1.get("id").and_then(Value::as_u64), Some(1));
    assert_eq!(item_1.get("csl_id").and_then(Value::as_str), Some("a"));
    assert_eq!(
        item_1.get("affiliations_count").and_then(Value::as_u64),
        Some(1)
    );

    let item_2 = items.get(1).ok_or("missing item 2")?;
    assert_eq!(item_2.get("id").and_then(Value::as_u64), Some(2));
    assert_eq!(item_2.get("csl_id").and_then(Value::as_str), Some("b"));
    assert_eq!(item_2.get("affiliations_count"), Some(&Value::Null));

    let links = network
        .get("links")
        .and_then(Value::as_array)
        .ok_or("vosviewer network missing links")?;
    assert_eq!(links.len(), 1);
    let link = links.first().ok_or("missing link")?;
    assert_eq!(link.get("source_id").and_then(Value::as_u64), Some(1));
    assert_eq!(link.get("target_id").and_then(Value::as_u64), Some(2));
    assert_eq!(link.get("strength").and_then(Value::as_u64), Some(1));

    assert!(artifact.report.losses.iter().any(|loss| {
        loss.csl_id == "a"
            && loss.field_path == "/citation_edges"
            && loss.disposition == FieldLossDisposition::Unsupported
    }));

    // Verify strength aggregates to 2 when two distinct observations report (a -> b).
    let mut two_obs_sidecars = sidecars;
    two_obs_sidecars
        .citation_edges
        .push(CitationEdgeSidecarEntry {
            citing_csl_id: "a".to_owned(),
            cited_csl_id: Some("b".to_owned()),
            cited_external_id: None,
            source_observation_id: "obs-a-second".to_owned(),
            status: CitationEdgeStatus::Observed,
        });
    let aggregated =
        export_vosviewer_json(&bib, &two_obs_sidecars, ConsumerExportPolicy::default())?;
    assert_eq!(aggregated.report.preserved_citation_edges, 2);
    assert_eq!(aggregated.report.unresolved_citation_edges, 1);

    let agg_doc: Value = serde_json::from_str(&aggregated.payload)?;
    let agg_links = agg_doc
        .get("network")
        .and_then(|n| n.get("links"))
        .and_then(Value::as_array)
        .ok_or("missing aggregated links")?;
    assert_eq!(agg_links.len(), 1);
    assert_eq!(
        agg_links
            .first()
            .and_then(|l| l.get("strength"))
            .and_then(Value::as_u64),
        Some(2)
    );

    Ok(())
}

#[test]
fn track_40_6_canonical_bibliography_is_byte_identical_across_all_exports_and_import() -> TestResult
{
    let bib = two_item_bibliography()?;
    let sidecars = two_item_sidecars(&bib);
    let initial_revision = bib.revision.clone();
    let initial_bytes = serde_json::to_vec(&bib.references)?;

    let asreview_csv = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let _asreview_ris = export_asreview_ris(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let _pybibx = export_pybibx(
        &bib,
        &sidecars,
        PybibxProfile::NeutralJson,
        ConsumerExportPolicy::default(),
    )?;
    let _bibliometrix = export_bibliometrix_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let _vosviewer = export_vosviewer_json(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let _events = import_asreview_labels_csv(
        "record_id,label_included\nasreview-000001,1\nasreview-000002,0\n",
        &bib,
        &sidecars,
        &asreview_csv.report.crosswalk,
        "asreview-1.6.2",
        "reviewer:alice",
        "2026-12-28T00:00:00Z",
    )?;

    assert_eq!(bib.revision, initial_revision);
    assert_eq!(serde_json::to_vec(&bib.references)?, initial_bytes);

    Ok(())
}

#[test]
fn track_40_6_example_fixtures_and_return_event_negative_guards() -> TestResult {
    let bib = canonical_csl_bibliography(r#"[{"id":"a","type":"report"}]"#)?;
    let sidecars: CslCorpusSidecars = serde_json::from_str(include_str!(
        "../../../contracts/examples/csl-corpus-sidecars.json"
    ))?;
    let event: CslConsumerReturnEvent = serde_json::from_str(include_str!(
        "../../../contracts/examples/csl-consumer-return-event.json"
    ))?;
    let crosswalk = vec![ConsumerCrosswalkRow {
        csl_id: "a".to_owned(),
        consumer_record_id: "sr-asreview-0001".to_owned(),
        bibliography_revision: bib.revision.clone(),
    }];

    verify_consumer_return_event(&event, &bib, &sidecars, &crosswalk)?;

    // canonical_write_permitted: true must be rejected.
    let mut write_attempt = event.clone();
    write_attempt.canonical_write_permitted = true;
    assert!(matches!(
        verify_consumer_return_event(&write_attempt, &bib, &sidecars, &crosswalk),
        Err(ConsumerInteropError::Contract(_))
    ));

    // human_confirmation_required: false must be rejected for ScreeningLabelProposal.
    let mut unconfirmed_label = event.clone();
    unconfirmed_label.human_confirmation_required = false;
    assert!(matches!(
        verify_consumer_return_event(&unconfirmed_label, &bib, &sidecars, &crosswalk),
        Err(ConsumerInteropError::Contract(_))
    ));

    // human_confirmation_required: false must also be rejected for MetadataCorrectionProposal.
    let mut unconfirmed_correction = event.clone();
    unconfirmed_correction.kind = ConsumerReturnEventKind::MetadataCorrectionProposal;
    unconfirmed_correction.human_confirmation_required = false;
    assert!(matches!(
        verify_consumer_return_event(&unconfirmed_correction, &bib, &sidecars, &crosswalk),
        Err(ConsumerInteropError::Contract(_))
    ));

    // Stale bibliography_revision rejected.
    let mut stale_bib_rev = event.clone();
    stale_bib_rev.bibliography_revision = format!("blake3:{}", "0".repeat(64));
    assert!(matches!(
        verify_consumer_return_event(&stale_bib_rev, &bib, &sidecars, &crosswalk),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // Stale corpus_revision rejected.
    let mut stale_corpus_rev = event.clone();
    stale_corpus_rev.corpus_revision = format!("blake3:{}", "f".repeat(64));
    assert!(matches!(
        verify_consumer_return_event(&stale_corpus_rev, &bib, &sidecars, &crosswalk),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // Crosswalk ID drift: wrong consumer_record_id.
    let wrong_consumer_crosswalk = vec![ConsumerCrosswalkRow {
        csl_id: "a".to_owned(),
        consumer_record_id: "sr-asreview-9999".to_owned(),
        bibliography_revision: bib.revision.clone(),
    }];
    assert!(matches!(
        verify_consumer_return_event(&event, &bib, &sidecars, &wrong_consumer_crosswalk),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    // Crosswalk ID drift: wrong csl_id.
    let wrong_csl_crosswalk = vec![ConsumerCrosswalkRow {
        csl_id: "other-id".to_owned(),
        consumer_record_id: "sr-asreview-0001".to_owned(),
        bibliography_revision: bib.revision.clone(),
    }];
    assert!(matches!(
        verify_consumer_return_event(&event, &bib, &sidecars, &wrong_csl_crosswalk),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    Ok(())
}

#[test]
fn track_40_6_default_deny_rights_enforcement_and_redaction() -> TestResult {
    let secret_id = "secret-record-id-xyz-999";
    let bib = canonical_csl_bibliography(&format!(
        r#"[{{"id":"{secret_id}","type":"article-journal","title":"Protected study"}}]"#
    ))?;

    let base_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-rights-check".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: Vec::new(),
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    // Missing rights classification must fail closed with MissingRightsClassification
    // and never echo raw record IDs.
    let missing_checks = [
        export_asreview_csv(&bib, &base_sidecars, ConsumerExportPolicy::default()),
        export_asreview_ris(&bib, &base_sidecars, ConsumerExportPolicy::default()),
        export_pybibx(
            &bib,
            &base_sidecars,
            PybibxProfile::NeutralJson,
            ConsumerExportPolicy::default(),
        ),
        export_bibliometrix_csv(&bib, &base_sidecars, ConsumerExportPolicy::default()),
        export_vosviewer_json(&bib, &base_sidecars, ConsumerExportPolicy::default()),
    ];
    for result in missing_checks {
        let err = result.err().ok_or("expected MissingRightsClassification")?;
        assert!(matches!(
            err,
            ConsumerInteropError::MissingRightsClassification
        ));
        assert!(
            !err.to_string().contains(secret_id),
            "error message leaked raw record ID: {err}"
        );
    }

    // All non-Permitted statuses must fail closed with RestrictedRecord and never echo raw IDs.
    for status in [
        RightsRedistributionStatus::Restricted,
        RightsRedistributionStatus::ReferenceOnly,
        RightsRedistributionStatus::ReviewRequired,
        RightsRedistributionStatus::Unknown,
    ] {
        let mut restricted_sidecars = base_sidecars.clone();
        restricted_sidecars.rights.push(RightsSidecarEntry {
            csl_id: secret_id.to_owned(),
            source_observation_id: "obs-secret".to_owned(),
            redistribution_status: status,
            licence_expression: None,
            access_partition: "restricted".to_owned(),
            full_text_retained: false,
            policy_note: None,
        });

        let results = [
            export_asreview_csv(&bib, &restricted_sidecars, ConsumerExportPolicy::default()),
            export_asreview_ris(&bib, &restricted_sidecars, ConsumerExportPolicy::default()),
            export_pybibx(
                &bib,
                &restricted_sidecars,
                PybibxProfile::NeutralJson,
                ConsumerExportPolicy::default(),
            ),
            export_bibliometrix_csv(&bib, &restricted_sidecars, ConsumerExportPolicy::default()),
            export_vosviewer_json(&bib, &restricted_sidecars, ConsumerExportPolicy::default()),
        ];
        for result in results {
            let err = result.err().ok_or("expected RestrictedRecord")?;
            assert!(matches!(err, ConsumerInteropError::RestrictedRecord));
            assert!(
                !err.to_string().contains(secret_id),
                "error message leaked raw record ID: {err}"
            );
        }
    }

    Ok(())
}
