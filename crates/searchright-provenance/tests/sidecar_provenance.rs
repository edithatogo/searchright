//! Integration tests for reference-field provenance and rights sidecar verification.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use searchright_contracts::{
    AffiliationSidecarEntry, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry,
    CitationEdgeStatus, CslCorpusSidecars, IdentityReconciliationStatus, IdentitySidecarEntry,
    LineageSidecarEntry, RightsRedistributionStatus, RightsSidecarEntry, SourceRecordSidecarEntry,
};
use searchright_provenance::{
    DisclosureProfile, ProvenanceError, SidecarDisclosurePolicy, VerifiedSidecarSummary,
    verify_sidecars_for_provenance,
};

const VALID_HEX_64: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn id_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn policy_for(
    profile: DisclosureProfile,
    partitions: &[&str],
    require_resolved_identities: bool,
    require_field_lineage: bool,
    allow_reference_only_assets: bool,
) -> SidecarDisclosurePolicy {
    SidecarDisclosurePolicy {
        profile,
        allowed_access_partitions: id_set(partitions),
        require_resolved_identities,
        require_field_lineage,
        allow_reference_only_assets,
    }
}

fn sample_sidecars() -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-alpha".to_owned(),
        bibliography_revision: format!("blake3:{VALID_HEX_64}"),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public".to_owned(),
                full_text_retained: true,
                policy_note: Some("open access full text".to_owned()),
            },
            RightsSidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC0-1.0".to_owned()),
                access_partition: "public".to_owned(),
                full_text_retained: false,
                policy_note: None,
            },
        ],
        lineage: vec![
            LineageSidecarEntry {
                csl_id: "csl-1".to_owned(),
                field_path: "title".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "fixture-alpha".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: Some("normalised whitespace".to_owned()),
            },
            LineageSidecarEntry {
                csl_id: "csl-2".to_owned(),
                field_path: "author".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                run_id: "run-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "fixture-beta".to_owned(),
                captured_at: "2026-12-28T00:05:00Z".to_owned(),
                transform_note: None,
            },
        ],
        source_records: vec![
            SourceRecordSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                source_receipt_id: "receipt-1".to_owned(),
                provider_id: "fixture-alpha".to_owned(),
                native_id: "native-1".to_owned(),
                raw_payload_digest: format!("blake3:{VALID_HEX_64}"),
                media_type: "application/json".to_owned(),
                is_live_observation: true,
            },
            SourceRecordSidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                source_receipt_id: "receipt-2".to_owned(),
                provider_id: "fixture-beta".to_owned(),
                native_id: "native-2".to_owned(),
                raw_payload_digest: format!("sha256:{VALID_HEX_64}"),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
        ],
        citation_edges: vec![
            CitationEdgeSidecarEntry {
                citing_csl_id: "csl-1".to_owned(),
                cited_csl_id: Some("csl-2".to_owned()),
                cited_external_id: Some("10.1000/example-2".to_owned()),
                source_observation_id: "obs-1".to_owned(),
                status: CitationEdgeStatus::Observed,
            },
            CitationEdgeSidecarEntry {
                citing_csl_id: "csl-2".to_owned(),
                cited_csl_id: None,
                cited_external_id: Some("10.1000/external-3".to_owned()),
                source_observation_id: "obs-2".to_owned(),
                status: CitationEdgeStatus::Unresolved,
            },
        ],
        affiliations: vec![
            AffiliationSidecarEntry {
                csl_id: "csl-1".to_owned(),
                author_index: 0,
                author_surface: "Ada Lovelace".to_owned(),
                institution_name: "Example Research Institute".to_owned(),
                ror_id: Some("https://example.org/ror/000000001".to_owned()),
                orcid: Some("0000-0000-0000-0001".to_owned()),
                country_code: Some("GB".to_owned()),
                source_observation_id: "obs-1".to_owned(),
            },
            AffiliationSidecarEntry {
                csl_id: "csl-2".to_owned(),
                author_index: 0,
                author_surface: "Grace Hopper".to_owned(),
                institution_name: "Example Computing Lab".to_owned(),
                ror_id: Some("https://example.org/ror/000000002".to_owned()),
                orcid: Some("0000-0000-0000-0002".to_owned()),
                country_code: Some("US".to_owned()),
                source_observation_id: "obs-2".to_owned(),
            },
        ],
        identities: vec![
            IdentitySidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_system: "doi".to_owned(),
                external_id: "10.1000/example-1".to_owned(),
                reconciliation_owner: "curator".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
            IdentitySidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_system: "doi".to_owned(),
                external_id: "10.1000/example-2".to_owned(),
                reconciliation_owner: "curator".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
        ],
    }
}

