//! Integration tests for independent preserved-input replay and tampered/missing asset rejection.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_core::canonical_blake3_hex;
use searchright_contracts::{
    AffiliationSidecarEntry, AuditEvent, CSL_CORPUS_SIDECARS_SCHEMA_VERSION,
    CitationEdgeSidecarEntry, CitationEdgeStatus, CslCorpusSidecars, IdentityReconciliationStatus,
    IdentitySidecarEntry, LineageSidecarEntry, ReviewPlan, RightsRedistributionStatus,
    RightsSidecarEntry, SourceReceipt, SourceRecordSidecarEntry,
};
use searchright_provenance::replay::{
    PreservedPackageReplayInput, PreservedReplayReport, verify_preserved_evidence_package,
};
use searchright_provenance::{
    CodeEnvironmentRevision, DisclosureProfile, EvidencePackageAsset, EvidencePackageAssetKind,
    EvidencePackageMetadata, ProvenanceError, SidecarDisclosurePolicy, build_compliant_prov_o,
    build_compliant_ro_crate_1_3, build_evidence_manifest, verify_sidecars_for_provenance,
};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SAMPLE_HEX_64: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn digest_of(bytes: &[u8]) -> String {
    format!("blake3:{}", canonical_blake3_hex(bytes))
}

fn id_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn local_asset(
    asset_id: &str,
    kind: EvidencePackageAssetKind,
    relative_path: &str,
    media_type: &str,
    bytes: &[u8],
) -> EvidencePackageAsset {
    EvidencePackageAsset {
        asset_id: asset_id.to_owned(),
        kind,
        relative_path: relative_path.to_owned(),
        media_type: media_type.to_owned(),
        digest_blake3: digest_of(bytes),
        byte_size: u64::try_from(bytes.len()).ok(),
        reference_only: false,
        licence_expression: Some("CC-BY-4.0".to_owned()),
        access_partition: "public".to_owned(),
        acquisition_note: None,
    }
}

fn reference_only_asset(
    asset_id: &str,
    relative_path: &str,
    digest_bytes: &[u8],
) -> EvidencePackageAsset {
    EvidencePackageAsset {
        asset_id: asset_id.to_owned(),
        kind: EvidencePackageAssetKind::ReferenceOnlySource,
        relative_path: relative_path.to_owned(),
        media_type: "application/json".to_owned(),
        digest_blake3: digest_of(digest_bytes),
        byte_size: None,
        reference_only: true,
        licence_expression: Some("LicenseRef-Restricted-Institutional".to_owned()),
        access_partition: "restricted".to_owned(),
        acquisition_note: Some(
            "Retained locally under institutional access terms; not redistributed in package."
                .to_owned(),
        ),
    }
}

fn sample_metadata(review_id: &str) -> EvidencePackageMetadata {
    EvidencePackageMetadata {
        package_id: "pkg-demo-001".to_owned(),
        review_id: review_id.to_owned(),
        package_schema_version: "org.searchright.evidence-package.v1".to_owned(),
        created_at: "2026-08-06T01:00:00Z".to_owned(),
        date_published: "2026-08-06".to_owned(),
        package_licence: "https://example.org/licences/CC-BY-4.0".to_owned(),
        authors: vec![
            "Alice Researcher".to_owned(),
            "Bob Methodologist".to_owned(),
        ],
        is_live_evidence: false,
        has_notary_proof: true,
        claim_boundary:
            "Deterministic non-author preserved fixture; does not attest external conformance."
                .to_owned(),
    }
}

fn sample_code_environment() -> CodeEnvironmentRevision {
    CodeEnvironmentRevision {
        software_name: "searchright".to_owned(),
        software_version: "0.1.0-alpha.1".to_owned(),
        git_commit_sha: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        rust_toolchain: "1.97.1".to_owned(),
        lockfile_digest_blake3: digest_of(b"Cargo.lock fixture bytes"),
        os_arch: "x86_64-unknown-linux-gnu".to_owned(),
        profile_id: "ci-deterministic-v1".to_owned(),
    }
}

