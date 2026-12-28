//! Integration tests for Track 44.4 cross-consumer compatibility, `SemVer`, access, and tamper negative guards.

use std::collections::BTreeSet;

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION,
    CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry, CitationEdgeStatus,
    ConsumerProjectionReport, ConsumerReturnEventKind, ContractError, CslConsumerReturnEvent,
    CslCorpusSidecars, DownstreamConsumerKind, IdentityReconciliationStatus, IdentitySidecarEntry,
    LineageSidecarEntry, RightsRedistributionStatus, RightsSidecarEntry, SourceRecordSidecarEntry,
};
use searchright_interchange::consumers::asreview::export_asreview_csv;
use searchright_interchange::consumers::generic::{
    GENERIC_HANDOFF_CONTRACT_VERSION, GENERIC_HANDOFF_SCHEMA_ID, GenericHandoffOptions,
    check_handoff_semver_compatible, export_generic_csl_handoff, verify_generic_csl_handoff,
};
use searchright_interchange::consumers::pybibx::{PybibxProfile, export_pybibx};
use searchright_interchange::consumers::tobac_voiage::{
    AnalyticsHandoffOptions, DownstreamAnalyticsTarget, TobacVoiageHandoffPayload,
    export_tobac_voiage_handoff,
};
use searchright_interchange::consumers::{
    ConsumerExportPolicy, ConsumerInteropError, verify_consumer_return_event,
};
use searchright_interchange::csl_corpus::{
    CslBibliography, CslCorpusError, canonical_csl_bibliography,
};
use serde_json::Value;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sample_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "id": "b",
                "type": "paper-conference",
                "title": "Second synthetic study",
                "issued": {"date-parts": [[2024]]}
            },
            {
                "id": "a",
                "type": "article-journal",
                "title": "First synthetic study",
                "abstract": "Abstract for A",
                "author": [
                    {"family": "Ada", "given": "Example"},
                    {"literal": "Consortium Group"}
                ],
                "issued": {"date-parts": [[2023]]},
                "container-title": "Journal of Synthetic Evidence",
                "DOI": "10.1000/study-a",
                "PMID": "987654",
                "URL": "https://example.org/a",
                "publisher": "Neutral Press"
            }
        ]"#,
    )?;
    Ok(bib)
}

fn sample_sidecars(bib: &CslBibliography) -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-track-44-4".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "open-a".to_owned(),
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
                status: CitationEdgeStatus::Unresolved,
            },
        ],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "a".to_owned(),
            author_index: 0,
            author_surface: "Ada, Example".to_owned(),
            institution_name: "Open Science Institute".to_owned(),
            ror_id: Some("https://ror.org/0abcde123".to_owned()),
            orcid: None,
            country_code: Some("AU".to_owned()),
            source_observation_id: "obs-a".to_owned(),
        }],
        identities: vec![
            IdentitySidecarEntry {
                csl_id: "a".to_owned(),
                source_system: "synthetic".to_owned(),
                external_id: "nat-a".to_owned(),
                reconciliation_owner: "searchright_local".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
            IdentitySidecarEntry {
                csl_id: "b".to_owned(),
                source_system: "synthetic".to_owned(),
                external_id: "nat-b".to_owned(),
                reconciliation_owner: "searchright_local".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
        ],
    }
}

fn flip_one_ascii_byte(text: &mut String, index: usize) -> TestResult {
    let mut bytes = text.as_bytes().to_vec();
    let target = bytes
        .get_mut(index)
        .ok_or("tamper index out of bounds for payload")?;
    if !target.is_ascii() {
        return Err("tamper target byte must be ASCII".into());
    }
    *target = if *target == b' ' { b'\t' } else { b' ' };
    *text = String::from_utf8(bytes)?;
    Ok(())
}

fn assert_report_parity(
    report: &ConsumerProjectionReport,
    expected_corpus_id: &str,
    expected_bib_revision: &str,
    expected_corpus_revision: &str,
    expected_ids: &BTreeSet<&str>,
) {
    assert_eq!(report.corpus_id, expected_corpus_id);
    assert_eq!(report.bibliography_revision, expected_bib_revision);
    assert_eq!(report.corpus_revision, expected_corpus_revision);
    assert!(!report.canonical_write_permitted);
    assert_eq!(
        usize::try_from(report.exported_records).ok(),
        Some(expected_ids.len())
    );
    assert_eq!(report.crosswalk.len(), expected_ids.len());

    let mut covered_csl_ids = BTreeSet::new();
    let mut seen_consumer_ids = BTreeSet::new();
    for row in &report.crosswalk {
        assert_eq!(row.bibliography_revision, expected_bib_revision);
        assert!(covered_csl_ids.insert(row.csl_id.as_str()));
        assert!(seen_consumer_ids.insert(row.consumer_record_id.as_str()));
    }
    assert_eq!(&covered_csl_ids, expected_ids);
    assert_eq!(seen_consumer_ids.len(), expected_ids.len());
}

