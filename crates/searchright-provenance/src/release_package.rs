//! Reproducible release package and versioned API contract boundary verification.
//!
//! This module verifies deterministic release-package inputs and API contract
//! version compatibility while enforcing a strict non-publication boundary:
//! verification never claims registry acceptance or package publication.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use evidence_search_core::canonical_json_blake3_hex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ProvenanceError;

const RELEASE_PACKAGE_DIGEST_DOMAIN: &str = "searchright/reproducible-release-package/v1\n";
const RELEASE_PACKAGE_CLAIM_BOUNDARY: &str = "Reproducible package and versioned API contract verification only; does not constitute registry acceptance or package publication.";

/// Release-boundary status recorded for a single workspace crate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CrateReleaseBoundaryEntry {
    /// Cargo package name of the crate.
    pub crate_name: String,
    /// Declared crate `SemVer` version (`MAJOR.MINOR.PATCH` with optional `-prerelease`).
    pub version: String,
    /// Whether `publish = false` remains enforced in the crate manifest.
    pub publish_flag_false: bool,
    /// Whether the crate is listed in the repository public-packages manifest.
    pub listed_in_public_packages: bool,
    /// Whether the crate is marked ready for publication (must remain `false`).
    pub publish_ready: bool,
}

/// Versioned API contract compatibility check between two strict `SemVer` releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionedApiContractCheck {
    /// Stable identifier of the versioned API contract.
    pub contract_id: String,
    /// Baseline strict `MAJOR.MINOR.PATCH` version.
    pub previous_version: String,
    /// Candidate strict `MAJOR.MINOR.PATCH` version.
    pub candidate_version: String,
    /// Whether a breaking API or schema change was detected relative to `previous_version`.
    pub breaking_change_detected: bool,
}

/// Input payload for verifying a reproducible release package and its API contracts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReproducibleReleasePackageInput {
    /// Stable identifier for this release-package candidate.
    pub package_id: String,
    /// Exact 40-character lowercase hexadecimal `Git` commit SHA.
    pub git_commit_sha: String,
    /// `BLAKE3` digest of the source manifest (`blake3:<64 lowercase hex>`).
    pub source_manifest_digest: String,
    /// `BLAKE3` digest of `Cargo.lock` (`blake3:<64 lowercase hex>`).
    pub cargo_lock_digest: String,
    /// `BLAKE3` digest of the generated `SBOM` (`blake3:<64 lowercase hex>`).
    pub sbom_digest: String,
    /// Non-empty list of workspace crate release-boundary entries.
    pub crate_entries: Vec<CrateReleaseBoundaryEntry>,
    /// Non-empty list of versioned API contract compatibility checks.
    pub api_contracts: Vec<VersionedApiContractCheck>,
    /// Whether all required verification gates passed on the exact `git_commit_sha`.
    pub exact_head_gates_passed: bool,
    /// Caller claim asserting registry or publication acceptance (must be `false`).
    pub claim_registry_or_publication_accepted: bool,
}

/// Deterministic report produced by [`verify_reproducible_release_package`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReproducibleReleasePackageReport {
    /// Stable identifier of the verified release-package candidate.
    pub package_id: String,
    /// Exact 40-character lowercase hexadecimal `Git` commit SHA.
    pub git_commit_sha: String,
    /// Whether exact-head gates were attested as passed.
    pub exact_head_gates_passed: bool,
    /// Always `true`: package verification never authorizes or claims publication.
    pub publication_blocked: bool,
    /// Number of verified crate release-boundary entries.
    pub crate_count: u64,
    /// Number of verified versioned API contract checks.
    pub api_contract_count: u64,
    /// Order-invariant `BLAKE3` digest (`blake3:<64 lowercase hex>`) over canonical sorted inputs.
    pub package_digest: String,
    /// Explicit claim-boundary statement denying registry or publication acceptance.
    pub claim_boundary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct StrictSemVer {
    major: u64,
    minor: u64,
    patch: u64,
}

impl StrictSemVer {
    const fn allows_breaking_upgrade_from(self, previous: Self) -> bool {
        self.major > previous.major || (previous.major == 0 && self.minor > previous.minor)
    }
}

