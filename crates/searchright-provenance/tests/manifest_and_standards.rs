//! Integration tests for deterministic evidence package manifests and RO-Crate 1.3 / W3C PROV-O exports.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_core::canonical_blake3_hex;
use searchright_contracts::{AuditEvent, ReviewPlan, SourceReceipt};
use searchright_provenance::ProvenanceError;
use searchright_provenance::manifest::{
    CodeEnvironmentRevision, EvidencePackageAsset, EvidencePackageAssetKind,
    EvidencePackageManifest, EvidencePackageMetadata, build_compliant_prov_o,
    build_compliant_ro_crate_1_3, build_evidence_manifest, verify_evidence_manifest,
};
use serde_json::Value;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn digest_of(bytes: &[u8]) -> String {
    format!("blake3:{}", canonical_blake3_hex(bytes))
}

fn fixture_provenance_inputs()
-> Result<(ReviewPlan, SourceReceipt, AuditEvent), Box<dyn std::error::Error>> {
    let plan: ReviewPlan =
        noyalib::from_str(include_str!("../../../contracts/examples/review-plan.yaml"))?;
    let mut receipt: SourceReceipt = noyalib::from_str(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    receipt.review_id.clone_from(&plan.review_id);
    receipt.endpoint = Some("https://example.org/search".to_owned());
    let event: AuditEvent =
        serde_json::from_str(include_str!("../../../contracts/examples/audit-event.json"))?;
    Ok((plan, receipt, event))
}

fn sample_metadata(review_id: &str, has_notary_proof: bool) -> EvidencePackageMetadata {
    EvidencePackageMetadata {
        package_id: "pkg-demo-001".to_owned(),
        review_id: review_id.to_owned(),
        package_schema_version: "org.searchright.evidence-package.v1".to_owned(),
        created_at: "2026-08-06T01:00:00Z".to_owned(),
        date_published: "2026-08-06".to_owned(),
        package_licence: "https://spdx.org/licenses/CC-BY-4.0".to_owned(),
        authors: vec![
            "Alice Researcher".to_owned(),
            "Bob Methodologist".to_owned(),
        ],
        is_live_evidence: false,
        has_notary_proof,
        claim_boundary:
            "Deterministic fixture package; does not attest live provider completeness.".to_owned(),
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

type SampleManifestAndBytes =
    Result<(EvidencePackageManifest, BTreeMap<String, Vec<u8>>), Box<dyn std::error::Error>>;

fn build_sample_manifest_and_bytes(review_id: &str) -> SampleManifestAndBytes {
    let csl_bytes = br#"[{"id":"study-1","type":"article-journal","title":"Sample"}]"#.to_vec();
    let sidecar_bytes = br#"{"schema_version":"org.searchright.csl-corpus-sidecars.v1"}"#.to_vec();
    let receipt_bytes = br#"{"receipt_id":"receipt-demo-1"}"#.to_vec();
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
    receipt_digests.insert("receipt-demo-1".to_owned(), digest_of(&receipt_bytes));

    let manifest = build_evidence_manifest(
        sample_metadata(review_id, true),
        sample_code_environment(),
        assets,
        native_query_digests,
        receipt_digests,
        digest_of(&csl_bytes),
        digest_of(&sidecar_bytes),
    )?;

    let mut actual_bytes = BTreeMap::new();
    actual_bytes.insert("corpus/bibliography.csl.json".to_owned(), csl_bytes);
    actual_bytes.insert("corpus/sidecars.json".to_owned(), sidecar_bytes);
    actual_bytes.insert("receipts/receipt-demo-1.json".to_owned(), receipt_bytes);
    actual_bytes.insert("queries/strategy-demo-1.json".to_owned(), query_bytes);
    actual_bytes.insert(
        "proofs/transcript-commitment.json".to_owned(),
        commitment_bytes,
    );

    Ok((manifest, actual_bytes))
}

fn collect_internal_references(value: &Value, refs: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_internal_references(item, refs);
            }
        }
        Value::Object(map) => {
            if let Some(target) = map.get("@id").and_then(Value::as_str)
                && target != "https://w3id.org/ro/crate/1.3"
            {
                refs.insert(target.to_owned());
            }
            for (key, child) in map {
                if key == "@id" {
                    continue;
                }
                collect_internal_references(child, refs);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn manifest_digest_is_deterministic_and_asset_order_invariant() -> TestResult {
    let (plan, _, _) = fixture_provenance_inputs()?;
    let csl_bytes = br#"[{"id":"study-1"}]"#;
    let receipt_bytes = br#"{"receipt_id":"receipt-1"}"#;
    let query_bytes = br#"{"query":"q1"}"#;

    let asset_a = local_asset(
        "asset-a",
        EvidencePackageAssetKind::CslBibliography,
        "a/bibliography.json",
        "application/json",
        csl_bytes,
    );
    let asset_b = local_asset(
        "asset-b",
        EvidencePackageAssetKind::SourceReceipt,
        "b/receipt.json",
        "application/json",
        receipt_bytes,
    );
    let asset_c = local_asset(
        "asset-c",
        EvidencePackageAssetKind::NativeQuery,
        "c/query.json",
        "application/json",
        query_bytes,
    );

    let mut query_digests = BTreeMap::new();
    query_digests.insert("q-1".to_owned(), digest_of(query_bytes));
    let mut receipt_digests = BTreeMap::new();
    receipt_digests.insert("r-1".to_owned(), digest_of(receipt_bytes));

    let first = build_evidence_manifest(
        sample_metadata(&plan.review_id, false),
        sample_code_environment(),
        vec![asset_a.clone(), asset_b.clone(), asset_c.clone()],
        query_digests.clone(),
        receipt_digests.clone(),
        digest_of(csl_bytes),
        digest_of(b"sidecars"),
    )?;

    let second = build_evidence_manifest(
        sample_metadata(&plan.review_id, false),
        sample_code_environment(),
        vec![asset_c, asset_a, asset_b],
        query_digests,
        receipt_digests,
        digest_of(csl_bytes),
        digest_of(b"sidecars"),
    )?;

    assert_eq!(first.manifest_digest, second.manifest_digest);
    assert_eq!(first, second);

    let paths: Vec<&str> = first
        .assets
        .iter()
        .map(|asset| asset.relative_path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec!["a/bibliography.json", "b/receipt.json", "c/query.json"]
    );

    let mut actual_bytes = BTreeMap::new();
    actual_bytes.insert("a/bibliography.json".to_owned(), csl_bytes.to_vec());
    actual_bytes.insert("b/receipt.json".to_owned(), receipt_bytes.to_vec());
    actual_bytes.insert("c/query.json".to_owned(), query_bytes.to_vec());
    verify_evidence_manifest(&first, &actual_bytes)?;

    Ok(())
}

#[test]
fn manifest_rejects_invalid_relative_paths_and_control_characters() -> TestResult {
    let bad_paths = [
        "",
        "   ",
        "/leading/slash.json",
        "trailing/slash/",
        "windows\\backslash.json",
        "double//slash.json",
        ".",
        "..",
        "./dot/prefix.json",
        "nested/./dot.json",
        "../escape.json",
        "nested/../escape.json",
        "control/char\n.json",
        "control/char\0.json",
    ];

    for bad_path in bad_paths {
        let asset = local_asset(
            "asset-bad-path",
            EvidencePackageAssetKind::NativeQuery,
            bad_path,
            "application/json",
            b"{}",
        );
        let result = build_evidence_manifest(
            sample_metadata("demo-review", false),
            sample_code_environment(),
            vec![asset],
            BTreeMap::new(),
            BTreeMap::new(),
            digest_of(b"csl"),
            digest_of(b"sidecars"),
        );
        assert!(
            matches!(result, Err(ProvenanceError::Invariant(_))),
            "expected Invariant rejection for bad relative_path `{bad_path}`"
        );
    }

    Ok(())
}

#[test]
fn manifest_rejects_has_notary_proof_without_transcript_commitment() -> TestResult {
    let query_bytes = br#"{"query":"q1"}"#;
    let query_asset = local_asset(
        "asset-query",
        EvidencePackageAssetKind::NativeQuery,
        "queries/q1.json",
        "application/json",
        query_bytes,
    );

    let rejected = build_evidence_manifest(
        sample_metadata("demo-review", true),
        sample_code_environment(),
        vec![query_asset.clone()],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    );
    assert!(matches!(rejected, Err(ProvenanceError::Invariant(_))));

    let commitment_asset = local_asset(
        "asset-commitment",
        EvidencePackageAssetKind::TranscriptCommitment,
        "proofs/commitment.json",
        "application/json",
        b"commitment",
    );
    let accepted = build_evidence_manifest(
        sample_metadata("demo-review", true),
        sample_code_environment(),
        vec![query_asset, commitment_asset],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    )?;
    assert!(accepted.metadata.has_notary_proof);

    Ok(())
}

#[test]
fn verify_manifest_rejects_missing_local_asset() -> TestResult {
    let (plan, _, _) = fixture_provenance_inputs()?;
    let (manifest, mut actual_bytes) = build_sample_manifest_and_bytes(&plan.review_id)?;
    actual_bytes.remove("corpus/bibliography.csl.json");

    let result = verify_evidence_manifest(&manifest, &actual_bytes);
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
fn verify_manifest_rejects_one_byte_tampered_asset() -> TestResult {
    let (plan, _, _) = fixture_provenance_inputs()?;
    let (manifest, mut actual_bytes) = build_sample_manifest_and_bytes(&plan.review_id)?;

    let tampered = actual_bytes
        .get_mut("corpus/bibliography.csl.json")
        .ok_or("expected corpus bytes in test fixture")?;
    let first_byte = tampered
        .first_mut()
        .ok_or("expected non-empty corpus bytes")?;
    *first_byte ^= 0x01;

    let result = verify_evidence_manifest(&manifest, &actual_bytes);
    assert!(matches!(
        result,
        Err(ProvenanceError::DigestMismatch { ref asset_id, .. }) if asset_id == "asset-csl"
    ));

    Ok(())
}

#[test]
fn verify_manifest_rejects_byte_size_mismatch() -> TestResult {
    let payload = b"exact-bytes";
    let mut asset = local_asset(
        "asset-size-check",
        EvidencePackageAssetKind::NativeQuery,
        "queries/size-check.json",
        "application/json",
        payload,
    );
    asset.byte_size = Some(999);

    let manifest = build_evidence_manifest(
        sample_metadata("demo-review", false),
        sample_code_environment(),
        vec![asset],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    )?;

    let mut actual_bytes = BTreeMap::new();
    actual_bytes.insert("queries/size-check.json".to_owned(), payload.to_vec());

    let result = verify_evidence_manifest(&manifest, &actual_bytes);
    assert!(matches!(result, Err(ProvenanceError::Invariant(_))));

    Ok(())
}

#[test]
fn verify_manifest_rejects_tampered_manifest_digest() -> TestResult {
    let (plan, _, _) = fixture_provenance_inputs()?;
    let (mut manifest, actual_bytes) = build_sample_manifest_and_bytes(&plan.review_id)?;
    let expected_digest = manifest.manifest_digest.clone();
    manifest.manifest_digest = format!("blake3:{}", "0".repeat(64));

    let result = verify_evidence_manifest(&manifest, &actual_bytes);
    assert!(matches!(
        result,
        Err(ProvenanceError::DigestMismatch {
            ref asset_id,
            ref expected,
            ref actual,
        }) if asset_id == &manifest.metadata.package_id
            && expected == &expected_digest
            && actual == &manifest.manifest_digest
    ));

    Ok(())
}

#[test]
fn reference_only_asset_passes_without_bytes_and_validates_supplied_bytes() -> TestResult {
    let mut missing_note_asset = reference_only_asset(
        "asset-ref-missing-note",
        "references/no-note.json",
        b"payload",
    );
    missing_note_asset.acquisition_note = None;
    let build_err = build_evidence_manifest(
        sample_metadata("demo-review", false),
        sample_code_environment(),
        vec![missing_note_asset],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    );
    assert!(matches!(build_err, Err(ProvenanceError::Invariant(_))));

    let ref_payload = b"restricted-payload-commitment";
    let ref_asset = reference_only_asset("asset-ref", "references/restricted.json", ref_payload);
    let manifest = build_evidence_manifest(
        sample_metadata("demo-review", false),
        sample_code_environment(),
        vec![ref_asset],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    )?;

    // Passes when bytes are omitted.
    verify_evidence_manifest(&manifest, &BTreeMap::new())?;

    // Passes when matching bytes are supplied.
    let mut matching_bytes = BTreeMap::new();
    matching_bytes.insert(
        "references/restricted.json".to_owned(),
        ref_payload.to_vec(),
    );
    verify_evidence_manifest(&manifest, &matching_bytes)?;

    // Fails closed if supplied bytes are tampered.
    let mut tampered_bytes = BTreeMap::new();
    tampered_bytes.insert(
        "references/restricted.json".to_owned(),
        b"tampered-restricted-payload".to_vec(),
    );
    let tampered_err = verify_evidence_manifest(&manifest, &tampered_bytes);
    assert!(matches!(
        tampered_err,
        Err(ProvenanceError::DigestMismatch { ref asset_id, .. }) if asset_id == "asset-ref"
    ));

    Ok(())
}

#[test]
fn ro_crate_1_3_builds_compliant_root_licence_receipts_files_and_resolves_ids() -> TestResult {
    let (plan, receipt, event) = fixture_provenance_inputs()?;
    let (manifest, _) = build_sample_manifest_and_bytes(&plan.review_id)?;

    let ro_crate = build_compliant_ro_crate_1_3(
        &plan,
        std::slice::from_ref(&receipt),
        std::slice::from_ref(&event),
        &manifest,
    )?;

    assert_eq!(
        ro_crate.get("@context").and_then(Value::as_str),
        Some("https://w3id.org/ro/crate/1.3/context")
    );

    let graph = ro_crate
        .get("@graph")
        .and_then(Value::as_array)
        .ok_or("expected @graph array")?;

    let root = graph
        .iter()
        .find(|node| node.get("@id").and_then(Value::as_str) == Some("./"))
        .ok_or("expected root ./ entity")?;
    assert_eq!(
        root.get("datePublished").and_then(Value::as_str),
        Some(manifest.metadata.date_published.as_str())
    );
    assert_eq!(
        root.pointer("/license/@id").and_then(Value::as_str),
        Some(manifest.metadata.package_licence.as_str())
    );

    let licence_node = graph
        .iter()
        .find(|node| {
            node.get("@id").and_then(Value::as_str)
                == Some(manifest.metadata.package_licence.as_str())
        })
        .ok_or("expected contextual metadata-only licence node")?;
    assert_eq!(
        licence_node.get("@type").and_then(Value::as_str),
        Some("CreativeWork")
    );
    assert_eq!(
        licence_node.get("name").and_then(Value::as_str),
        Some("Package metadata licence")
    );
    assert_eq!(
        licence_node.get("description").and_then(Value::as_str),
        Some(
            "Covers package metadata and original orchestration scripts only; never broadens rights to underlying abstracts, full text or restricted datasets."
        )
    );

    let receipt_node = graph
        .iter()
        .find(|node| {
            node.get("@id").and_then(Value::as_str)
                == Some("urn:searchright:receipt:receipt-demo-1")
        })
        .ok_or("expected receipt node")?;
    assert_eq!(
        receipt_node.get("numberOfItems").and_then(Value::as_u64),
        Some(receipt.records_retrieved)
    );
    assert!(
        receipt_node.get("contentSize").is_none(),
        "receipt entities must use numberOfItems, never contentSize"
    );

    let csl_file = graph
        .iter()
        .find(|node| {
            node.get("@id").and_then(Value::as_str) == Some("corpus/bibliography.csl.json")
        })
        .ok_or("expected local File asset")?;
    assert_eq!(csl_file.get("@type").and_then(Value::as_str), Some("File"));
    let expected_csl_asset = manifest
        .assets
        .iter()
        .find(|asset| asset.relative_path == "corpus/bibliography.csl.json")
        .ok_or("expected csl asset in manifest")?;
    assert_eq!(
        csl_file.get("contentSize").and_then(Value::as_u64),
        expected_csl_asset.byte_size
    );
    assert!(csl_file.get("sha256").is_none());

    let ref_node = graph
        .iter()
        .find(|node| {
            node.get("@id").and_then(Value::as_str)
                == Some("references/restricted-abstracts.descriptor.json")
        })
        .ok_or("expected reference-only asset node")?;
    assert_eq!(
        ref_node.get("@type").and_then(Value::as_str),
        Some("CreativeWork")
    );
    assert_eq!(
        ref_node.get("accessMode").and_then(Value::as_str),
        Some("reference_only")
    );
    assert!(ref_node.get("contentSize").is_none());
    assert!(
        ref_node
            .get("description")
            .and_then(Value::as_str)
            .is_some()
    );

    let defined_ids: BTreeSet<String> = graph
        .iter()
        .filter_map(|node| node.get("@id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    let mut referenced_ids = BTreeSet::new();
    for node in graph {
        if let Some(obj) = node.as_object() {
            for (key, value) in obj {
                if key == "@id" || key == "additionalProperty" {
                    continue;
                }
                collect_internal_references(value, &mut referenced_ids);
            }
        }
    }
    for target in &referenced_ids {
        assert!(
            defined_ids.contains(target),
            "internal @id reference `{target}` must resolve in @graph"
        );
    }

    Ok(())
}

#[test]
fn prov_o_emits_compliant_profile_activities_and_entities() -> TestResult {
    let (plan, receipt, first_event) = fixture_provenance_inputs()?;
    let mut second_event = first_event.clone();
    second_event.event_id = "event-002".to_owned();
    second_event.previous_hash = first_event.event_hash.clone();
    second_event.event_hash =
        "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".to_owned();

    let (manifest, _) = build_sample_manifest_and_bytes(&plan.review_id)?;
    let prov = build_compliant_prov_o(
        &plan,
        std::slice::from_ref(&receipt),
        &[second_event, first_event],
        &manifest,
    )?;

    assert_eq!(
        prov.get("sr:serializationProfile").and_then(Value::as_str),
        Some("W3C PROV-JSON Member Submission (2013)")
    );
    assert_eq!(
        prov.pointer("/prefix/prov").and_then(Value::as_str),
        Some("http://www.w3.org/ns/prov#")
    );

    let entities = prov
        .get("entity")
        .and_then(Value::as_object)
        .ok_or("expected entity map")?;
    let activities = prov
        .get("activity")
        .and_then(Value::as_object)
        .ok_or("expected activity map")?;

    let package_id = &manifest.metadata.package_id;
    assert!(entities.contains_key(&format!("sr:review-{}", plan.review_id)));
    assert!(entities.contains_key(&format!("sr:receipt-{}", receipt.receipt_id)));
    assert!(entities.contains_key(&format!("sr:csl-corpus-{package_id}")));
    assert!(entities.contains_key(&format!("sr:sidecars-{package_id}")));
    assert!(entities.contains_key(&format!("sr:manifest-{package_id}")));
    assert!(activities.contains_key("sr:event-event-001"));
    assert!(activities.contains_key("sr:event-event-002"));
    assert!(activities.contains_key(&format!("sr:package-build-{package_id}")));

    let informed_by = prov
        .get("wasInformedBy")
        .and_then(Value::as_object)
        .ok_or("expected wasInformedBy map")?;
    assert_eq!(informed_by.len(), 1);
    for relation in informed_by.values() {
        let informed = relation
            .get("prov:informed")
            .and_then(Value::as_str)
            .ok_or("expected prov:informed")?;
        let informant = relation
            .get("prov:informant")
            .and_then(Value::as_str)
            .ok_or("expected prov:informant")?;
        assert!(activities.contains_key(informed));
        assert!(activities.contains_key(informant));
    }

    let derived_from = prov
        .get("wasDerivedFrom")
        .and_then(Value::as_object)
        .ok_or("expected wasDerivedFrom map")?;
    assert_eq!(derived_from.len(), 3);
    for relation in derived_from.values() {
        let generated = relation
            .get("prov:generatedEntity")
            .and_then(Value::as_str)
            .ok_or("expected prov:generatedEntity")?;
        let used_entity = relation
            .get("prov:usedEntity")
            .and_then(Value::as_str)
            .ok_or("expected prov:usedEntity")?;
        assert!(
            entities.contains_key(generated),
            "wasDerivedFrom generatedEntity `{generated}` must be an entity"
        );
        assert!(
            entities.contains_key(used_entity),
            "wasDerivedFrom usedEntity `{used_entity}` must be an entity"
        );
        assert!(!activities.contains_key(generated));
        assert!(!activities.contains_key(used_entity));
    }

    let generated_by = prov
        .get("wasGeneratedBy")
        .and_then(Value::as_object)
        .ok_or("expected wasGeneratedBy map")?;
    let manifest_gen = generated_by
        .get(&format!("sr:generation-manifest-{package_id}"))
        .ok_or("expected manifest generation edge")?;
    assert_eq!(
        manifest_gen.get("prov:entity").and_then(Value::as_str),
        Some(format!("sr:manifest-{package_id}").as_str())
    );
    assert_eq!(
        manifest_gen.get("prov:activity").and_then(Value::as_str),
        Some(format!("sr:package-build-{package_id}").as_str())
    );

    let used = prov
        .get("used")
        .and_then(Value::as_object)
        .ok_or("expected used map")?;
    assert!(used.contains_key(&format!("sr:usage-corpus-{package_id}")));
    assert!(used.contains_key(&format!("sr:usage-sidecars-{package_id}")));
    assert!(used.contains_key(&format!(
        "sr:usage-receipt-{package_id}-{}",
        receipt.receipt_id
    )));

    Ok(())
}

#[test]
fn standards_builders_reject_cross_review_manifest_and_duplicate_assets() -> TestResult {
    let (plan, receipt, event) = fixture_provenance_inputs()?;
    let (foreign_manifest, _) = build_sample_manifest_and_bytes("different-review")?;

    let ro_err = build_compliant_ro_crate_1_3(
        &plan,
        std::slice::from_ref(&receipt),
        std::slice::from_ref(&event),
        &foreign_manifest,
    );
    assert!(matches!(
        ro_err,
        Err(ProvenanceError::ReviewMismatch {
            kind: "manifest",
            ..
        })
    ));

    let prov_err = build_compliant_prov_o(
        &plan,
        std::slice::from_ref(&receipt),
        std::slice::from_ref(&event),
        &foreign_manifest,
    );
    assert!(matches!(
        prov_err,
        Err(ProvenanceError::ReviewMismatch {
            kind: "manifest",
            ..
        })
    ));

    let dup_asset_a = local_asset(
        "dup-id",
        EvidencePackageAssetKind::NativeQuery,
        "queries/a.json",
        "application/json",
        b"a",
    );
    let dup_asset_b = local_asset(
        "dup-id",
        EvidencePackageAssetKind::NativeQuery,
        "queries/b.json",
        "application/json",
        b"b",
    );
    let dup_id_err = build_evidence_manifest(
        sample_metadata(&plan.review_id, false),
        sample_code_environment(),
        vec![dup_asset_a, dup_asset_b],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    );
    assert!(matches!(
        dup_id_err,
        Err(ProvenanceError::DuplicateIdentifier { kind: "asset", .. })
    ));

    let dup_path_a = local_asset(
        "id-1",
        EvidencePackageAssetKind::NativeQuery,
        "queries/same.json",
        "application/json",
        b"a",
    );
    let dup_path_b = local_asset(
        "id-2",
        EvidencePackageAssetKind::NativeQuery,
        "queries/same.json",
        "application/json",
        b"b",
    );
    let dup_path_err = build_evidence_manifest(
        sample_metadata(&plan.review_id, false),
        sample_code_environment(),
        vec![dup_path_a, dup_path_b],
        BTreeMap::new(),
        BTreeMap::new(),
        digest_of(b"csl"),
        digest_of(b"sidecars"),
    );
    assert!(matches!(
        dup_path_err,
        Err(ProvenanceError::DuplicateIdentifier {
            kind: "asset path",
            ..
        })
    ));

    Ok(())
}
