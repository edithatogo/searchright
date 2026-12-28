//! External RO-Crate 1.3 export qualification test for Track 42.5.
//!
//! Always validates deterministic manifest, RO-Crate 1.3, PROV-O, and tamper/missing-asset
//! rejection. When `SEARCHRIGHT_QUAL_OUT_DIR` is set, writes a complete on-disk RO-Crate 1.3
//! directory (`ro-crate/ro-crate-metadata.json`, `ro-crate/prov-o.json`, and all local data
//! entity files referenced by the manifest) for independent validation with `rocrate` /
//! `roc-validator`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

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
    EvidencePackageMetadata, SidecarDisclosurePolicy, build_compliant_prov_o,
    build_compliant_ro_crate_1_3, build_evidence_manifest, verify_sidecars_for_provenance,
};
use serde_json::json;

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

fn build_qualification_package() -> Result<PreservedPackageReplayInput, Box<dyn std::error::Error>>
{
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
    "event-qual-002".clone_into(&mut second_event.event_id);
    second_event
        .previous_hash
        .clone_from(&first_event.event_hash);
    "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210"
        .clone_into(&mut second_event.event_hash);

    let receipts = vec![receipt];
    let events = vec![first_event, second_event];

    let csl_bytes = br#"[{"id":"csl-1","type":"article-journal","title":"Qualification Study One"},{"id":"csl-2","type":"article-journal","title":"Qualification Study Two"}]"#.to_vec();
    let csl_revision = digest_of(&csl_bytes);

    let receipt_id = receipts
        .first()
        .map(|entry| entry.receipt_id.as_str())
        .ok_or("expected sample receipt")?;

    let sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: "corpus-rocrate-qual-001".to_owned(),
        bibliography_revision: csl_revision.clone(),
        canonical_write_permitted: false,
        rights: vec![
            RightsSidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_observation_id: "obs-1".to_owned(),
                redistribution_status: RightsRedistributionStatus::Permitted,
                licence_expression: Some("CC-BY-4.0".to_owned()),
                access_partition: "public".to_owned(),
                full_text_retained: false,
                policy_note: Some("Synthetic qualification fixture.".to_owned()),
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
                run_id: "run-qual-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                captured_at: "2026-12-28T00:00:00Z".to_owned(),
                transform_note: None,
            },
            LineageSidecarEntry {
                csl_id: "csl-2".to_owned(),
                field_path: "title".to_owned(),
                source_observation_id: "obs-2".to_owned(),
                run_id: "run-qual-1".to_owned(),
                attempt_id: "attempt-1".to_owned(),
                provider_id: "pubmed-fixture".to_owned(),
                captured_at: "2026-12-28T00:05:00Z".to_owned(),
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
            cited_external_id: Some("10.1000/qual-2".to_owned()),
            source_observation_id: "obs-1".to_owned(),
            status: CitationEdgeStatus::Observed,
        }],
        affiliations: vec![AffiliationSidecarEntry {
            csl_id: "csl-1".to_owned(),
            author_index: 0,
            author_surface: "Ada Lovelace".to_owned(),
            institution_name: "Example Research Institute".to_owned(),
            ror_id: Some("https://example.org/ror/000000001".to_owned()),
            orcid: None,
            country_code: Some("AU".to_owned()),
            source_observation_id: "obs-1".to_owned(),
        }],
        identities: vec![
            IdentitySidecarEntry {
                csl_id: "csl-1".to_owned(),
                source_system: "doi".to_owned(),
                external_id: "10.1000/qual-1".to_owned(),
                reconciliation_owner: "curator".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
            IdentitySidecarEntry {
                csl_id: "csl-2".to_owned(),
                source_system: "doi".to_owned(),
                external_id: "10.1000/qual-2".to_owned(),
                reconciliation_owner: "curator".to_owned(),
                status: IdentityReconciliationStatus::Exact,
            },
        ],
    };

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
    let query_bytes = br#"{"query":"evidence synthesis[Title/Abstract]"}"#.to_vec();
    let commitment_bytes = br#"{"commitment_version":"v1","note":"fixture only"}"#.to_vec();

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
            "receipts/receipt-qual-1.json",
            "application/json",
            &receipt_bytes,
        ),
        local_asset(
            "asset-query",
            EvidencePackageAssetKind::NativeQuery,
            "queries/strategy-qual-1.json",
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
    ];

    let mut native_query_digests = BTreeMap::new();
    native_query_digests.insert("strategy-qual-1".to_owned(), digest_of(&query_bytes));

    let mut receipt_digests = BTreeMap::new();
    receipt_digests.insert(receipt_id.to_owned(), digest_of(&receipt_bytes));

    let manifest = build_evidence_manifest(
        EvidencePackageMetadata {
            package_id: "pkg-rocrate-qual-001".to_owned(),
            review_id: plan.review_id.clone(),
            package_schema_version: "org.searchright.evidence-package.v1".to_owned(),
            created_at: "2026-12-28T01:00:00Z".to_owned(),
            date_published: "2026-12-28".to_owned(),
            package_licence: "https://spdx.org/licenses/CC-BY-4.0.html".to_owned(),
            authors: vec!["Ada Lovelace".to_owned()],
            is_live_evidence: false,
            has_notary_proof: false,
            claim_boundary:
                "Synthetic fixture package for external RO-Crate 1.3 schema validation.".to_owned(),
        },
        CodeEnvironmentRevision {
            software_name: "searchright".to_owned(),
            software_version: "0.1.0-alpha.1".to_owned(),
            git_commit_sha: "9545e2613f7972ed3c0eac8e6643a4afc66cab5a".to_owned(),
            rust_toolchain: "1.97.1".to_owned(),
            lockfile_digest_blake3: digest_of(b"Cargo.lock fixture digest"),
            os_arch: "x86_64-unknown-linux-gnu".to_owned(),
            profile_id: "ci-deterministic-v1".to_owned(),
        },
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
    asset_bytes.insert("receipts/receipt-qual-1.json".to_owned(), receipt_bytes);
    asset_bytes.insert("queries/strategy-qual-1.json".to_owned(), query_bytes);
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
fn ro_crate_1_3_package_replays_and_rejects_missing_or_tampered_assets() -> TestResult {
    let input = build_qualification_package()?;
    let report: PreservedReplayReport = verify_preserved_evidence_package(&input)?;
    assert!(report.ro_crate_matches);

    // Negative: missing referenced asset fails closed.
    let mut missing = input.clone();
    missing.asset_bytes.remove("corpus/bibliography.csl.json");
    assert!(verify_preserved_evidence_package(&missing).is_err());

    // Negative: tampered asset bytes fail closed.
    let mut tampered = input.clone();
    if let Some(bytes) = tampered.asset_bytes.get_mut("queries/strategy-qual-1.json") {
        bytes.push(b' ');
    }
    assert!(verify_preserved_evidence_package(&tampered).is_err());

    if let Some(out_dir) = std::env::var_os("SEARCHRIGHT_QUAL_OUT_DIR") {
        let crate_dir = PathBuf::from(out_dir).join("ro-crate");
        fs::create_dir_all(&crate_dir)?;
        fs::write(
            crate_dir.join("ro-crate-metadata.json"),
            serde_json::to_string_pretty(&input.ro_crate)?,
        )?;
        fs::write(
            crate_dir.join("prov-o.json"),
            serde_json::to_string_pretty(&input.prov_o)?,
        )?;
        fs::write(
            crate_dir.join("evidence-manifest.json"),
            serde_json::to_string_pretty(&input.manifest)?,
        )?;
        for (rel_path, bytes) in &input.asset_bytes {
            let full = crate_dir.join(rel_path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(full, bytes)?;
        }
        let summary = json!({
            "package_id": input.manifest.metadata.package_id,
            "verified_asset_count": report.verified_asset_count,
            "ro_crate_matches": report.ro_crate_matches,
            "local_assets_written": input.asset_bytes.len(),
            "ro_crate_context": input.ro_crate.get("@context"),
        });
        fs::write(
            crate_dir.join("export-summary.json"),
            serde_json::to_string_pretty(&summary)?,
        )?;
    }

    Ok(())
}