fn sample_sidecars(bibliography_revision: String, receipt_id: &str) -> CslCorpusSidecars {
    CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-alpha".to_owned(),
        bibliography_revision,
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
                run_id: "run-demo-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                captured_at: "2026-08-06T00:00:00Z".to_owned(),
                transform_note: Some("normalised whitespace".to_owned()),
            },
            LineageSidecarEntry {
                csl_id: "csl-2".to_owned(),
                field_path: "author".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                run_id: "run-demo-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                captured_at: "2026-08-06T00:05:00Z".to_owned(),
                transform_note: None,
            },
        ],
        source_records: vec![
            SourceRecordSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                source_receipt_id: receipt_id.to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                native_id: "native-1".to_owned(),
                raw_payload_digest: format!("blake3:{SAMPLE_HEX_64}"),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
            SourceRecordSidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                source_receipt_id: receipt_id.to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                native_id: "native-2".to_owned(),
                raw_payload_digest: format!("sha256:{SAMPLE_HEX_64}"),
                media_type: "application/json".to_owned(),
                is_live_observation: false,
            },
        ],
        citation_edges: vec![CitationEdgeSidecarEntry {
            citing_csl_id: "csl-1".to_owned(),
            cited_csl_id: Some("csl-2".to_owned()),
            cited_external_id: Some("10.1000/example-2".to_owned()),
            source_observation_id: "obs-1".to_owned(),
            status: CitationEdgeStatus::Observed,
        }],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "csl-1".to_owned(),
            author_index: 0,
            author_surface: "Ada Lovelace".to_owned(),
            institution_name: "Example Research Institute".to_owned(),
            ror_id: Some("https://example.org/ror/000000001".to_owned()),
            orcid: Some("0000-0000-0000-0001".to_owned()),
            country_code: Some("GB".to_owned()),
            source_observation_id: "obs-1".to_owned(),
        }],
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

fn build_valid_replay_input() -> Result<PreservedPackageReplayInput, Box<dyn std::error::Error>> {
    let plan: ReviewPlan =
        noyalib::from_str(include_str!("../../../contracts/examples/review-plan.yaml"))?;
    let mut receipt: SourceReceipt = noyalib::from_str(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    receipt.review_id.clone_from(&plan.review_id);
    receipt.endpoint = Some("https://example.org/search".to_owned());

    let first_event: AuditEvent =
        serde_json::from_str(include_str!("../../../contracts/examples/audit-event.json"))?;
    let mut second_event = first_event.clone();
    "event-002".clone_into(&mut second_event.event_id);
    second_event
        .previous_hash
        .clone_from(&first_event.event_hash);
    "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
        .clone_into(&mut second_event.event_hash);

    let receipts = vec![receipt];
    let events = vec![first_event, second_event];

    let csl_bytes =
        br#"[{"id":"csl-1","type":"article-journal","title":"Study One"},{"id":"csl-2","type":"article-journal","title":"Study Two"}]"#
            .to_vec();
    let csl_revision = digest_of(&csl_bytes);

    let receipt_id = receipts
        .first()
        .map(|entry| entry.receipt_id.as_str())
        .ok_or("expected sample receipt")?;
    let sidecars = sample_sidecars(csl_revision.clone(), receipt_id);
    let expected_csl_ids = id_set(&["csl-1", "csl-2"]);
    let known_receipt_ids = id_set(&[receipt_id]);
    let disclosure_policy = SidecarDisclosurePolicy {
        profile: DisclosureProfile::PublicRedistributable,
        allowed_access_partitions: BTreeSet::new(),
        require_resolved_identities: true,
        require_field_lineage: true,
        allow_reference_only_assets: false,
    };

    let sidecar_summary = verify_sidecars_for_provenance(
        &sidecars,
        &expected_csl_ids,
        &known_receipt_ids,
        &disclosure_policy,
    )?;

    let sidecar_bytes = serde_json::to_vec(&sidecars)?;
    let receipt_bytes = serde_json::to_vec(&receipts)?;
    let query_bytes = br#"{"query":"metabolic[Title/Abstract]"}"#.to_vec();
    let commitment_bytes = br#"{"commitment_version":"v1"}"#.to_vec();

    let assets = vec![
        local_asset(
            "asset-csl",
            EvidencePackageAssetKind::CslBibliography,
            "corpus/bibliography.csl.json",
            "application/vnd.citationstyles.csl+json",
            &csl_bytes,
        ),
        local_asset(
            "asset-sidecars",
            EvidencePackageAssetKind::SidecarBundle,
            "corpus/sidecars.json",
            "application/json",
            &sidecar_bytes,
        ),
        local_asset(
            "asset-receipt",
            EvidencePackageAssetKind::SourceReceipt,
            "receipts/receipt-demo-1.json",
            "application/json",
            &receipt_bytes,
        ),
        local_asset(
            "asset-query",
            EvidencePackageAssetKind::NativeQuery,
            "queries/strategy-demo-1.json",
            "application/json",
            &query_bytes,
        ),
        local_asset(
            "asset-transcript",
            EvidencePackageAssetKind::TranscriptCommitment,
            "proofs/transcript-commitment.json",
            "application/json",
            &commitment_bytes,
        ),
        reference_only_asset(
            "asset-ref-only",
            "references/restricted-abstracts.descriptor.json",
            b"restricted-payload-commitment",
        ),
    ];

    let mut native_query_digests = BTreeMap::new();
    native_query_digests.insert("strategy-demo-1".to_owned(), digest_of(&query_bytes));

    let mut receipt_digests = BTreeMap::new();
    receipt_digests.insert(receipt_id.to_owned(), digest_of(&receipt_bytes));

    let manifest = build_evidence_manifest(
        sample_metadata(&plan.review_id),
        sample_code_environment(),
        assets,
        native_query_digests,
        receipt_digests,
        csl_revision,
        sidecar_summary.summary_digest,
    )?;

    let ro_crate = build_compliant_ro_crate_1_3(&plan, &receipts, &events, &manifest)?;
    let prov_o = build_compliant_prov_o(&plan, &receipts, &events, &manifest)?;

    let mut asset_bytes = BTreeMap::new();
    asset_bytes.insert("corpus/bibliography.csl.json".to_owned(), csl_bytes);
    asset_bytes.insert("corpus/sidecars.json".to_owned(), sidecar_bytes);
    asset_bytes.insert("receipts/receipt-demo-1.json".to_owned(), receipt_bytes);
    asset_bytes.insert("queries/strategy-demo-1.json".to_owned(), query_bytes);
    asset_bytes.insert(
        "proofs/transcript-commitment.json".to_owned(),
        commitment_bytes,
    );

    Ok(PreservedPackageReplayInput {
        plan,
        receipts,
        events,
        sidecars,
        expected_csl_ids,
        disclosure_policy,
        manifest,
        ro_crate,
        prov_o,
        asset_bytes,
    })
}

#[test]
fn valid_non_author_preserved_replay_passes_end_to_end() -> TestResult {
    let input = build_valid_replay_input()?;
    let report: PreservedReplayReport = verify_preserved_evidence_package(&input)?;

    assert_eq!(report.package_id, input.manifest.metadata.package_id);
    assert_eq!(report.verified_asset_count, 5);
    assert_eq!(report.reference_only_asset_count, 1);
    assert_eq!(report.verified_receipt_count, 1);
    assert!(report.ro_crate_matches);
    assert!(report.prov_o_matches);
    assert_eq!(
        report.sidecar_summary_digest,
        input.manifest.sidecar_summary_digest
    );
    assert_eq!(report.manifest_digest, input.manifest.manifest_digest);
    assert_eq!(
        report.has_notary_proof,
        input.manifest.metadata.has_notary_proof
    );
    assert!(!report.is_independent_external_conformance);
    assert!(report.replay_digest.starts_with("blake3:"));
    assert_eq!(report.replay_digest.len(), 7 + 64);

    let replayed_again = verify_preserved_evidence_package(&input)?;
    assert_eq!(report, replayed_again);

    Ok(())
}

#[test]
fn rejects_missing_local_asset() -> TestResult {
    let mut input = build_valid_replay_input()?;
    input.asset_bytes.remove("corpus/bibliography.csl.json");

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::MissingAsset {
            ref asset_id,
            ref relative_path,
        }) if asset_id == "asset-csl" && relative_path == "corpus/bibliography.csl.json"
    ));

    Ok(())
}