#[test]
fn valid_public_redistributable_passes_and_computes_summary()
-> Result<(), Box<dyn std::error::Error>> {
    let sidecars = sample_sidecars();
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let summary: VerifiedSidecarSummary =
        verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &policy)?;

    assert_eq!(summary.corpus_id, "corpus-alpha");
    assert_eq!(
        summary.bibliography_revision,
        sidecars.bibliography_revision
    );
    assert_eq!(summary.csl_item_count, 2);
    assert_eq!(summary.rights_entry_count, 2);
    assert_eq!(summary.lineage_entry_count, 2);
    assert_eq!(summary.source_record_count, 2);
    assert_eq!(summary.resolved_identity_count, 2);
    assert!(summary.reference_only_csl_ids.is_empty());
    assert_eq!(summary.live_observation_count, 1);
    assert!(summary.summary_digest.starts_with("blake3:"));
    assert_eq!(summary.summary_digest.len(), 7 + 64);
    Ok(())
}

#[test]
fn valid_institutional_restricted_passes_with_allowed_partition()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sidecars = sample_sidecars();
    if let Some(entry) = sidecars.rights.first_mut() {
        entry.redistribution_status = RightsRedistributionStatus::Restricted;
        entry.access_partition = "tenant-med".to_owned();
        entry.licence_expression = None;
    }
    if let Some(entry) = sidecars.rights.get_mut(1) {
        entry.access_partition = "tenant-med".to_owned();
    }
    if let Some(entry) = sidecars.identities.get_mut(1) {
        entry.status = IdentityReconciliationStatus::Ambiguous;
    }
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::InstitutionalRestricted,
        &["tenant-med"],
        false,
        false,
        false,
    );

    let summary = verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &policy)?;
    assert_eq!(summary.resolved_identity_count, 1);
    assert!(summary.reference_only_csl_ids.is_empty());
    Ok(())
}

#[test]
fn valid_local_reference_only_collects_sorted_deduplicated_reference_only_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sidecars = sample_sidecars();
    if let Some(entry) = sidecars.rights.first_mut() {
        entry.redistribution_status = RightsRedistributionStatus::Restricted;
        entry.licence_expression = None;
    }
    if let Some(entry) = sidecars.rights.get_mut(1) {
        entry.redistribution_status = RightsRedistributionStatus::ReferenceOnly;
        entry.access_partition = "local-only".to_owned();
    }
    sidecars.source_records.push(SourceRecordSidecarEntry {
        csl_id: "csl-2".to_owned(),
        source_observation_id: "obs-2b".to_owned(),
        source_receipt_id: "receipt-2".to_owned(),
        provider_id: "fixture-beta".to_owned(),
        native_id: "native-2b".to_owned(),
        raw_payload_digest: format!("blake3:{VALID_HEX_64}"),
        media_type: "application/json".to_owned(),
        is_live_observation: false,
    });
    sidecars.rights.push(RightsSidecarEntry {
        csl_id: "csl-2".to_owned(),
        source_observation_id: "obs-2b".to_owned(),
        redistribution_status: RightsRedistributionStatus::ReferenceOnly,
        licence_expression: None,
        access_partition: "local-only".to_owned(),
        full_text_retained: false,
        policy_note: None,
    });
    sidecars.rights.push(RightsSidecarEntry {
        csl_id: "csl-1".to_owned(),
        source_observation_id: "obs-2".to_owned(),
        redistribution_status: RightsRedistributionStatus::ReferenceOnly,
        licence_expression: None,
        access_partition: "local-only".to_owned(),
        full_text_retained: false,
        policy_note: None,
    });

    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::LocalReferenceOnly,
        &[],
        false,
        true,
        false,
    );

    let summary = verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &policy)?;
    assert_eq!(
        summary.reference_only_csl_ids,
        vec!["csl-1".to_owned(), "csl-2".to_owned()]
    );
    assert_eq!(summary.rights_entry_count, 4);
    Ok(())
}

