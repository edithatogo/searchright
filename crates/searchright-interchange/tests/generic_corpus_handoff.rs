//! Integration tests for Track 44.1 consumer-neutral versioned CSL handoff manifest.

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
    CitationEdgeStatus, ConsumerCrosswalkRow, CslCorpusSidecars, DownstreamConsumerKind,
    IdentityReconciliationStatus, IdentitySidecarEntry, LineageSidecarEntry,
    RightsRedistributionStatus, RightsSidecarEntry, SourceRecordSidecarEntry,
};
use searchright_interchange::consumers::generic::{
    GENERIC_HANDOFF_CONTRACT_VERSION, GENERIC_HANDOFF_SCHEMA_ID, GenericCorpusHandoffBundle,
    GenericHandoffOptions, check_handoff_semver_compatible, export_generic_csl_handoff,
    verify_generic_csl_handoff,
};
use searchright_interchange::consumers::{ConsumerExportPolicy, ConsumerInteropError};
use searchright_interchange::csl_corpus::{CslBibliography, canonical_csl_bibliography};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sample_bibliography() -> Result<CslBibliography, Box<dyn std::error::Error>> {
    // Provide `"b"` before `"a"` with unsorted keys to exercise canonical ordering.
    let bib = canonical_csl_bibliography(
        r#"[
            {
                "title": "Second synthetic study",
                "type": "paper-conference",
                "id": "b",
                "issued": {"date-parts": [[2024]]}
            },
            {
                "URL": "https://example.org/a",
                "PMID": "987654",
                "DOI": "10.1000/study-a",
                "container-title": "Journal of Synthetic Evidence",
                "issued": {"date-parts": [[2023]]},
                "author": [
                    {"given": "Example", "family": "Ada"},
                    {"literal": "Consortium Group"}
                ],
                "abstract": "Abstract for A",
                "title": "First synthetic study",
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
        corpus_id: "corpus-generic-001".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "b".to_owned(),
                source_observation_id: "obs-b".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC0-1.0".to_owned()),
                access_partition: "public-test".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
            RightsSidecarEntry {
                csl_id: "a".to_owned(),
                source_observation_id: "obs-a".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "open-a".to_owned(),
                full_text_retained: false,
                policy_note: Some("Permitted synthetic fixture.".to_owned()),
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
                status: CitationEdgeStatus::Unresolved,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "b".to_owned(),
                cited_csl_id: None,
                cited_external_id: Some("doi:10.1000/withdrawn-edge".to_owned()),
                source_observation_id: "obs-b".to_owned(),
                status: CitationEdgeStatus::Withdrawn,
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

fn tamper_one_ascii_byte(text: &mut String, index: usize) -> TestResult {
    let mut bytes = text.as_bytes().to_vec();
    let target = bytes
        .get_mut(index)
        .ok_or("tamper index out of bounds for payload")?;
    *target = if *target == b' ' { b'\t' } else { b' ' };
    *text = String::from_utf8(bytes)?;
    Ok(())
}

#[test]
fn track_44_1_export_and_verify_round_trip() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let options = GenericHandoffOptions::default();

    let bundle = export_generic_csl_handoff(&bib, &sidecars, &options)?;
    assert_eq!(bundle.manifest.schema_id, GENERIC_HANDOFF_SCHEMA_ID);
    assert_eq!(
        bundle.manifest.contract_version,
        GENERIC_HANDOFF_CONTRACT_VERSION
    );
    assert_eq!(bundle.manifest.corpus_id, "corpus-generic-001");
    assert_eq!(bundle.manifest.bibliography_revision, bib.revision);
    assert_eq!(bundle.manifest.record_count, 2);
    assert_eq!(
        bundle.manifest.access_partitions,
        vec!["open-a".to_owned(), "public-test".to_owned()]
    );
    assert!(bundle.manifest.all_identities_exact);
    assert!(!bundle.manifest.canonical_write_permitted);
    assert!(bundle.manifest.csl_payload_digest.starts_with("blake3:"));
    assert!(
        bundle
            .manifest
            .sidecars_payload_digest
            .starts_with("blake3:")
    );
    assert!(bundle.manifest.manifest_digest.starts_with("blake3:"));

    assert_eq!(bundle.report.consumer, DownstreamConsumerKind::GenericCsl);
    assert_eq!(
        bundle.report.profile_version,
        format!("generic-csl-handoff-{GENERIC_HANDOFF_CONTRACT_VERSION}")
    );
    assert!(!bundle.report.canonical_write_permitted);
    assert_eq!(bundle.report.exported_records, 2);
    assert_eq!(bundle.report.preserved_citation_edges, 1);
    assert_eq!(bundle.report.unresolved_citation_edges, 1);
    assert_eq!(bundle.report.preserved_affiliations, 1);
    assert_eq!(bundle.report.missing_affiliations_records, 1);
    assert!(bundle.report.losses.is_empty());
    assert!(!bundle.report.limitations.is_empty());
    assert_eq!(
        bundle.report.crosswalk,
        vec![
            ConsumerCrosswalkRow {
                csl_id: "a".to_owned(),
                consumer_record_id: "a".to_owned(),
                bibliography_revision: bib.revision.clone(),
            },
            ConsumerCrosswalkRow {
                csl_id: "b".to_owned(),
                consumer_record_id: "b".to_owned(),
                bibliography_revision: bib.revision,
            },
        ]
    );

    let verified = verify_generic_csl_handoff(&bundle, GENERIC_HANDOFF_CONTRACT_VERSION)?;
    assert_eq!(verified.corpus_id, bundle.manifest.corpus_id);
    assert_eq!(
        verified.bibliography_revision,
        bundle.manifest.bibliography_revision
    );
    assert_eq!(verified.corpus_revision, bundle.manifest.corpus_revision);
    assert_eq!(verified.sidecar_digests, bundle.manifest.sidecar_digests);

    let encoded = serde_json::to_string(&bundle)?;
    let decoded: GenericCorpusHandoffBundle = serde_json::from_str(&encoded)?;
    assert_eq!(decoded, bundle);
    let verified_decoded = verify_generic_csl_handoff(&decoded, GENERIC_HANDOFF_CONTRACT_VERSION)?;
    assert_eq!(verified_decoded, verified);

    Ok(())
}

#[test]
fn track_44_1_deterministic_under_reordered_csl_and_sidecar_inputs() -> TestResult {
    let bib_first = sample_bibliography()?;
    let bib_second = canonical_csl_bibliography(
        r#"[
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
                "URL": "https://example.org/a"
            },
            {
                "id": "b",
                "type": "paper-conference",
                "title": "Second synthetic study",
                "issued": {"date-parts": [[2024]]}
            }
        ]"#,
    )?;
    let sidecars_first = sample_sidecars(&bib_first);
    let options = GenericHandoffOptions::default();

    let bundle_first = export_generic_csl_handoff(&bib_first, &sidecars_first, &options)?;
    let bundle_second = export_generic_csl_handoff(&bib_second, &sidecars_first, &options)?;
    assert_eq!(bundle_first, bundle_second);

    let mut reordered_sidecars = sample_sidecars(&bib_second);
    reordered_sidecars.rights.reverse();
    reordered_sidecars.lineage.reverse();
    reordered_sidecars.source_records.reverse();
    reordered_sidecars.citation_edges.reverse();
    reordered_sidecars.identities.reverse();

    let bundle_reordered_sidecars =
        export_generic_csl_handoff(&bib_second, &reordered_sidecars, &options)?;
    assert_eq!(
        bundle_reordered_sidecars.manifest.corpus_revision,
        bundle_first.manifest.corpus_revision
    );
    assert_eq!(
        bundle_reordered_sidecars.manifest.sidecar_digests,
        bundle_first.manifest.sidecar_digests
    );
    assert_eq!(
        bundle_reordered_sidecars.manifest.access_partitions,
        bundle_first.manifest.access_partitions
    );
    assert_eq!(
        bundle_reordered_sidecars.manifest.all_identities_exact,
        bundle_first.manifest.all_identities_exact
    );
    assert_eq!(bundle_reordered_sidecars.report, bundle_first.report);

    Ok(())
}

#[test]
fn track_44_1_semver_compatibility_matrix() -> TestResult {
    check_handoff_semver_compatible("1.0.0", "1.0.0")?;
    check_handoff_semver_compatible("1.0.0", "1.2.3")?;
    check_handoff_semver_compatible("0.4.0", "0.4.9")?;

    for (expected, observed) in [("1.0.0", "2.0.0"), ("1.0.0", "0.9.0"), ("0.4.0", "0.5.0")] {
        assert!(matches!(
            check_handoff_semver_compatible(expected, observed),
            Err(ConsumerInteropError::RevisionMismatch { .. })
        ));
    }

    for malformed in [
        "1.0",
        "1.0.0.1",
        "01.0.0",
        "1.00.0",
        "1.0.0-alpha",
        "v1.0.0",
        "",
        "1..0",
    ] {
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
    let bundle = export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;
    assert!(matches!(
        verify_generic_csl_handoff(&bundle, "2.0.0"),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));
    assert!(matches!(
        verify_generic_csl_handoff(&bundle, "0.9.0"),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));
    assert!(matches!(
        verify_generic_csl_handoff(&bundle, "1.0"),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    Ok(())
}

#[test]
fn track_44_1_access_partition_filtering_enforced() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);

    // Allowing both partitions observed in `sample_sidecars` succeeds.
    let allow_both = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: vec!["open-a".to_owned(), "public-test".to_owned()],
        require_exact_identities: false,
    };
    export_generic_csl_handoff(&bib, &sidecars, &allow_both)?;

    // Restricting to `"public-test"` denies `"a"` whose entry is in `"open-a"`.
    let only_public = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: vec!["public-test".to_owned()],
        require_exact_identities: false,
    };
    assert!(matches!(
        export_generic_csl_handoff(&bib, &sidecars, &only_public),
        Err(ConsumerInteropError::RestrictedRecord)
    ));

    // A record with one allowed and one disallowed rights entry is still denied.
    let mut mixed_sidecars = sidecars.clone();
    mixed_sidecars.rights.push(RightsSidecarEntry {
        csl_id: "b".to_owned(),
        source_observation_id: "obs-b-extra".to_owned(),
        redistribution_status: RightsRedistributionStatus::Permitted,
        licence_expression: Some("CC-BY-4.0".to_owned()),
        access_partition: "partner-only".to_owned(),
        full_text_retained: false,
        policy_note: None,
    });
    assert!(matches!(
        export_generic_csl_handoff(&bib, &mixed_sidecars, &allow_both),
        Err(ConsumerInteropError::RestrictedRecord)
    ));

    // Even when `allow_unclassified_rights` is true, missing rights for a record fails partition enforcement.
    let mut missing_b_rights = sidecars;
    missing_b_rights.rights.retain(|entry| entry.csl_id != "b");
    let allow_unclassified_with_partition = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy {
            allow_restricted: false,
            allow_unclassified_rights: true,
        },
        required_access_partitions: vec!["open-a".to_owned()],
        require_exact_identities: false,
    };
    assert!(matches!(
        export_generic_csl_handoff(&bib, &missing_b_rights, &allow_unclassified_with_partition),
        Err(ConsumerInteropError::RestrictedRecord)
    ));

    Ok(())
}