#[test]
fn rejects_one_byte_tampered_local_asset() -> TestResult {
    let mut input = build_valid_replay_input()?;
    let tampered = input
        .asset_bytes
        .get_mut("corpus/bibliography.csl.json")
        .ok_or("expected corpus bytes in test fixture")?;
    let first_byte = tampered
        .first_mut()
        .ok_or("expected non-empty corpus bytes")?;
    *first_byte ^= 0x01;

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::DigestMismatch { ref asset_id, .. }) if asset_id == "asset-csl"
    ));

    Ok(())
}

#[test]
fn rejects_tampered_manifest_digest() -> TestResult {
    let mut input = build_valid_replay_input()?;
    let expected_digest = input.manifest.manifest_digest.clone();
    input.manifest.manifest_digest = format!("blake3:{}", "0".repeat(64));

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::DigestMismatch {
            ref asset_id,
            ref expected,
            ref actual,
        }) if asset_id == &input.manifest.metadata.package_id
            && expected == &expected_digest
            && actual == &input.manifest.manifest_digest
    ));

    Ok(())
}

#[test]
fn rejects_tampered_sidecar_summary_digest() -> TestResult {
    let mut input = build_valid_replay_input()?;
    let expected_sidecar_digest = input.manifest.sidecar_summary_digest.clone();
    let tampered_sidecar_digest = format!("blake3:{}", "f".repeat(64));

    input.manifest = build_evidence_manifest(
        input.manifest.metadata.clone(),
        input.manifest.code_environment.clone(),
        input.manifest.assets.clone(),
        input.manifest.native_query_digests.clone(),
        input.manifest.receipt_digests.clone(),
        input.manifest.csl_revision.clone(),
        tampered_sidecar_digest.clone(),
    )?;

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::DigestMismatch {
            ref expected,
            ref actual,
            ..
        }) if expected == &expected_sidecar_digest && actual == &tampered_sidecar_digest
    ));

    Ok(())
}