#[test]
fn rejects_canonical_write_permitted_true() -> Result<(), Box<dyn std::error::Error>> {
    let mut sidecars = sample_sidecars();
    sidecars.canonical_write_permitted = true;
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let result = verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &policy);
    assert!(matches!(result, Err(ProvenanceError::Invariant(_))));
    Ok(())
}

#[test]
fn rejects_empty_and_invalid_identifier_sets() -> Result<(), Box<dyn std::error::Error>> {
    let sidecars = sample_sidecars();
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let empty_expected = BTreeSet::new();
    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &empty_expected, &receipts, &policy),
        Err(ProvenanceError::Invariant(_))
    ));

    let blank_expected = id_set(&["csl-1", "   "]);
    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &blank_expected, &receipts, &policy),
        Err(ProvenanceError::Invariant(_))
    ));

    let ctrl_expected = id_set(&["csl-1", "csl-2\n"]);
    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &ctrl_expected, &receipts, &policy),
        Err(ProvenanceError::Invariant(_))
    ));

    let ctrl_receipts = id_set(&["receipt-1", "receipt-2\t"]);
    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &expected, &ctrl_receipts, &policy),
        Err(ProvenanceError::Invariant(_))
    ));

    let blank_partition_policy = policy_for(
        DisclosureProfile::InstitutionalRestricted,
        &["   "],
        false,
        false,
        false,
    );
    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &blank_partition_policy),
        Err(ProvenanceError::Invariant(_))
    ));
    Ok(())
}