/// Verify reproducible release-package invariants and API contract versioning rules fail-closed.
///
/// Sorting copies of `crate_entries` and `api_contracts` before hashing ensures `package_digest`
/// is independent of input ordering. Verification always reports `publication_blocked: true` and
/// rejects any input attempting to claim registry or publication acceptance.
pub fn verify_reproducible_release_package(
    input: &ReproducibleReleasePackageInput,
) -> Result<ReproducibleReleasePackageReport, ProvenanceError> {
    require_clean_text(&input.package_id, "package_id")?;

    if !is_lowercase_hex_len(&input.git_commit_sha, 40) {
        return Err(ProvenanceError::Invariant(
            "`git_commit_sha` must be exactly 40 lowercase ASCII hexadecimal characters".to_owned(),
        ));
    }

    validate_blake3_digest(&input.source_manifest_digest, "source_manifest_digest")?;
    validate_blake3_digest(&input.cargo_lock_digest, "cargo_lock_digest")?;
    validate_blake3_digest(&input.sbom_digest, "sbom_digest")?;

    if input.claim_registry_or_publication_accepted {
        return Err(ProvenanceError::Invariant(
            "reproducible release package verification cannot claim registry or publication acceptance"
                .to_owned(),
        ));
    }

    if !input.exact_head_gates_passed {
        return Err(ProvenanceError::Invariant(
            "`exact_head_gates_passed` must be true for release package verification".to_owned(),
        ));
    }

    if input.crate_entries.is_empty() {
        return Err(ProvenanceError::Invariant(
            "`crate_entries` must not be empty".to_owned(),
        ));
    }

    let mut seen_crates = BTreeSet::new();
    for entry in &input.crate_entries {
        require_clean_text(&entry.crate_name, "crate_entry.crate_name")?;
        if !seen_crates.insert(entry.crate_name.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "crate",
                identifier: entry.crate_name.clone(),
            });
        }
        parse_semver(&entry.version, true, "crate_entry.version")?;
        if !entry.publish_flag_false {
            return Err(ProvenanceError::Invariant(format!(
                "crate `{}` must keep `publish_flag_false` set to true",
                entry.crate_name
            )));
        }
        if entry.publish_ready {
            return Err(ProvenanceError::Invariant(format!(
                "crate `{}` cannot set `publish_ready` to true during non-publishing verification",
                entry.crate_name
            )));
        }
    }

    if input.api_contracts.is_empty() {
        return Err(ProvenanceError::Invariant(
            "`api_contracts` must not be empty".to_owned(),
        ));
    }

    let mut seen_contracts = BTreeSet::new();
    for contract in &input.api_contracts {
        require_clean_text(&contract.contract_id, "api_contract.contract_id")?;
        if !seen_contracts.insert(contract.contract_id.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "api_contract",
                identifier: contract.contract_id.clone(),
            });
        }
        let previous = parse_semver(
            &contract.previous_version,
            false,
            "api_contract.previous_version",
        )?;
        let candidate = parse_semver(
            &contract.candidate_version,
            false,
            "api_contract.candidate_version",
        )?;
        if candidate < previous {
            return Err(ProvenanceError::Invariant(format!(
                "API contract `{}` downgraded from `{}` to `{}`",
                contract.contract_id, contract.previous_version, contract.candidate_version
            )));
        }
        if contract.breaking_change_detected && !candidate.allows_breaking_upgrade_from(previous) {
            return Err(ProvenanceError::Invariant(format!(
                "API contract `{}` recorded a breaking change from `{}` to `{}` without the required SemVer bump",
                contract.contract_id, contract.previous_version, contract.candidate_version
            )));
        }
    }

    let mut sorted_crates = input.crate_entries.clone();
    sorted_crates.sort_by(|left, right| left.crate_name.cmp(&right.crate_name));

    let mut sorted_contracts = input.api_contracts.clone();
    sorted_contracts.sort_by(|left, right| left.contract_id.cmp(&right.contract_id));

    let crate_count = u64::try_from(sorted_crates.len()).map_err(|_| {
        ProvenanceError::Invariant("`crate_entries` length exceeds u64 range".to_owned())
    })?;
    let api_contract_count = u64::try_from(sorted_contracts.len()).map_err(|_| {
        ProvenanceError::Invariant("`api_contracts` length exceeds u64 range".to_owned())
    })?;

    let canonical_value = json!({
        "domain": RELEASE_PACKAGE_DIGEST_DOMAIN,
        "package_id": &input.package_id,
        "git_commit_sha": &input.git_commit_sha,
        "source_manifest_digest": &input.source_manifest_digest,
        "cargo_lock_digest": &input.cargo_lock_digest,
        "sbom_digest": &input.sbom_digest,
        "crate_entries": &sorted_crates,
        "api_contracts": &sorted_contracts,
        "exact_head_gates_passed": input.exact_head_gates_passed,
        "claim_registry_or_publication_accepted": input.claim_registry_or_publication_accepted,
        "publication_blocked": true,
        "claim_boundary": RELEASE_PACKAGE_CLAIM_BOUNDARY,
    });
    let digest_hex = canonical_json_blake3_hex(&canonical_value).map_err(|error| {
        ProvenanceError::Invariant(format!("canonical release package digest failed: {error}"))
    })?;

    Ok(ReproducibleReleasePackageReport {
        package_id: input.package_id.clone(),
        git_commit_sha: input.git_commit_sha.clone(),
        exact_head_gates_passed: true,
        publication_blocked: true,
        crate_count,
        api_contract_count,
        package_digest: format!("blake3:{digest_hex}"),
        claim_boundary: RELEASE_PACKAGE_CLAIM_BOUNDARY.to_owned(),
    })
}