#[test]
fn track_44_4_cross_consumer_revision_parity_and_csl_id_coverage() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let expected_ids: BTreeSet<&str> = bib
        .references
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect();
    assert_eq!(expected_ids.len(), 2);

    let generic_bundle =
        export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;
    let verified_generic =
        verify_generic_csl_handoff(&generic_bundle, GENERIC_HANDOFF_CONTRACT_VERSION)?;

    let tobac_artifact = export_tobac_voiage_handoff(
        &bib,
        &sidecars,
        DownstreamAnalyticsTarget::Tobac,
        AnalyticsHandoffOptions::default(),
    )?;
    let voiage_artifact = export_tobac_voiage_handoff(
        &bib,
        &sidecars,
        DownstreamAnalyticsTarget::Voiage,
        AnalyticsHandoffOptions::default(),
    )?;
    let asreview_artifact = export_asreview_csv(&bib, &sidecars, ConsumerExportPolicy::default())?;
    let pybibx_artifact = export_pybibx(
        &bib,
        &sidecars,
        PybibxProfile::NeutralJson,
        ConsumerExportPolicy::default(),
    )?;

    assert_eq!(generic_bundle.manifest.corpus_id, sidecars.corpus_id);
    assert_eq!(generic_bundle.manifest.bibliography_revision, bib.revision);
    assert_eq!(
        generic_bundle.manifest.corpus_revision,
        verified_generic.corpus_revision
    );
    assert!(!generic_bundle.manifest.canonical_write_permitted);
    assert_eq!(
        usize::try_from(generic_bundle.manifest.record_count).ok(),
        Some(expected_ids.len())
    );

    let expected_corpus_revision = verified_generic.corpus_revision.as_str();
    let reports = [
        &generic_bundle.report,
        &tobac_artifact.report,
        &voiage_artifact.report,
        &asreview_artifact.report,
        &pybibx_artifact.report,
    ];
    for report in reports {
        assert_report_parity(
            report,
            &sidecars.corpus_id,
            &bib.revision,
            expected_corpus_revision,
            &expected_ids,
        );
    }

    let tobac_payload: TobacVoiageHandoffPayload = serde_json::from_str(&tobac_artifact.payload)?;
    assert_eq!(tobac_payload.corpus_id, sidecars.corpus_id);
    assert_eq!(tobac_payload.bibliography_revision, bib.revision);
    assert_eq!(tobac_payload.corpus_revision, expected_corpus_revision);
    assert!(!tobac_payload.canonical_write_permitted);
    let tobac_ids: BTreeSet<&str> = tobac_payload
        .records
        .iter()
        .map(|row| row.csl_id.as_str())
        .collect();
    assert_eq!(tobac_ids, expected_ids);

    let voiage_payload: TobacVoiageHandoffPayload = serde_json::from_str(&voiage_artifact.payload)?;
    assert_eq!(voiage_payload.corpus_id, sidecars.corpus_id);
    assert_eq!(voiage_payload.bibliography_revision, bib.revision);
    assert_eq!(voiage_payload.corpus_revision, expected_corpus_revision);
    assert!(!voiage_payload.canonical_write_permitted);
    let voiage_ids: BTreeSet<&str> = voiage_payload
        .records
        .iter()
        .map(|row| row.csl_id.as_str())
        .collect();
    assert_eq!(voiage_ids, expected_ids);

    let pybibx_doc: Value = serde_json::from_str(&pybibx_artifact.payload)?;
    assert_eq!(
        pybibx_doc.get("corpus_id").and_then(Value::as_str),
        Some(sidecars.corpus_id.as_str())
    );
    assert_eq!(
        pybibx_doc
            .get("bibliography_revision")
            .and_then(Value::as_str),
        Some(bib.revision.as_str())
    );
    assert_eq!(
        pybibx_doc.get("corpus_revision").and_then(Value::as_str),
        Some(expected_corpus_revision)
    );
    let pybibx_records = pybibx_doc
        .get("records")
        .and_then(Value::as_array)
        .ok_or("pybibx payload missing records array")?;
    let pybibx_ids: BTreeSet<&str> = pybibx_records
        .iter()
        .filter_map(|row| row.get("csl_id").and_then(Value::as_str))
        .collect();
    assert_eq!(pybibx_ids, expected_ids);

    Ok(())
}

