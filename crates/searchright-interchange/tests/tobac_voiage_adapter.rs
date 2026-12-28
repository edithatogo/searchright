//! Integration tests for Track 44.3 neutral `tobac` / `voiage` analytics handoff adapter.

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
    CitationEdgeStatus, ConsumerCrosswalkRow, CslCorpusSidecars, DownstreamConsumerKind,
    FieldLossDisposition, IdentityReconciliationStatus, IdentitySidecarEntry, LineageSidecarEntry,
    RightsRedistributionStatus, RightsSidecarEntry, SourceRecordSidecarEntry,
};
use searchright_interchange::consumers::tobac_voiage::{
    AnalyticsHandoffOptions, DownstreamAnalyticsTarget, NeutralAnalyticsRecord,
    TOBAC_VOIAGE_PROFILE_VERSION, TobacVoiageHandoffPayload, export_tobac_voiage_handoff,
};
use searchright_interchange::consumers::{ConsumerExportPolicy, ConsumerInteropError};
use searchright_interchange::csl_corpus::{CslBibliography, canonical_csl_bibliography};
use serde_json::Value;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sample_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "id": "a",
                "type": "article-journal",
                "title": "First study",
                "abstract": "Abstract for A",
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
            },
            {
                "id": "b",
                "type": "paper-conference",
                "title": "Second study",
                "issued": {"date-parts": [[2024]]}
            }
        ]"#,
    )?;
    Ok(bib)
}

fn reordered_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "issued": {"date-parts": [[2024]]},
                "title": "Second study",
                "type": "paper-conference",
                "id": "b"
            },
            {
                "publisher": "Neutral Press",
                "URL": "https://example.org/a",
                "PMID": "987654",
                "DOI": "10.1000/study-a",
                "container-title": "Journal of Evidence",
                "issued": {"date-parts": [[2023]]},
                "author": [
                    {"given": "Example", "family": "Ada"},
                    {"literal": "Consortium Group"}
                ],
                "abstract": "Abstract for A",
                "title": "First study",
                "type": "article-journal",
                "id": "a"
            }
        ]"#,
    )?;
    Ok(bib)
}