fn require_clean_text(value: &str, field: &'static str) -> Result<(), ProvenanceError> {
    if value.trim().is_empty() {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must not be blank"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must not contain control characters"
        )));
    }
    Ok(())
}

fn is_lowercase_hex_len(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn validate_blake3_digest(digest: &str, field: &'static str) -> Result<(), ProvenanceError> {
    let Some(hex) = digest.strip_prefix("blake3:") else {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must start with `blake3:`"
        )));
    };
    if !is_lowercase_hex_len(hex, 64) {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must be `blake3:` followed by 64 lowercase hexadecimal characters"
        )));
    }
    Ok(())
}

fn parse_semver(
    version: &str,
    allow_prerelease: bool,
    field: &'static str,
) -> Result<StrictSemVer, ProvenanceError> {
    let (core, prerelease) = match version.split_once('-') {
        Some((core_part, pre_part)) => (core_part, Some(pre_part)),
        None => (version, None),
    };

    if let Some(pre) = prerelease {
        if !allow_prerelease {
            return Err(ProvenanceError::Invariant(format!(
                "`{field}` version `{version}` must be strict `MAJOR.MINOR.PATCH` without prerelease"
            )));
        }
        validate_prerelease(pre, version, field)?;
    }

    let mut parts = core.split('.');
    let (Some(major_str), Some(minor_str), Some(patch_str), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` version `{version}` must be strict `MAJOR.MINOR.PATCH`"
        )));
    };

    let major = parse_semver_number(major_str, version, field)?;
    let minor = parse_semver_number(minor_str, version, field)?;
    let patch = parse_semver_number(patch_str, version, field)?;

    Ok(StrictSemVer {
        major,
        minor,
        patch,
    })
}

fn parse_semver_number(
    part: &str,
    version: &str,
    field: &'static str,
) -> Result<u64, ProvenanceError> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` version `{version}` contains invalid numeric component `{part}`"
        )));
    }
    if part.len() > 1 && part.starts_with('0') {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` version `{version}` must not contain leading zeroes in `{part}`"
        )));
    }
    part.parse::<u64>().map_err(|_| {
        ProvenanceError::Invariant(format!(
            "`{field}` version `{version}` numeric component `{part}` exceeds u64 range"
        ))
    })
}

fn validate_prerelease(
    prerelease: &str,
    version: &str,
    field: &'static str,
) -> Result<(), ProvenanceError> {
    if prerelease.is_empty() {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` version `{version}` has an empty prerelease suffix"
        )));
    }
    for ident in prerelease.split('.') {
        if ident.is_empty() {
            return Err(ProvenanceError::Invariant(format!(
                "`{field}` version `{version}` contains an empty prerelease identifier"
            )));
        }
        if !ident
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(ProvenanceError::Invariant(format!(
                "`{field}` version `{version}` contains invalid prerelease identifier `{ident}`"
            )));
        }
        if ident.bytes().all(|byte| byte.is_ascii_digit())
            && ident.len() > 1
            && ident.starts_with('0')
        {
            return Err(ProvenanceError::Invariant(format!(
                "`{field}` version `{version}` must not contain leading zeroes in numeric prerelease `{ident}`"
            )));
        }
    }
    Ok(())
}