#[test]
fn track_44_4_semver_compatibility_and_rejection_matrix() -> TestResult {
    check_handoff_semver_compatible("1.0.0", "1.0.0")?;
    check_handoff_semver_compatible("1.0.0", "1.2.3")?;
    check_handoff_semver_compatible("0.1.0", "0.1.4")?;

    for (expected, observed) in [("1.0.0", "2.0.0"), ("0.1.0", "0.2.0")] {
        assert!(matches!(
            check_handoff_semver_compatible(expected, observed),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
    }

    let malformed_versions = ["1.0", "v1.0.0", "01.0.0", "", "1.0.0-alpha"];
    for malformed in malformed_versions {
        assert!(matches!(
            check_handoff_semver_compatible("1.0.0", malformed),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
        assert!(matches!(
            check_handoff_semver_compatible(malformed, "1.0.0"),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
    }

    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let baseline = export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;
    verify_generic_csl_handoff(&baseline, "1.0.0")?;

    assert!(matches!(
        verify_generic_csl_handoff(&baseline, "2.0.0"),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    let mut major_bumped = baseline.clone();
    major_bumped.manifest.contract_version = "2.0.0".to_owned();
    assert!(matches!(
        verify_generic_csl_handoff(&major_bumped, "1.0.0"),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    let mut zero_x_bumped = baseline.clone();
    zero_x_bumped.manifest.contract_version = "0.2.0".to_owned();
    assert!(matches!(
        verify_generic_csl_handoff(&zero_x_bumped, "0.1.0"),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    for malformed in malformed_versions {
        assert!(matches!(
            verify_generic_csl_handoff(&baseline, malformed),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
        let mut bad_bundle = baseline.clone();
        bad_bundle.manifest.contract_version = malformed.to_owned();
        assert!(matches!(
            verify_generic_csl_handoff(&bad_bundle, "1.0.0"),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
    }

    Ok(())
}

#[test]
fn track_44_4_access_rights_and_exact_identity_denials() -> TestResult {
    let restricted_id = "restricted-handoff-record-444";
    let protected_bib = canonical_csl_bibliography(&format!(
        r#"[{{"id":"{restricted_id}","type":"article-journal","title":"Protected study"}}]"#
    ))?;
    let unclassified_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-access-negative".to_owned(),
        bibliography_revision: protected_bib.revision.clone(),
        canonical_write_permitted: false,
        rights: Vec::new(),
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    // Unclassified rights denied across GenericCsl, Tobac, and Voiage.
    let generic_missing = export_generic_csl_handoff(
        &protected_bib,
        &unclassified_sidecars,
        &GenericHandoffOptions::default(),
    )
    .err()
    .ok_or("expected GenericCsl MissingRightsClassification")?;
    assert!(matches!(
        generic_missing,
        ConsumerInteropError::MissingRightsClassification
    ));
    assert!(!generic_missing.to_string().contains(restricted_id));

    for target in [
        DownstreamAnalyticsTarget::Tobac,
        DownstreamAnalyticsTarget::Voiage,
    ] {
        let analytics_missing = export_tobac_voiage_handoff(
            &protected_bib,
            &unclassified_sidecars,
            target,
            AnalyticsHandoffOptions::default(),
        )
        .err()
        .ok_or("expected analytics MissingRightsClassification")?;
        assert!(matches!(
            analytics_missing,
            ConsumerInteropError::MissingRightsClassification
        ));
        assert!(!analytics_missing.to_string().contains(restricted_id));
    }

    // Restricted and non-Permitted rights denied by default across GenericCsl, Tobac, and Voiage.
    for status in [
        RightsRedistributionStatus::Restricted,
        RightsRedistributionStatus::ReferenceOnly,
        RightsRedistributionStatus::ReviewRequired,
        RightsRedistributionStatus::Unknown,
    ] {
        let mut restricted_sidecars = unclassified_sidecars.clone();
        restricted_sidecars.rights.push(RightsSidecarEntry {
            csl_id: restricted_id.to_owned(),
            source_observation_id: "obs-restricted".to_owned(),
            redistribution_status: status,
            licence_expression: None,
            access_partition: "restricted".to_owned(),
            full_text_retained: false,
            policy_note: None,
        });

        let generic_restricted = export_generic_csl_handoff(
            &protected_bib,
            &restricted_sidecars,
            &GenericHandoffOptions::default(),
        )
        .err()
        .ok_or("expected GenericCsl RestrictedRecord")?;
        assert!(matches!(
            generic_restricted,
            ConsumerInteropError::RestrictedRecord
        ));
        assert!(!generic_restricted.to_string().contains(restricted_id));

        for target in [
            DownstreamAnalyticsTarget::Tobac,
            DownstreamAnalyticsTarget::Voiage,
        ] {
            let analytics_restricted = export_tobac_voiage_handoff(
                &protected_bib,
                &restricted_sidecars,
                target,
                AnalyticsHandoffOptions::default(),
            )
            .err()
            .ok_or("expected analytics RestrictedRecord")?;
            assert!(matches!(
                analytics_restricted,
                ConsumerInteropError::RestrictedRecord
            ));
            assert!(!analytics_restricted.to_string().contains(restricted_id));
        }
    }

    // Mismatched required_access_partitions denied.
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let mismatched_partition_opts = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: vec!["public-test".to_owned()],
        require_exact_identities: false,
    };
    assert!(matches!(
        export_generic_csl_handoff(&bib, &sidecars, &mismatched_partition_opts),
        Err(ConsumerInteropError::RestrictedRecord)
    ));

    let unknown_partition_opts = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: vec!["nonexistent-partition".to_owned()],
        require_exact_identities: false,
    };
    assert!(matches!(
        export_generic_csl_handoff(&bib, &sidecars, &unknown_partition_opts),
        Err(ConsumerInteropError::RestrictedRecord)
    ));

    // require_exact_identities: true denied when missing or non-Exact identity reconciliation exists.
    let strict_identity_opts = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: Vec::new(),
        require_exact_identities: true,
    };
    let mut missing_identity = sidecars.clone();
    missing_identity
        .identities
        .retain(|entry| entry.csl_id != "b");
    assert!(matches!(
        export_generic_csl_handoff(&bib, &missing_identity, &strict_identity_opts),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    for bad_status in [
        IdentityReconciliationStatus::Ambiguous,
        IdentityReconciliationStatus::Conflicting,
        IdentityReconciliationStatus::Unverified,
    ] {
        let mut non_exact_identity = sidecars.clone();
        if let Some(last) = non_exact_identity.identities.last_mut() {
            last.status = bad_status;
        }
        assert!(matches!(
            export_generic_csl_handoff(&bib, &non_exact_identity, &strict_identity_opts),
            Err(ConsumerInteropError::CrosswalkMismatch)
        ));
    }

    // sidecars.canonical_write_permitted = true denied across GenericCsl, Tobac, and Voiage.
    let mut write_enabled_sidecars = sidecars;
    write_enabled_sidecars.canonical_write_permitted = true;
    assert!(matches!(
        export_generic_csl_handoff(
            &bib,
            &write_enabled_sidecars,
            &GenericHandoffOptions::default()
        ),
        Err(ConsumerInteropError::Corpus(CslCorpusError::Contract(
            ContractError::Invariant(_)
        )))
    ));
    for target in [
        DownstreamAnalyticsTarget::Tobac,
        DownstreamAnalyticsTarget::Voiage,
    ] {
        assert!(matches!(
            export_tobac_voiage_handoff(
                &bib,
                &write_enabled_sidecars,
                target,
                AnalyticsHandoffOptions::default()
            ),
            Err(ConsumerInteropError::Corpus(CslCorpusError::Contract(
                ContractError::Invariant(_)
            )))
        ));
    }

    Ok(())
}

#[test]
fn track_44_4_generic_bundle_tamper_negative_matrix() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let mut baseline =
        export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;
    verify_generic_csl_handoff(&baseline, GENERIC_HANDOFF_CONTRACT_VERSION)?;

    {
        let mut flipped_bib_bundle = baseline.clone();
        flip_one_ascii_byte(&mut flipped_bib_bundle.csl_bibliography_json, 8)?;
        assert!(matches!(
            verify_generic_csl_handoff(&flipped_bib_bundle, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
    }

    {
        let mut flipped_sidecar_bundle = baseline.clone();
        flip_one_ascii_byte(&mut flipped_sidecar_bundle.sidecars_json, 10)?;
        assert!(matches!(
            verify_generic_csl_handoff(&flipped_sidecar_bundle, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
    }

    {
        baseline.manifest.canonical_write_permitted = true;
        assert!(matches!(
            verify_generic_csl_handoff(&baseline, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
        baseline.manifest.canonical_write_permitted = false;
    }

    {
        baseline.report.canonical_write_permitted = true;
        assert!(matches!(
            verify_generic_csl_handoff(&baseline, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
        baseline.report.canonical_write_permitted = false;
    }

    {
        let original = std::mem::replace(
            &mut baseline.manifest.schema_id,
            format!("{GENERIC_HANDOFF_SCHEMA_ID}.tampered"),
        );
        assert!(matches!(
            verify_generic_csl_handoff(&baseline, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::MalformedConsumerInput(_))
        ));
        baseline.manifest.schema_id = original;
    }

    {
        let original = std::mem::replace(
            &mut baseline.manifest.corpus_id,
            "corpus-tampered".to_owned(),
        );
        assert!(matches!(
            verify_generic_csl_handoff(&baseline, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
        baseline.manifest.corpus_id = original;
    }

    {
        let mut bad_digest_bundle = baseline.clone();
        flip_one_ascii_byte(&mut bad_digest_bundle.manifest.manifest_digest, 10)?;
        assert!(matches!(
            verify_generic_csl_handoff(&bad_digest_bundle, GENERIC_HANDOFF_CONTRACT_VERSION),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
    }

    {
        let mut bad_count_bundle = baseline;
        bad_count_bundle.report.exported_records = 42;
        assert!(
            verify_generic_csl_handoff(&bad_count_bundle, GENERIC_HANDOFF_CONTRACT_VERSION)
                .is_err()
        );
    }

    Ok(())
}

#[test]
fn track_44_4_analytics_boundary_refusal_precedes_corpus_inspection() -> TestResult {
    let bib = sample_bibliography()?;
    let invalid_restricted_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-invalid-and-restricted".to_owned(),
        bibliography_revision: format!("blake3:{}", "0".repeat(64)),
        canonical_write_permitted: true,
        rights: vec![RightsSidecarEntry {
            csl_id: "a".to_owned(),
            source_observation_id: "obs-a".to_owned(),
            redistribution_status: RightsRedistributionStatus::Restricted,
            licence_expression: None,
            access_partition: "restricted".to_owned(),
            full_text_retained: false,
            policy_note: None,
        }],
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    let refused_options = [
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
        for options in refused_options {
            let err =
                export_tobac_voiage_handoff(&bib, &invalid_restricted_sidecars, target, options)
                    .err()
                    .ok_or("expected UnsupportedProfile refusal before corpus inspection")?;
            assert!(matches!(err, ConsumerInteropError::UnsupportedProfile(_)));
        }
    }

    Ok(())
}

#[test]
fn track_44_4_return_event_revision_isolation() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let generic_bundle =
        export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;
    let first_row = generic_bundle
        .report
        .crosswalk
        .first()
        .ok_or("generic handoff crosswalk unexpectedly empty")?;

    let valid_event = CslConsumerReturnEvent {
        schema_version: CSL_CONSUMER_RETURN_EVENT_SCHEMA_VERSION.to_owned(),
        event_id: "evt-generic-001".to_owned(),
        consumer: DownstreamConsumerKind::GenericCsl,
        consumer_version: GENERIC_HANDOFF_CONTRACT_VERSION.to_owned(),
        corpus_id: generic_bundle.manifest.corpus_id.clone(),
        bibliography_revision: generic_bundle.manifest.bibliography_revision.clone(),
        corpus_revision: generic_bundle.manifest.corpus_revision.clone(),
        csl_id: first_row.csl_id.clone(),
        consumer_record_id: first_row.consumer_record_id.clone(),
        kind: ConsumerReturnEventKind::ScreeningLabelProposal,
        actor: "reviewer:track-44-4".to_owned(),
        recorded_at: "2026-12-28T00:00:00Z".to_owned(),
        canonical_write_permitted: false,
        human_confirmation_required: true,
        payload_digest: format!("blake3:{}", "a".repeat(64)),
        summary: "Non-canonical return event bound to exported generic handoff revision."
            .to_owned(),
    };
    verify_consumer_return_event(
        &valid_event,
        &bib,
        &sidecars,
        &generic_bundle.report.crosswalk,
    )?;

    let mut mismatched_corpus_rev = valid_event.clone();
    mismatched_corpus_rev.corpus_revision = format!("blake3:{}", "0".repeat(64));
    assert!(matches!(
        verify_consumer_return_event(
            &mismatched_corpus_rev,
            &bib,
            &sidecars,
            &generic_bundle.report.crosswalk
        ),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    let mut mismatched_bib_rev = valid_event;
    mismatched_bib_rev.bibliography_revision = format!("blake3:{}", "f".repeat(64));
    assert!(matches!(
        verify_consumer_return_event(
            &mismatched_bib_rev,
            &bib,
            &sidecars,
            &generic_bundle.report.crosswalk
        ),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    Ok(())
}