fn sample_sidecars(bib: &CslBibliography) -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-tobac-voiage-001".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a-1".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "partition-z".to_owned(),
                full_text_retained: false,
                policy_note: Some("Permitted synthetic fixture.".to_owned()),
            },
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a-2".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "partition-a".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a-3".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "partition-z".to_owned(),
                full_text_retained: false,
                policy_note: None,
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
                source_observation_id: "obs-a-1".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
            LineageSidecarEntry {
                csl_id: "b".to_owned(),
                field_path: "/title".to_owned(),
                source_observation_id: "obs-b".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "synthetic".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
        ],
        source_records: vec![
            SourceRecordSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a-1".to_owned(),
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
                source_observation_id: "obs-a-1".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "a".to_owned(),
                cited_csl_id: None,
                cited_external_id: Some("doi:10.1000/external-cited".to_owned()),
                source_observation_id: "obs-a-2".to_owned(),
                status: CitationEdgeStatus::Unresolved,
            },
        ],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "a".to_owned(),
            author_index: 0,
            author_surface: "Ada, Example".to_owned(),
            institution_name: "Open Science Institute".to_owned(),
            ror_id: None,
            orcid: None,
            country_code: Some("AU".to_owned()),
            source_observation_id: "obs-a-1".to_owned(),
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
fn track_44_3_exports_neutral_tobac_and_voiage_handoffs() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);

    for (target, expected_format, expected_prefix) in [
        (
            DownstreamAnalyticsTarget::Tobac,
            "tobac_neutral_handoff_json",
            "tobac",
        ),
        (
            DownstreamAnalyticsTarget::Voiage,
            "voiage_neutral_handoff_json",
            "voiage",
        ),
    ] {
        let artifact = export_tobac_voiage_handoff(
            &bib,
            &sidecars,
            target,
            AnalyticsHandoffOptions::default(),
        )?;

        assert_eq!(artifact.format, expected_format);
        assert!(artifact.payload_digest.starts_with("blake3:"));
        assert_eq!(artifact.payload_digest.len(), 71);
        assert_eq!(artifact.report.consumer, DownstreamConsumerKind::GenericCsl);
        assert_eq!(
            artifact.report.profile_version,
            TOBAC_VOIAGE_PROFILE_VERSION
        );
        assert_eq!(artifact.report.corpus_id, sidecars.corpus_id);
        assert_eq!(artifact.report.bibliography_revision, bib.revision);
        assert!(!artifact.report.canonical_write_permitted);
        assert_eq!(artifact.report.exported_records, 2);
        assert_eq!(artifact.report.preserved_citation_edges, 1);
        assert_eq!(artifact.report.unresolved_citation_edges, 1);
        assert_eq!(artifact.report.preserved_affiliations, 1);
        assert_eq!(artifact.report.missing_affiliations_records, 1);

        assert_eq!(
            artifact.report.crosswalk,
            vec![
                ConsumerCrosswalkRow {
                    csl_id: "a".to_owned(),
                    consumer_record_id: format!("{expected_prefix}-000001"),
                    bibliography_revision: bib.revision.clone(),
                },
                ConsumerCrosswalkRow {
                    csl_id: "b".to_owned(),
                    consumer_record_id: format!("{expected_prefix}-000002"),
                    bibliography_revision: bib.revision.clone(),
                },
            ]
        );

        let typed: TobacVoiageHandoffPayload = serde_json::from_str(&artifact.payload)?;
        assert_eq!(typed.profile_version, TOBAC_VOIAGE_PROFILE_VERSION);
        assert_eq!(typed.target, target);
        assert_eq!(typed.corpus_id, sidecars.corpus_id);
        assert_eq!(typed.bibliography_revision, bib.revision);
        assert_eq!(typed.corpus_revision, artifact.report.corpus_revision);
        assert!(!typed.canonical_write_permitted);
        assert!(!typed.invented_effect_or_rob_calculation);
        assert!(!typed.voi_calculation_performed);
        assert!(!typed.ownership_boundary_note.trim().is_empty());

        let expected_records = vec![
            NeutralAnalyticsRecord {
                csl_id: "a".to_owned(),
                consumer_record_id: format!("{expected_prefix}-000001"),
                csl_type: "article-journal".to_owned(),
                title: Some("First study".to_owned()),
                authors: vec!["Ada, Example".to_owned(), "Consortium Group".to_owned()],
                year: Some(2023),
                container_title: Some("Journal of Evidence".to_owned()),
                doi: Some("10.1000/study-a".to_owned()),
                pmid: Some("987654".to_owned()),
                url: Some("https://example.org/a".to_owned()),
                access_partitions: vec!["partition-a".to_owned(), "partition-z".to_owned()],
                citation_edge_count: Some(2),
                affiliation_count: Some(1),
            },
            NeutralAnalyticsRecord {
                csl_id: "b".to_owned(),
                consumer_record_id: format!("{expected_prefix}-000002"),
                csl_type: "paper-conference".to_owned(),
                title: Some("Second study".to_owned()),
                authors: Vec::new(),
                year: Some(2024),
                container_title: None,
                doi: None,
                pmid: None,
                url: None,
                access_partitions: vec!["public-test".to_owned()],
                citation_edge_count: None,
                affiliation_count: None,
            },
        ];
        assert_eq!(typed.records, expected_records);

        // Verify raw JSON emits explicit `null` (not `0`) for unobserved counts and false boundary flags.
        let raw_doc: Value = serde_json::from_str(&artifact.payload)?;
        assert_eq!(
            raw_doc.get("invented_effect_or_rob_calculation"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            raw_doc.get("voi_calculation_performed"),
            Some(&Value::Bool(false))
        );
        assert_eq!(
            raw_doc.get("canonical_write_permitted"),
            Some(&Value::Bool(false))
        );
        let raw_records = raw_doc
            .get("records")
            .and_then(Value::as_array)
            .ok_or("handoff payload missing records array")?;
        let raw_b = raw_records.get(1).ok_or("missing record b in raw JSON")?;
        assert_eq!(raw_b.get("citation_edge_count"), Some(&Value::Null));
        assert_eq!(raw_b.get("affiliation_count"), Some(&Value::Null));

        // Verify explicit MissingExplicit and Omitted loss entries.
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "b"
                && loss.field_path == "citation_edges"
                && loss.disposition == FieldLossDisposition::MissingExplicit
        }));
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "b"
                && loss.field_path == "affiliations"
                && loss.disposition == FieldLossDisposition::MissingExplicit
        }));
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "a"
                && loss.field_path == "abstract"
                && loss.disposition == FieldLossDisposition::Omitted
        }));
        assert!(artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "a"
                && loss.field_path == "publisher"
                && loss.disposition == FieldLossDisposition::Omitted
        }));
        assert!(!artifact.report.losses.iter().any(|loss| {
            loss.csl_id == "a"
                && (loss.field_path == "citation_edges" || loss.field_path == "affiliations")
                && loss.disposition == FieldLossDisposition::MissingExplicit
        }));
    }

    Ok(())
}