#[test]
fn rejects_tampered_ro_crate_content_size_misuse_and_altered_field() -> TestResult {
    let mut content_size_input = build_valid_replay_input()?;
    let graph = content_size_input
        .ro_crate
        .get_mut("@graph")
        .and_then(Value::as_array_mut)
        .ok_or("expected @graph array")?;
    let receipt_node = graph
        .iter_mut()
        .find(|node| {
            node.get("@id").and_then(Value::as_str)
                == Some("urn:searchright:receipt:receipt-demo-1")
        })
        .and_then(Value::as_object_mut)
        .ok_or("expected receipt entity in @graph")?;
    receipt_node.remove("numberOfItems");
    receipt_node.insert("contentSize".to_owned(), json!(1));

    let content_size_err = verify_preserved_evidence_package(&content_size_input);
    assert!(matches!(
        content_size_err,
        Err(ProvenanceError::Invariant(_))
    ));

    let mut altered_field_input = build_valid_replay_input()?;
    let altered_graph = altered_field_input
        .ro_crate
        .get_mut("@graph")
        .and_then(Value::as_array_mut)
        .ok_or("expected @graph array")?;
    let root_node = altered_graph
        .iter_mut()
        .find(|node| node.get("@id").and_then(Value::as_str) == Some("./"))
        .and_then(Value::as_object_mut)
        .ok_or("expected root ./ entity in @graph")?;
    root_node.insert(
        "description".to_owned(),
        Value::String("tampered root description".to_owned()),
    );

    let altered_err = verify_preserved_evidence_package(&altered_field_input);
    assert!(matches!(
        altered_err,
        Err(ProvenanceError::DigestMismatch { .. })
    ));

    Ok(())
}

#[test]
fn rejects_tampered_prov_o_cross_kind_edges() -> TestResult {
    let mut bad_derived_input = build_valid_replay_input()?;
    let derived_map = bad_derived_input
        .prov_o
        .get_mut("wasDerivedFrom")
        .and_then(Value::as_object_mut)
        .ok_or("expected wasDerivedFrom map")?;
    derived_map.insert(
        "sr:derivation-tampered-activity".to_owned(),
        json!({
            "prov:generatedEntity": "sr:event-event-002",
            "prov:usedEntity": "sr:event-event-001"
        }),
    );

    let derived_err = verify_preserved_evidence_package(&bad_derived_input);
    assert!(matches!(derived_err, Err(ProvenanceError::Invariant(_))));

    let mut bad_informed_input = build_valid_replay_input()?;
    let package_id = bad_informed_input.manifest.metadata.package_id.clone();
    let informed_map = bad_informed_input
        .prov_o
        .get_mut("wasInformedBy")
        .and_then(Value::as_object_mut)
        .ok_or("expected wasInformedBy map")?;
    informed_map.insert(
        "sr:informed-tampered-entity".to_owned(),
        json!({
            "prov:informed": format!("sr:manifest-{package_id}"),
            "prov:informant": format!("sr:csl-corpus-{package_id}")
        }),
    );

    let informed_err = verify_preserved_evidence_package(&bad_informed_input);
    assert!(matches!(informed_err, Err(ProvenanceError::Invariant(_))));

    Ok(())
}

#[test]
fn rejects_unresolved_sidecar_identity() -> TestResult {
    let mut input = build_valid_replay_input()?;
    let identity_entry = input
        .sidecars
        .identities
        .first_mut()
        .ok_or("expected identity sidecar entry")?;
    identity_entry.status = IdentityReconciliationStatus::Unverified;

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::UnresolvedIdentity { .. })
    ));

    Ok(())
}

#[test]
fn rejects_restricted_disclosure_under_public_redistributable() -> TestResult {
    let mut input = build_valid_replay_input()?;
    let rights_entry = input
        .sidecars
        .rights
        .first_mut()
        .ok_or("expected rights sidecar entry")?;
    rights_entry.redistribution_status = RightsRedistributionStatus::Restricted;

    let result = verify_preserved_evidence_package(&input);
    assert!(matches!(
        result,
        Err(ProvenanceError::RestrictedDisclosure { .. })
    ));

    Ok(())
}
