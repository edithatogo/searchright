//! Integration coverage tests for preserved-input replay invariants in `searchright-provenance`.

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
    PreservedPackageReplayInput, verify_preserved_evidence_package,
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

fn build_replay_input(
    csl_revision_override: Option<String>,
) -> Result<PreservedPackageReplayInput, Box<dyn std::error::Error>> {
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

    let csl_bytes = br#"[{"id":"csl-1","type":"article-journal","title":"Study One"}]"#.to_vec();
    let manifest_csl_revision = digest_of(&csl_bytes);
    let sidecar_csl_revision =
        csl_revision_override.unwrap_or_else(|| manifest_csl_revision.clone());

    let receipt_id = receipts
        .first()
        .map(|entry| entry.receipt_id.as_str())
        .ok_or("expected sample receipt")?;
    let sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-alpha".to_owned(),
        bibliography_revision: sidecar_csl_revision,
        canonical_write_permitted: false,
        rights: vec![RightsSidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            redistribution_status: RightsRedistributionStatus::Permitted,
            licence_expression: Some("CC-BY-4.0".to_owned()),
            access_partition: "public".to_owned(),
            full_text_retained: true,
            policy_note: Some("open access full text".to_owned()),
        }],
        lineage: vec![LineageSidecarEntry {
            csl_id: "csl-1".to_owned(),
            field_path: "title".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            run_id: "run-demo-1".to_owned(),
            attempt_id: "attempt-1".to_owned(),
            provider_id: "pubmed-fixture".to_owned(),
            captured_at: "2026-08-06T00:00:00Z".to_owned(),
            transform_note: Some("normalised whitespace".to_owned()),
        }],
        source_records: vec![SourceRecordSidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_observation_id: "obs-1".to_owned(),
            source_receipt_id: receipt_id.to_owned(),
            provider_id: "pubmed-fixture".to_owned(),
            native_id: "native-1".to_owned(),
            raw_payload_digest: format!("blake3:{SAMPLE_HEX_64}"),
            media_type: "application/json".to_owned(),
            is_live_observation: false,
        }],
        citation_edges: vec![CitationEdgeSidecarEntry {
            citing_csl_id: "csl-1".to_owned(),
            cited_csl_id: None,
            cited_external_id: Some("10.1000/example-2".to_owned()),
            source_observation_id: "obs-1".to_owned(),
            status: CitationEdgeStatus::Observed,
        }],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "csl-1".to_owned(),
            author_index: 0,
            author_surface: "Ada Lovelace".to_owned(),
            institution_name: "Example Research Institute".to_owned(),
            ror_id: Some("https://example.org/ror/inst-1".to_owned()),
            orcid: Some("0000-0000-0000-0001".to_owned()),
            country_code: Some("GB".to_owned()),
            source_observation_id: "obs-1".to_owned(),
        }],
        identities: vec![IdentitySidecarEntry {
            csl_id: "csl-1".to_owned(),
            source_system: "doi".to_owned(),
            external_id: "10.1000/example-1".to_owned(),
            reconciliation_owner: "curator".to_owned(),
            status: IdentityReconciliationStatus::Exact,
        }],
    };
    let expected_csl_ids = id_set(&["csl-1"]);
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
    let assets = vec![
        EvidencePackageAsset {
            asset_id: "asset-csl".to_owned(),
            kind: EvidencePackageAssetKind::CslBibliography,
            relative_path: "corpus/bibliography.csl.json".to_owned(),
            media_type: "application/vnd.citationstyles.csl+json".to_owned(),
            digest_blake3: digest_of(&csl_bytes),
            byte_size: u64::try_from(csl_bytes.len()).ok(),
            reference_only: false,
            licence_expression: Some("CC-BY-4.0".to_owned()),
            access_partition: "public".to_owned(),
            acquisition_note: None,
        },
        EvidencePackageAsset {
            asset_id: "asset-sidecars".to_owned(),
            kind: EvidencePackageAssetKind::SidecarBundle,
            relative_path: "corpus/sidecars.json".to_owned(),
            media_type: "application/json".to_owned(),
            digest_blake3: digest_of(&sidecar_bytes),
            byte_size: u64::try_from(sidecar_bytes.len()).ok(),
            reference_only: false,
            licence_expression: Some("CC-BY-4.0".to_owned()),
            access_partition: "public".to_owned(),
            acquisition_note: None,
        },
        EvidencePackageAsset {
            asset_id: "asset-receipt".to_owned(),
            kind: EvidencePackageAssetKind::SourceReceipt,
            relative_path: "receipts/receipt-demo-1.json".to_owned(),
            media_type: "application/json".to_owned(),
            digest_blake3: digest_of(&receipt_bytes),
            byte_size: u64::try_from(receipt_bytes.len()).ok(),
            reference_only: false,
            licence_expression: Some("CC-BY-4.0".to_owned()),
            access_partition: "public".to_owned(),
            acquisition_note: None,
        },
    ];

    let mut receipt_digests = BTreeMap::new();
    receipt_digests.insert(receipt_id.to_owned(), digest_of(&receipt_bytes));

    let metadata = EvidencePackageMetadata {
        package_id: "pkg-cov-001".to_owned(),
        review_id: plan.review_id.clone(),
        package_schema_version: "org.searchright.evidence-package.v1".to_owned(),
        created_at: "2026-08-06T01:00:00Z".to_owned(),
        date_published: "2026-08-06".to_owned(),
        package_licence: "https://example.org/licences/CC-BY-4.0".to_owned(),
        authors: vec!["Alice Researcher".to_owned()],
        is_live_evidence: false,
        has_notary_proof: false,
        claim_boundary: "Deterministic coverage fixture.".to_owned(),
    };
    let code_env = CodeEnvironmentRevision {
        software_name: "searchright".to_owned(),
        software_version: "0.1.0-alpha.1".to_owned(),
        git_commit_sha: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        rust_toolchain: "1.97.1".to_owned(),
        lockfile_digest_blake3: digest_of(b"Cargo.lock fixture bytes"),
        os_arch: "x86_64-unknown-linux-gnu".to_owned(),
        profile_id: "ci-deterministic-v1".to_owned(),
    };

    let manifest = build_evidence_manifest(
        metadata,
        code_env,
        assets,
        BTreeMap::new(),
        receipt_digests,
        manifest_csl_revision,
        sidecar_summary.summary_digest,
    )?;

    let ro_crate = build_compliant_ro_crate_1_3(&plan, &receipts, &events, &manifest)?;
    let prov_o = build_compliant_prov_o(&plan, &receipts, &events, &manifest)?;

    let mut asset_bytes = BTreeMap::new();
    asset_bytes.insert("corpus/bibliography.csl.json".to_owned(), csl_bytes);
    asset_bytes.insert("corpus/sidecars.json".to_owned(), sidecar_bytes);
    asset_bytes.insert("receipts/receipt-demo-1.json".to_owned(), receipt_bytes);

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
fn rejects_csl_revision_mismatch_and_prov_o_digest_mismatch() -> TestResult {
    let mismatch_csl = build_replay_input(Some(digest_of(b"other-csl-revision")))?;
    let csl_err = verify_preserved_evidence_package(&mismatch_csl);
    assert!(matches!(
        csl_err,
        Err(ProvenanceError::DigestMismatch { ref asset_id, .. })
            if asset_id == "csl-revision:pkg-cov-001"
    ));

    let mut prov_tampered = build_replay_input(None)?;
    let prov_obj = prov_tampered
        .prov_o
        .as_object_mut()
        .ok_or("expected PROV-O object")?;
    prov_obj.insert("note".to_owned(), json!("tampered"));
    let prov_err = verify_preserved_evidence_package(&prov_tampered);
    assert!(matches!(
        prov_err,
        Err(ProvenanceError::DigestMismatch { ref asset_id, .. })
            if asset_id == "prov-o:pkg-cov-001"
    ));
    Ok(())
}

