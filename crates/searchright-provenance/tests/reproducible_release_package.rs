//! Integration tests for reproducible release-package and versioned API contract verification.

#![forbid(unsafe_code)]

use evidence_search_core::canonical_blake3_hex;
use searchright_provenance::ProvenanceError;
use searchright_provenance::release_package::{
    CrateReleaseBoundaryEntry, ReproducibleReleasePackageInput, ReproducibleReleasePackageReport,
    VersionedApiContractCheck, verify_reproducible_release_package,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn blake3_fixture(label: &[u8]) -> String {
    format!("blake3:{}", canonical_blake3_hex(label))
}

fn valid_input() -> ReproducibleReleasePackageInput {
    ReproducibleReleasePackageInput {
        package_id: "release-pkg-2026-12-28".to_owned(),
        git_commit_sha: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        source_manifest_digest: blake3_fixture(b"source-manifest"),
        cargo_lock_digest: blake3_fixture(b"cargo-lock"),
        sbom_digest: blake3_fixture(b"sbom-spdx"),
        crate_entries: vec![
            CrateReleaseBoundaryEntry {
                crate_name: "searchright-contracts".to_owned(),
                version: "0.1.0-alpha.1".to_owned(),
                publish_flag_false: true,
                listed_in_public_packages: false,
                publish_ready: false,
            },
            CrateReleaseBoundaryEntry {
                crate_name: "searchright-provenance".to_owned(),
                version: "0.1.0".to_owned(),
                publish_flag_false: true,
                listed_in_public_packages: true,
                publish_ready: false,
            },
        ],
        api_contracts: vec![
            VersionedApiContractCheck {
                contract_id: "contract.provenance.manifest.v1".to_owned(),
                previous_version: "1.0.0".to_owned(),
                candidate_version: "1.1.0".to_owned(),
                breaking_change_detected: false,
            },
            VersionedApiContractCheck {
                contract_id: "contract.search.receipt.v0".to_owned(),
                previous_version: "0.1.0".to_owned(),
                candidate_version: "0.2.0".to_owned(),
                breaking_change_detected: true,
            },
        ],
        exact_head_gates_passed: true,
        claim_registry_or_publication_accepted: false,
    }
}

#[test]
fn verifies_valid_package_and_digest_is_order_invariant() -> TestResult {
    let baseline = valid_input();
    let report: ReproducibleReleasePackageReport = verify_reproducible_release_package(&baseline)?;

    assert_eq!(report.package_id, baseline.package_id);
    assert_eq!(report.git_commit_sha, baseline.git_commit_sha);
    assert!(report.exact_head_gates_passed);
    assert!(report.publication_blocked);
    assert_eq!(report.crate_count, 2);
    assert_eq!(report.api_contract_count, 2);
    assert!(report.package_digest.starts_with("blake3:"));
    assert_eq!(report.package_digest.len(), 71);
    assert!(
        report
            .claim_boundary
            .contains("does not constitute registry acceptance")
    );

    let mut shuffled = baseline;
    shuffled.crate_entries.reverse();
    shuffled.api_contracts.reverse();

    let shuffled_report = verify_reproducible_release_package(&shuffled)?;
    assert_eq!(shuffled_report.package_digest, report.package_digest);
    assert_eq!(shuffled_report, report);

    Ok(())
}

#[test]
fn rejects_claim_registry_or_publication_accepted() {
    let mut input = valid_input();
    input.claim_registry_or_publication_accepted = true;

    assert!(matches!(
        verify_reproducible_release_package(&input),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn rejects_publish_flag_false_unset_or_publish_ready_true() {
    let mut missing_publish_false = valid_input();
    if let Some(first) = missing_publish_false.crate_entries.first_mut() {
        first.publish_flag_false = false;
    }
    assert!(matches!(
        verify_reproducible_release_package(&missing_publish_false),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut marked_publish_ready = valid_input();
    if let Some(first) = marked_publish_ready.crate_entries.first_mut() {
        first.publish_ready = true;
    }
    assert!(matches!(
        verify_reproducible_release_package(&marked_publish_ready),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn rejects_when_exact_head_gates_not_passed() {
    let mut input = valid_input();
    input.exact_head_gates_passed = false;

    assert!(matches!(
        verify_reproducible_release_package(&input),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn enforces_semver_breaking_change_rules_for_v1_and_v0() -> TestResult {
    // 1.x breaking change without major bump must be rejected.
    let mut v1_minor_breaking = valid_input();
    if let Some(first) = v1_minor_breaking.api_contracts.first_mut() {
        first.previous_version = "1.0.0".to_owned();
        first.candidate_version = "1.1.0".to_owned();
        first.breaking_change_detected = true;
    }
    assert!(matches!(
        verify_reproducible_release_package(&v1_minor_breaking),
        Err(ProvenanceError::Invariant(_))
    ));

    // 1.x breaking change with major bump must succeed.
    let mut v1_major_breaking = valid_input();
    if let Some(first) = v1_major_breaking.api_contracts.first_mut() {
        first.previous_version = "1.2.3".to_owned();
        first.candidate_version = "2.0.0".to_owned();
        first.breaking_change_detected = true;
    }
    let major_report = verify_reproducible_release_package(&v1_major_breaking)?;
    assert!(major_report.publication_blocked);

    // 0.x breaking change with only patch bump must be rejected.
    let mut v0_patch_breaking = valid_input();
    if let Some(second) = v0_patch_breaking.api_contracts.get_mut(1) {
        second.previous_version = "0.1.0".to_owned();
        second.candidate_version = "0.1.1".to_owned();
        second.breaking_change_detected = true;
    }
    assert!(matches!(
        verify_reproducible_release_package(&v0_patch_breaking),
        Err(ProvenanceError::Invariant(_))
    ));

    // 0.x breaking change with minor bump is allowed (already exercised in valid_input).
    Ok(())
}

#[test]
fn rejects_semver_downgrade() {
    let mut input = valid_input();
    if let Some(first) = input.api_contracts.first_mut() {
        first.previous_version = "1.2.0".to_owned();
        first.candidate_version = "1.1.9".to_owned();
        first.breaking_change_detected = false;
    }

    assert!(matches!(
        verify_reproducible_release_package(&input),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn rejects_malformed_sha_digests_and_semver_strings() {
    let mut bad_sha_uppercase = valid_input();
    bad_sha_uppercase.git_commit_sha = "0123456789ABCDEF0123456789abcdef01234567".to_owned();
    assert!(matches!(
        verify_reproducible_release_package(&bad_sha_uppercase),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut bad_sha_length = valid_input();
    bad_sha_length.git_commit_sha = "0123456789abcdef".to_owned();
    assert!(matches!(
        verify_reproducible_release_package(&bad_sha_length),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut bad_manifest_digest = valid_input();
    bad_manifest_digest.source_manifest_digest = "sha256:0123".to_owned();
    assert!(matches!(
        verify_reproducible_release_package(&bad_manifest_digest),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut bad_lock_digest = valid_input();
    bad_lock_digest.cargo_lock_digest = format!("blake3:{}", "A".repeat(64));
    assert!(matches!(
        verify_reproducible_release_package(&bad_lock_digest),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut bad_sbom_digest = valid_input();
    bad_sbom_digest.sbom_digest = "blake3:abcd".to_owned();
    assert!(matches!(
        verify_reproducible_release_package(&bad_sbom_digest),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut bad_crate_semver = valid_input();
    if let Some(first) = bad_crate_semver.crate_entries.first_mut() {
        first.version = "v0.1.0".to_owned();
    }
    assert!(matches!(
        verify_reproducible_release_package(&bad_crate_semver),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut contract_with_prerelease = valid_input();
    if let Some(first) = contract_with_prerelease.api_contracts.first_mut() {
        first.candidate_version = "1.1.0-rc.1".to_owned();
    }
    assert!(matches!(
        verify_reproducible_release_package(&contract_with_prerelease),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn rejects_empty_lists_and_blank_identifiers() {
    let mut blank_pkg_id = valid_input();
    blank_pkg_id.package_id = "   ".to_owned();
    assert!(matches!(
        verify_reproducible_release_package(&blank_pkg_id),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut empty_crates = valid_input();
    empty_crates.crate_entries.clear();
    assert!(matches!(
        verify_reproducible_release_package(&empty_crates),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut blank_crate_name = valid_input();
    if let Some(first) = blank_crate_name.crate_entries.first_mut() {
        first.crate_name = "\t".to_owned();
    }
    assert!(matches!(
        verify_reproducible_release_package(&blank_crate_name),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut empty_contracts = valid_input();
    empty_contracts.api_contracts.clear();
    assert!(matches!(
        verify_reproducible_release_package(&empty_contracts),
        Err(ProvenanceError::Invariant(_))
    ));

    let mut blank_contract_id = valid_input();
    if let Some(first) = blank_contract_id.api_contracts.first_mut() {
        first.contract_id = String::new();
    }
    assert!(matches!(
        verify_reproducible_release_package(&blank_contract_id),
        Err(ProvenanceError::Invariant(_))
    ));
}

#[test]
fn rejects_duplicate_crate_and_contract_identifiers() {
    let mut dup_crate = valid_input();
    if let Some(first) = dup_crate.crate_entries.first().cloned() {
        dup_crate.crate_entries.push(first);
    }
    assert!(matches!(
        verify_reproducible_release_package(&dup_crate),
        Err(ProvenanceError::DuplicateIdentifier {
            kind: "crate",
            identifier,
        }) if identifier == "searchright-contracts"
    ));

    let mut dup_contract = valid_input();
    if let Some(first) = dup_contract.api_contracts.first().cloned() {
        dup_contract.api_contracts.push(first);
    }
    assert!(matches!(
        verify_reproducible_release_package(&dup_contract),
        Err(ProvenanceError::DuplicateIdentifier {
            kind: "api_contract",
            identifier,
        }) if identifier == "contract.provenance.manifest.v1"
    ));
}