#[test]
fn track_44_1_require_exact_identities_enforced() -> TestResult {
    let bib = sample_bibliography()?;
    let base_sidecars = sample_sidecars(&bib);

    // Missing identity for `"b"`: permitted when `require_exact_identities == false`, denied when true.
    let mut missing_b = base_sidecars.clone();
    missing_b.identities.retain(|entry| entry.csl_id != "b");

    let lenient = GenericHandoffOptions::default();
    let lenient_bundle = export_generic_csl_handoff(&bib, &missing_b, &lenient)?;
    assert!(!lenient_bundle.manifest.all_identities_exact);
    verify_generic_csl_handoff(&lenient_bundle, GENERIC_HANDOFF_CONTRACT_VERSION)?;

    let strict = GenericHandoffOptions {
        export_policy: ConsumerExportPolicy::default(),
        required_access_partitions: Vec::new(),
        require_exact_identities: true,
    };
    assert!(matches!(
        export_generic_csl_handoff(&bib, &missing_b, &strict),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    // Record `"a"` having both `Exact` and `Ambiguous` fails strict exactness.
    let mut mixed_identity = base_sidecars.clone();
    mixed_identity.identities.push(IdentitySidecarEntry {
        csl_id: "a".to_owned(),
        source_system: "secondary".to_owned(),
        external_id: "alt-a".to_owned(),
        reconciliation_owner: "searchright_local".to_owned(),
        status: IdentityReconciliationStatus::Ambiguous,
    });
    let mixed_bundle = export_generic_csl_handoff(&bib, &mixed_identity, &lenient)?;
    assert!(!mixed_bundle.manifest.all_identities_exact);
    assert!(matches!(
        export_generic_csl_handoff(&bib, &mixed_identity, &strict),
        Err(ConsumerInteropError::CrosswalkMismatch)
    ));

    // All records having Exact-only identities succeeds under strict enforcement.
    let strict_bundle = export_generic_csl_handoff(&bib, &base_sidecars, &strict)?;
    assert!(strict_bundle.manifest.all_identities_exact);
    verify_generic_csl_handoff(&strict_bundle, GENERIC_HANDOFF_CONTRACT_VERSION)?;

    Ok(())
}

#[test]
fn track_44_1_restricted_and_unclassified_rights_denied_without_leaking_ids() -> TestResult {
    let secret_id = "secret-generic-id-987";
    let bib = canonical_csl_bibliography(&format!(
        r#"[{{"id":"{secret_id}","type":"article-journal","title":"Protected generic study"}}]"#
    ))?;

    let unclassified_sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-generic-rights".to_owned(),
        bibliography_revision: bib.revision.clone(),
        canonical_write_permitted: false,
        rights: Vec::new(),
        lineage: Vec::new(),
        source_records: Vec::new(),
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities: Vec::new(),
    };

    let missing_err = export_generic_csl_handoff(
        &bib,
        &unclassified_sidecars,
        &GenericHandoffOptions::default(),
    )
    .err()
    .ok_or("expected MissingRightsClassification")?;
    assert!(matches!(
        missing_err,
        ConsumerInteropError::MissingRightsClassification
    ));
    assert!(!missing_err.to_string().contains(secret_id));

    for status in [
        RightsRedistributionStatus::Restricted,
        RightsRedistributionStatus::ReferenceOnly,
        RightsRedistributionStatus::ReviewRequired,
        RightsRedistributionStatus::Unknown,
    ] {
        let mut restricted = unclassified_sidecars.clone();
        restricted.rights.push(RightsSidecarEntry {
            csl_id: secret_id.to_owned(),
            source_observation_id: "obs-secret".to_owned(),
            redistribution_status: status,
            licence_expression: None,
            access_partition: "restricted".to_owned(),
            full_text_retained: false,
            policy_note: None,
        });

        let err = export_generic_csl_handoff(&bib, &restricted, &GenericHandoffOptions::default())
            .err()
            .ok_or("expected RestrictedRecord")?;
        assert!(matches!(err, ConsumerInteropError::RestrictedRecord));
        assert!(!err.to_string().contains(secret_id));
    }

    Ok(())
}

#[test]
fn track_44_1_one_byte_tamper_detection() -> TestResult {
    let bib = sample_bibliography()?;
    let sidecars = sample_sidecars(&bib);
    let baseline = export_generic_csl_handoff(&bib, &sidecars, &GenericHandoffOptions::default())?;

    // 1-byte tamper in `csl_bibliography_json`.
    let mut tampered_csl = baseline.clone();
    tamper_one_ascii_byte(&mut tampered_csl.csl_bibliography_json, 10)?;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_csl, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // 1-byte tamper in `sidecars_json`.
    let mut tampered_sidecars = baseline.clone();
    tamper_one_ascii_byte(&mut tampered_sidecars.sidecars_json, 12)?;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_sidecars, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // 1-byte tamper in `manifest.corpus_id` (manifest digest mismatch).
    let mut tampered_manifest_field = baseline.clone();
    tamper_one_ascii_byte(&mut tampered_manifest_field.manifest.corpus_id, 0)?;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_manifest_field, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // 1-byte tamper in `manifest.manifest_digest`.
    let mut tampered_manifest_digest = baseline.clone();
    tamper_one_ascii_byte(&mut tampered_manifest_digest.manifest.manifest_digest, 10)?;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_manifest_digest, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::RevisionMismatch { .. })
    ));

    // Tamper `manifest.canonical_write_permitted` to `true`.
    let mut tampered_manifest_write = baseline.clone();
    tampered_manifest_write.manifest.canonical_write_permitted = true;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_manifest_write, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    // Tamper `report.canonical_write_permitted` to `true`.
    let mut tampered_report_write = baseline.clone();
    tampered_report_write.report.canonical_write_permitted = true;
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_report_write, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    // Tamper `manifest.schema_id`.
    let mut tampered_schema_id = baseline.clone();
    tampered_schema_id.manifest.schema_id = "org.searchright.other.v1".to_owned();
    assert!(matches!(
        verify_generic_csl_handoff(&tampered_schema_id, GENERIC_HANDOFF_CONTRACT_VERSION),
        Err(ConsumerInteropError::MalformedConsumerInput(_))
    ));

    // Tamper `report.exported_records` -> contract validation or crosswalk mismatch.
    let mut tampered_report_count = baseline;
    tampered_report_count.report.exported_records = 99;
    assert!(
        verify_generic_csl_handoff(&tampered_report_count, GENERIC_HANDOFF_CONTRACT_VERSION)
            .is_err()
    );

    Ok(())
}