#[test]
fn rejects_ro_crate_structural_invariant_failures() -> TestResult {
    let base = build_replay_input(None)?;

    let cases = [
        json!({}),
        json!({"@graph": [123]}),
        json!({"@graph": [{}]}),
        json!({"@graph": [{"@id": "   "}]}),
        json!({"@graph": [{"@id": "urn:searchright:receipt:receipt-demo-1"}]}),
        json!({"@graph": [{"@id": "ro-crate-metadata.json"}]}),
        json!({"@graph": [{"@id": "./"}]}),
        json!({"@graph": [{"@id": "./", "datePublished": "2026-08-06"}]}),
        json!({
            "@graph": [
                {
                    "@id": "./",
                    "datePublished": "2026-08-06",
                    "license": {"@id": "https://example.org/licences/CC-BY-4.0"},
                    "mentions": {"@id": "urn:missing:target"}
                },
                {"@id": "https://example.org/licences/CC-BY-4.0"}
            ]
        }),
    ];

    for bad_ro_crate in cases {
        let mut input = base.clone();
        input.ro_crate = bad_ro_crate;
        assert!(matches!(
            verify_preserved_evidence_package(&input),
            Err(ProvenanceError::Invariant(_))
        ));
    }

    // Exercise nested object traversal in verify_ro_crate_value_references when child keys exist.
    let mut nested_bad = base;
    let graph = nested_bad
        .ro_crate
        .get_mut("@graph")
        .and_then(Value::as_array_mut)
        .ok_or("expected @graph array")?;
    let root = graph
        .iter_mut()
        .find(|node| node.get("@id").and_then(Value::as_str) == Some("./"))
        .and_then(Value::as_object_mut)
        .ok_or("expected root ./ entity")?;
    root.insert(
        "publisher".to_owned(),
        json!({"@id": "./", "contact": {"@id": "urn:missing:nested"}}),
    );
    assert!(matches!(
        verify_preserved_evidence_package(&nested_bad),
        Err(ProvenanceError::Invariant(_))
    ));
    Ok(())
}