#[test]
fn track_44_3_export_is_deterministic_under_reordered_inputs() -> TestResult {
    let bib_a = sample_bibliography()?;
    let sidecars_a = sample_sidecars(&bib_a);

    let bib_b = reordered_bibliography()?;
    let mut sidecars_b = sample_sidecars(&bib_b);
    sidecars_b.rights.reverse();
    sidecars_b.lineage.reverse();
    sidecars_b.source_records.reverse();
    sidecars_b.citation_edges.reverse();
    sidecars_b.affiliations.reverse();
    sidecars_b.identities.reverse();

    for target in [
        DownstreamAnalyticsTarget::Tobac,
        DownstreamAnalyticsTarget::Voiage,
    ] {
        let first = export_tobac_voiage_handoff(
            &bib_a,
            &sidecars_a,
            target,
            AnalyticsHandoffOptions::default(),
        )?;
        let second = export_tobac_voiage_handoff(
            &bib_b,
            &sidecars_b,
            target,
            AnalyticsHandoffOptions::default(),
        )?;
        assert_eq!(first, second);
    }

    Ok(())
}

#[test]
fn track_44_3_refuses_effect_rob_and_voi_computation_requests_before_corpus_check() -> TestResult {
    let bib = sample_bibliography()?;
    // Intentionally supply empty/unclassified sidecars to prove the computation refusal
    // triggers before inspecting corpus rights or revisions.
    let invalid_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-invalid-rev".to_owned(),
        bibliography_revision: format!("blake3:{}", "0".repeat(64)),
        canonical_write_permitted: false,
        rights: Vec::new(),
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    let forbidden_options = [
        AnalyticsHandoffOptions {
            request_effect_estimation: true,
            ..AnalyticsHandoffOptions::default()
        },
        AnalyticsHandoffOptions {
            request_risk_of_bias_scoring: true,
            ..AnalyticsHandoffOptions::default()
        },
        AnalyticsHandoffOptions {
            request_voi_calculation: true,
            ..AnalyticsHandoffOptions::default()
        },
    ];

    for target in [
        DownstreamAnalyticsTarget::Tobac,
        DownstreamAnalyticsTarget::Voiage,
    ] {
        for options in forbidden_options {
            let err = export_tobac_voiage_handoff(&bib, &invalid_sidecars, target, options)
                .err()
                .ok_or("expected UnsupportedProfile refusal")?;
            assert!(matches!(
                err,
                ConsumerInteropError::UnsupportedProfile(
                    "tobac/voiage own effect estimation, risk-of-bias scoring and value-of-information calculation; Searchright exports neutral bibliographic handoffs only"
                )
            ));
        }
    }

    Ok(())
}

#[test]
fn track_44_3_refuses_unclassified_and_restricted_records_without_leaking_ids() -> TestResult {
    let secret_id = "secret-analytics-record-xyz-443";
    let bib = canonical_csl_bibliography(&format!(
        r#"[{{"id":"{secret_id}","type":"article-journal","title":"Protected study"}}]"#
    ))?;

    let base_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-rights-check-443".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: Vec::new(),
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    for target in [
        DownstreamAnalyticsTarget::Tobac,
        DownstreamAnalyticsTarget::Voiage,
    ] {
        let missing_err = export_tobac_voiage_handoff(
            &bib,
            &base_sidecars,
            target,
            AnalyticsHandoffOptions::default(),
        )
        .err()
        .ok_or("expected MissingRightsClassification")?;
        assert!(matches!(
            missing_err,
            ConsumerInteropError::MissingRightsClassification
        ));
        assert!(
            !missing_err.to_string().contains(secret_id),
            "error message leaked raw record ID: {missing_err}"
        );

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

            let restricted_err = export_tobac_voiage_handoff(
                &bib,
                &restricted_sidecars,
                target,
                AnalyticsHandoffOptions::default(),
            )
            .err()
            .ok_or("expected RestrictedRecord")?;
            assert!(matches!(
                restricted_err,
                ConsumerInteropError::RestrictedRecord
            ));
            assert!(
                !restricted_err.to_string().contains(secret_id),
                "error message leaked raw record ID: {restricted_err}"
            );

            // Explicit opt-in overrides fail-closed defaults when requested by caller.
            let opted_in = export_tobac_voiage_handoff(
                &bib,
                &restricted_sidecars,
                target,
                AnalyticsHandoffOptions {
                    export_policy: ConsumerExportPolicy {
                        allow_restricted: true,
                        allow_unclassified_rights: false,
                    },
                    ..AnalyticsHandoffOptions::default()
                },
            )?;
            assert_eq!(opted_in.report.exported_records, 1);
        }
    }

    Ok(())
}