#[test]
fn rejects_unexpected_csl_id_across_sections() -> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let mut bad_rights = sample_sidecars();
    bad_rights.rights.push(RightsSidecarEntry {
        csl_id: "csl-unknown".to_owned(),
        source_observation_id: "obs-1".to_owned(),
        redistribution_status: RightsRedistributionStatus::Permitted,
        licence_expression: Some("CC-BY-4.0".to_owned()),
        access_partition: "public".to_owned(),
        full_text_retained: false,
        policy_note: None,
    });
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_rights, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_lineage = sample_sidecars();
    if let Some(entry) = bad_lineage.lineage.first_mut() {
        entry.csl_id = "csl-unknown".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_lineage, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_source = sample_sidecars();
    if let Some(entry) = bad_source.source_records.first_mut() {
        entry.csl_id = "csl-unknown".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_source, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_citing = sample_sidecars();
    if let Some(entry) = bad_citing.citation_edges.first_mut() {
        entry.citing_csl_id = "csl-unknown".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_citing, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_cited = sample_sidecars();
    if let Some(entry) = bad_cited.citation_edges.first_mut() {
        entry.cited_csl_id = Some("csl-unknown".to_owned());
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_cited, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_affiliation = sample_sidecars();
    if let Some(entry) = bad_affiliation.affiliations.first_mut() {
        entry.csl_id = "csl-unknown".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_affiliation, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_identity = sample_sidecars();
    if let Some(entry) = bad_identity.identities.first_mut() {
        entry.csl_id = "csl-unknown".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_identity, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));
    Ok(())
}

#[test]
fn rejects_unresolved_source_observation_id() -> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let mut bad_rights = sample_sidecars();
    if let Some(entry) = bad_rights.rights.first_mut() {
        entry.source_observation_id = "obs-missing".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_rights, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_lineage = sample_sidecars();
    if let Some(entry) = bad_lineage.lineage.first_mut() {
        entry.source_observation_id = "obs-missing".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_lineage, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_citation = sample_sidecars();
    if let Some(entry) = bad_citation.citation_edges.first_mut() {
        entry.source_observation_id = "obs-missing".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_citation, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut bad_affiliation = sample_sidecars();
    if let Some(entry) = bad_affiliation.affiliations.first_mut() {
        entry.source_observation_id = "obs-missing".to_owned();
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&bad_affiliation, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));
    Ok(())
}

#[test]
fn rejects_unknown_source_receipt_id() -> Result<(), Box<dyn std::error::Error>> {
    let sidecars = sample_sidecars();
    let expected = id_set(&["csl-1", "csl-2"]);
    let incomplete_receipts = id_set(&["receipt-1"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    assert!(matches!(
        verify_sidecars_for_provenance(&sidecars, &expected, &incomplete_receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));
    Ok(())
}

#[test]
fn rejects_missing_rights_sources_or_required_lineage_coverage()
-> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let strict_policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let mut missing_rights = sample_sidecars();
    missing_rights
        .rights
        .retain(|entry| entry.csl_id != "csl-2");
    assert!(matches!(
        verify_sidecars_for_provenance(&missing_rights, &expected, &receipts, &strict_policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut missing_source = sample_sidecars();
    missing_source
        .source_records
        .retain(|entry| entry.csl_id != "csl-2");
    missing_source
        .rights
        .retain(|entry| entry.source_observation_id != "obs-2");
    missing_source
        .lineage
        .retain(|entry| entry.source_observation_id != "obs-2");
    missing_source
        .citation_edges
        .retain(|entry| entry.source_observation_id != "obs-2");
    missing_source
        .affiliations
        .retain(|entry| entry.source_observation_id != "obs-2");
    assert!(matches!(
        verify_sidecars_for_provenance(&missing_source, &expected, &receipts, &strict_policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let mut missing_lineage = sample_sidecars();
    missing_lineage
        .lineage
        .retain(|entry| entry.csl_id != "csl-2");
    assert!(matches!(
        verify_sidecars_for_provenance(&missing_lineage, &expected, &receipts, &strict_policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    let optional_lineage_policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        false,
        false,
    );
    assert!(
        verify_sidecars_for_provenance(
            &missing_lineage,
            &expected,
            &receipts,
            &optional_lineage_policy
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn rejects_non_exact_or_missing_identities_when_required() -> Result<(), Box<dyn std::error::Error>>
{
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    for bad_status in [
        IdentityReconciliationStatus::Ambiguous,
        IdentityReconciliationStatus::Conflicting,
        IdentityReconciliationStatus::Unverified,
    ] {
        let mut sidecars = sample_sidecars();
        if let Some(entry) = sidecars.identities.get_mut(1) {
            entry.status = bad_status;
        }
        assert!(matches!(
            verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &policy),
            Err(ProvenanceError::UnresolvedIdentity { .. })
        ));
    }

    let mut missing_identity = sample_sidecars();
    missing_identity
        .identities
        .retain(|entry| entry.csl_id != "csl-2");
    assert!(matches!(
        verify_sidecars_for_provenance(&missing_identity, &expected, &receipts, &policy),
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));
    Ok(())
}

#[test]
fn rejects_disallowed_disclosure_statuses_under_public_and_all_profiles()
-> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let public_policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    for disallowed in [
        RightsRedistributionStatus::Restricted,
        RightsRedistributionStatus::ReviewRequired,
        RightsRedistributionStatus::Unknown,
        RightsRedistributionStatus::ReferenceOnly,
    ] {
        let mut sidecars = sample_sidecars();
        if let Some(entry) = sidecars.rights.get_mut(1) {
            entry.redistribution_status = disallowed;
        }
        assert!(matches!(
            verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &public_policy),
            Err(ProvenanceError::RestrictedDisclosure { .. })
        ));
    }

    let allow_ref_policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        true,
    );
    let mut ref_only_sidecars = sample_sidecars();
    if let Some(entry) = ref_only_sidecars.rights.get_mut(1) {
        entry.redistribution_status = RightsRedistributionStatus::ReferenceOnly;
        entry.full_text_retained = false;
    }
    let summary = verify_sidecars_for_provenance(
        &ref_only_sidecars,
        &expected,
        &receipts,
        &allow_ref_policy,
    )?;
    assert_eq!(summary.reference_only_csl_ids, vec!["csl-2".to_owned()]);

    let institutional_policy = policy_for(
        DisclosureProfile::InstitutionalRestricted,
        &["public"],
        true,
        true,
        true,
    );
    let local_policy = policy_for(
        DisclosureProfile::LocalReferenceOnly,
        &[],
        true,
        true,
        false,
    );
    for always_rejected in [
        RightsRedistributionStatus::ReviewRequired,
        RightsRedistributionStatus::Unknown,
    ] {
        let mut sidecars = sample_sidecars();
        if let Some(entry) = sidecars.rights.get_mut(1) {
            entry.redistribution_status = always_rejected;
        }
        assert!(matches!(
            verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &institutional_policy),
            Err(ProvenanceError::RestrictedDisclosure { .. })
        ));
        assert!(matches!(
            verify_sidecars_for_provenance(&sidecars, &expected, &receipts, &local_policy),
            Err(ProvenanceError::RestrictedDisclosure { .. })
        ));
    }
    Ok(())
}

#[test]
fn rejects_retained_full_text_without_permitted_status_and_licence_under_public_profile()
-> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let public_policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        true,
    );

    let mut missing_licence = sample_sidecars();
    if let Some(entry) = missing_licence.rights.first_mut() {
        entry.full_text_retained = true;
        entry.licence_expression = None;
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&missing_licence, &expected, &receipts, &public_policy),
        Err(ProvenanceError::RestrictedDisclosure { .. })
    ));

    let mut ref_only_full_text = sample_sidecars();
    if let Some(entry) = ref_only_full_text.rights.first_mut() {
        entry.redistribution_status = RightsRedistributionStatus::ReferenceOnly;
        entry.full_text_retained = true;
        entry.licence_expression = Some("CC-BY-4.0".to_owned());
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&ref_only_full_text, &expected, &receipts, &public_policy),
        Err(ProvenanceError::RestrictedDisclosure { .. })
    ));
    Ok(())
}

#[test]
fn rejects_disallowed_access_partition_and_reference_only_under_institutional_restricted()
-> Result<(), Box<dyn std::error::Error>> {
    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::InstitutionalRestricted,
        &["tenant-approved"],
        true,
        true,
        false,
    );

    let wrong_partition = sample_sidecars();
    assert!(matches!(
        verify_sidecars_for_provenance(&wrong_partition, &expected, &receipts, &policy),
        Err(ProvenanceError::RestrictedDisclosure { .. })
    ));

    let mut disallowed_ref_only = sample_sidecars();
    for entry in &mut disallowed_ref_only.rights {
        entry.access_partition = "tenant-approved".to_owned();
    }
    if let Some(entry) = disallowed_ref_only.rights.get_mut(1) {
        entry.redistribution_status = RightsRedistributionStatus::ReferenceOnly;
    }
    assert!(matches!(
        verify_sidecars_for_provenance(&disallowed_ref_only, &expected, &receipts, &policy),
        Err(ProvenanceError::RestrictedDisclosure { .. })
    ));
    Ok(())
}

#[test]
fn summary_digest_is_deterministic_under_entry_reordering() -> Result<(), Box<dyn std::error::Error>>
{
    let original = sample_sidecars();
    let mut reordered = sample_sidecars();
    reordered.rights.reverse();
    reordered.lineage.reverse();
    reordered.source_records.reverse();
    reordered.citation_edges.reverse();
    reordered.affiliations.reverse();
    reordered.identities.reverse();

    let expected = id_set(&["csl-1", "csl-2"]);
    let receipts = id_set(&["receipt-1", "receipt-2"]);
    let policy = policy_for(
        DisclosureProfile::PublicRedistributable,
        &[],
        true,
        true,
        false,
    );

    let first_summary = verify_sidecars_for_provenance(&original, &expected, &receipts, &policy)?;
    let second_summary = verify_sidecars_for_provenance(&reordered, &expected, &receipts, &policy)?;
    assert_eq!(first_summary.summary_digest, second_summary.summary_digest);
    assert_eq!(first_summary, second_summary);

    let mut modified = sample_sidecars();
    if let Some(entry) = modified.lineage.first_mut() {
        entry.field_path = "abstract".to_owned();
    }
    let modified_summary =
        verify_sidecars_for_provenance(&modified, &expected, &receipts, &policy)?;
    assert_ne!(
        first_summary.summary_digest,
        modified_summary.summary_digest
    );
    Ok(())
}