#[test]
fn rejects_prov_o_structural_invariant_failures() -> TestResult {
    let base = build_replay_input(None)?;

    let cases = [
        json!({}),
        json!({"entity": {}}),
        json!({"entity": {}, "activity": {}, "wasDerivedFrom": []}),
        json!({"entity": {}, "activity": {}, "wasDerivedFrom": {"e1": 123}}),
        json!({"entity": {}, "activity": {}, "wasDerivedFrom": {"e1": {}}}),
        json!({
            "entity": {"ent-1": {}},
            "activity": {},
            "wasDerivedFrom": {"e1": {"prov:generatedEntity": "ent-1"}}
        }),
        json!({
            "entity": {"ent-1": {}},
            "activity": {"act-1": {}},
            "wasDerivedFrom": {
                "e1": {"prov:generatedEntity": "ent-1", "prov:usedEntity": "act-1"}
            }
        }),
        json!({"entity": {}, "activity": {}, "wasInformedBy": []}),
        json!({"entity": {}, "activity": {}, "wasInformedBy": {"i1": 123}}),
        json!({"entity": {}, "activity": {}, "wasInformedBy": {"i1": {}}}),
        json!({
            "entity": {},
            "activity": {"act-1": {}},
            "wasInformedBy": {"i1": {"prov:informed": "act-1"}}
        }),
        json!({
            "entity": {"ent-1": {}},
            "activity": {"act-1": {}},
            "wasInformedBy": {
                "i1": {"prov:informed": "act-1", "prov:informant": "ent-1"}
            }
        }),
    ];

    for bad_prov_o in cases {
        let mut input = base.clone();
        input.prov_o = bad_prov_o;
        assert!(matches!(
            verify_preserved_evidence_package(&input),
            Err(ProvenanceError::Invariant(_))
        ));
    }
    Ok(())
}
