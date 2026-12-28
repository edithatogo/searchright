//! Consumer-neutral versioned `CSL-JSON` + sidecars + rights + identity handoff manifest.
//!
//! Exports a verified canonical `CSL-JSON` bibliography and its accompanying
//! [`CslCorpusSidecars`] into a self-contained, digest-bound
//! [`GenericCorpusHandoffBundle`] without permitting canonical writes, and
//! verifies received handoff bundles against a `SemVer` contract expectation.

use std::collections::BTreeSet;

use searchright_contracts::{
    CitationEdgeStatus, ConsumerCrosswalkRow, ConsumerProjectionReport, CslCorpusSidecars,
    DownstreamConsumerKind, IdentityReconciliationStatus, Validate,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::csl_corpus::{
    CslBibliography, CslCorpusBundleRevision, CslSidecarDigests, canonical_csl_bibliography,
    verify_csl_corpus_sidecars,
};

use super::{
    ConsumerExportPolicy, ConsumerInteropError, payload_blake3_digest, preflight_corpus_export,
    u64_len,
};

/// Semantic contract version for the generic CSL corpus handoff manifest.
pub const GENERIC_HANDOFF_CONTRACT_VERSION: &str = "1.0.0";

/// Schema identifier for the generic CSL corpus handoff manifest.
pub const GENERIC_HANDOFF_SCHEMA_ID: &str = "org.searchright.generic-corpus-handoff.v1";

/// Configuration options controlling generic CSL corpus handoff export.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GenericHandoffOptions {
    /// Fail-closed rights and classification policy governing export eligibility.
    pub export_policy: ConsumerExportPolicy,
    /// Optional allowlist of `access_partition` values permitted in the handoff.
    pub required_access_partitions: Vec<String>,
    /// Whether every CSL record must have exact, unambiguous identity reconciliation.
    pub require_exact_identities: bool,
}

/// Versioned, digest-bound manifest for a consumer-neutral CSL corpus handoff bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenericCorpusHandoffManifest {
    /// Schema identifier; must equal [`GENERIC_HANDOFF_SCHEMA_ID`].
    pub schema_id: String,
    /// Semantic contract version (`MAJOR.MINOR.PATCH`) of this handoff manifest.
    pub contract_version: String,
    /// Stable identifier of the exported CSL corpus.
    pub corpus_id: String,
    /// `BLAKE3` revision digest of the canonical bibliography (`blake3:<hex64>`).
    pub bibliography_revision: String,
    /// `BLAKE3` revision digest of the combined corpus bundle (`blake3:<hex64>`).
    pub corpus_revision: String,
    /// Individual `BLAKE3` digests for each verified sidecar section.
    pub sidecar_digests: CslSidecarDigests,
    /// Total number of CSL bibliography records included in the handoff.
    pub record_count: u64,
    /// Sorted unique `access_partition` values observed across rights sidecar entries.
    pub access_partitions: Vec<String>,
    /// Whether every bibliography record has exact-only identity reconciliation.
    pub all_identities_exact: bool,
    /// Must remain `false`; generic consumer handoffs never authorise canonical writes.
    pub canonical_write_permitted: bool,
    /// `BLAKE3` digest of the canonical serialized `csl_bibliography_json` payload.
    pub csl_payload_digest: String,
    /// `BLAKE3` digest of the canonical serialized `sidecars_json` payload.
    pub sidecars_payload_digest: String,
    /// Domain-separated `BLAKE3` digest binding all other manifest fields.
    pub manifest_digest: String,
}

/// Self-contained, non-canonical generic CSL corpus handoff bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenericCorpusHandoffBundle {
    /// Digest-bound manifest describing the corpus revision, rights partitions, and payloads.
    pub manifest: GenericCorpusHandoffManifest,
    /// Canonicalized compact `CSL-JSON` array payload.
    pub csl_bibliography_json: String,
    /// Canonicalized compact [`CslCorpusSidecars`] JSON payload.
    pub sidecars_json: String,
    /// Validated non-canonical [`ConsumerProjectionReport`] for this handoff.
    pub report: ConsumerProjectionReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
}

#[derive(Serialize)]
struct ManifestDigestInput<'a> {
    schema_id: &'a str,
    contract_version: &'a str,
    corpus_id: &'a str,
    bibliography_revision: &'a str,
    corpus_revision: &'a str,
    sidecar_digests: &'a CslSidecarDigests,
    record_count: u64,
    access_partitions: &'a [String],
    all_identities_exact: bool,
    canonical_write_permitted: bool,
    csl_payload_digest: &'a str,
    sidecars_payload_digest: &'a str,
}

fn parse_semver_segment(segment: &str) -> Result<u64, ConsumerInteropError> {
    if segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "contract_version must use numeric MAJOR.MINOR.PATCH segments",
        ));
    }
    if segment.len() > 1 && segment.starts_with('0') {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "contract_version numeric segments cannot have leading zeros",
        ));
    }
    segment.parse::<u64>().map_err(|_| {
        ConsumerInteropError::MalformedConsumerInput(
            "contract_version numeric segment exceeds u64 range",
        )
    })
}

fn parse_strict_semver(version: &str) -> Result<SemVer, ConsumerInteropError> {
    let mut parts = version.split('.');
    let major_str = parts
        .next()
        .ok_or(ConsumerInteropError::MalformedConsumerInput(
            "contract_version must have MAJOR.MINOR.PATCH format",
        ))?;
    let minor_str = parts
        .next()
        .ok_or(ConsumerInteropError::MalformedConsumerInput(
            "contract_version must have MAJOR.MINOR.PATCH format",
        ))?;
    let patch_str = parts
        .next()
        .ok_or(ConsumerInteropError::MalformedConsumerInput(
            "contract_version must have MAJOR.MINOR.PATCH format",
        ))?;
    if parts.next().is_some() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "contract_version must have exactly three dot-separated segments",
        ));
    }

    Ok(SemVer {
        major: parse_semver_segment(major_str)?,
        minor: parse_semver_segment(minor_str)?,
        patch: parse_semver_segment(patch_str)?,
    })
}

/// Verify that an observed `MAJOR.MINOR.PATCH` contract version is compatible with `expected_contract_version`.
///
/// Rejects malformed version strings with [`ConsumerInteropError::MalformedConsumerInput`].
/// Accepts versions with matching major version when `major > 0`, or matching major and minor
/// versions for `0.x` contracts; otherwise returns [`ConsumerInteropError::RevisionMismatch`].
pub fn check_handoff_semver_compatible(
    expected_contract_version: &str,
    observed_contract_version: &str,
) -> Result<(), ConsumerInteropError> {
    let expected = parse_strict_semver(expected_contract_version)?;
    let observed = parse_strict_semver(observed_contract_version)?;

    let compatible = observed.major == expected.major
        && (expected.major > 0 || observed.minor == expected.minor);
    if compatible {
        Ok(())
    } else {
        Err(ConsumerInteropError::RevisionMismatch {
            expected: expected_contract_version.to_owned(),
            actual: observed_contract_version.to_owned(),
        })
    }
}

fn collect_sorted_bib_ids(bib: &CslBibliography) -> Result<Vec<String>, ConsumerInteropError> {
    let mut ids = Vec::with_capacity(bib.references.len());
    for item in &bib.references {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or(ConsumerInteropError::MalformedConsumerInput(
                "CSL reference item must have a nonblank string id",
            ))?;
        ids.push(id.to_owned());
    }
    ids.sort();
    Ok(ids)
}

fn collect_access_partitions(sidecars: &CslCorpusSidecars) -> Vec<String> {
    sidecars
        .rights
        .iter()
        .map(|entry| entry.access_partition.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn compute_all_identities_exact(bib: &CslBibliography, sidecars: &CslCorpusSidecars) -> bool {
    let mut has_exact = BTreeSet::new();
    let mut has_non_exact = BTreeSet::new();
    for entry in &sidecars.identities {
        if entry.status == IdentityReconciliationStatus::Exact {
            has_exact.insert(entry.csl_id.as_str());
        } else {
            has_non_exact.insert(entry.csl_id.as_str());
        }
    }
    bib.references.iter().all(|item| {
        item.get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| has_exact.contains(id) && !has_non_exact.contains(id))
    })
}

fn compute_manifest_digest(
    manifest: &GenericCorpusHandoffManifest,
) -> Result<String, ConsumerInteropError> {
    let input = ManifestDigestInput {
        schema_id: manifest.schema_id.as_str(),
        contract_version: manifest.contract_version.as_str(),
        corpus_id: manifest.corpus_id.as_str(),
        bibliography_revision: manifest.bibliography_revision.as_str(),
        corpus_revision: manifest.corpus_revision.as_str(),
        sidecar_digests: &manifest.sidecar_digests,
        record_count: manifest.record_count,
        access_partitions: &manifest.access_partitions,
        all_identities_exact: manifest.all_identities_exact,
        canonical_write_permitted: manifest.canonical_write_permitted,
        csl_payload_digest: manifest.csl_payload_digest.as_str(),
        sidecars_payload_digest: manifest.sidecars_payload_digest.as_str(),
    };
    let mut value = serde_json::to_value(input)?;
    value.sort_all_objects();
    let payload = serde_json::to_vec(&value)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"searchright/generic-corpus-handoff-manifest/v1\n");
    hasher.update(&payload);
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

/// Export a verified canonical `CSL-JSON` bibliography and sidecars as a versioned generic handoff bundle.
///
/// Enforces [`ConsumerExportPolicy`], optional `access_partition` allowlists, optional
/// exact-identity reconciliation requirements, and non-canonical write prohibition
/// (`canonical_write_permitted == false`), producing a digest-bound
/// [`GenericCorpusHandoffBundle`].
pub fn export_generic_csl_handoff(
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    options: &GenericHandoffOptions,
) -> Result<GenericCorpusHandoffBundle, ConsumerInteropError> {
    let rev = preflight_corpus_export(bib, sidecars, options.export_policy)?;
    if sidecars.canonical_write_permitted {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "canonical_write_permitted must remain false",
        ));
    }

    let bib_ids = collect_sorted_bib_ids(bib)?;
    let access_partitions = collect_access_partitions(sidecars);
    if !options.required_access_partitions.is_empty() {
        let allowed_partitions: BTreeSet<&str> = options
            .required_access_partitions
            .iter()
            .map(String::as_str)
            .collect();
        if sidecars
            .rights
            .iter()
            .any(|entry| !allowed_partitions.contains(entry.access_partition.as_str()))
        {
            return Err(ConsumerInteropError::RestrictedRecord);
        }
        let permitted_csl_ids: BTreeSet<&str> = sidecars
            .rights
            .iter()
            .filter(|entry| allowed_partitions.contains(entry.access_partition.as_str()))
            .map(|entry| entry.csl_id.as_str())
            .collect();
        if bib_ids
            .iter()
            .any(|id| !permitted_csl_ids.contains(id.as_str()))
        {
            return Err(ConsumerInteropError::RestrictedRecord);
        }
    }

    let all_identities_exact = compute_all_identities_exact(bib, sidecars);
    if options.require_exact_identities && !all_identities_exact {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }

    let mut bib_value = serde_json::to_value(&bib.references)?;
    bib_value.sort_all_objects();
    let csl_bibliography_json = serde_json::to_string(&bib_value)?;
    let csl_payload_digest = payload_blake3_digest(&csl_bibliography_json);

    let mut sidecars_value = serde_json::to_value(sidecars)?;
    sidecars_value.sort_all_objects();
    let sidecars_json = serde_json::to_string(&sidecars_value)?;
    let sidecars_payload_digest = payload_blake3_digest(&sidecars_json);

    let mut manifest = GenericCorpusHandoffManifest {
        schema_id: GENERIC_HANDOFF_SCHEMA_ID.to_owned(),
        contract_version: GENERIC_HANDOFF_CONTRACT_VERSION.to_owned(),
        corpus_id: rev.corpus_id.clone(),
        bibliography_revision: rev.bibliography_revision.clone(),
        corpus_revision: rev.corpus_revision.clone(),
        sidecar_digests: rev.sidecar_digests,
        record_count: u64_len(bib.references.len()),
        access_partitions,
        all_identities_exact,
        canonical_write_permitted: false,
        csl_payload_digest,
        sidecars_payload_digest,
        manifest_digest: String::new(),
    };
    manifest.manifest_digest = compute_manifest_digest(&manifest)?;

    let crosswalk: Vec<ConsumerCrosswalkRow> = bib_ids
        .iter()
        .map(|csl_id| ConsumerCrosswalkRow {
            csl_id: csl_id.clone(),
            consumer_record_id: csl_id.clone(),
            bibliography_revision: rev.bibliography_revision.clone(),
        })
        .collect();

    let mut preserved_citation_edges = 0_u64;
    let mut unresolved_citation_edges = 0_u64;
    for edge in &sidecars.citation_edges {
        match edge.status {
            CitationEdgeStatus::Observed => {
                preserved_citation_edges = preserved_citation_edges.saturating_add(1);
            }
            CitationEdgeStatus::Unresolved => {
                unresolved_citation_edges = unresolved_citation_edges.saturating_add(1);
            }
            CitationEdgeStatus::Withdrawn => {}
        }
    }

    let affiliated_ids: BTreeSet<&str> = sidecars
        .affiliations
        .iter()
        .map(|entry| entry.csl_id.as_str())
        .collect();
    let missing_affiliations_records = u64_len(
        bib_ids
            .iter()
            .filter(|id| !affiliated_ids.contains(id.as_str()))
            .count(),
    );

    let report = ConsumerProjectionReport {
        consumer: DownstreamConsumerKind::GenericCsl,
        profile_version: format!("generic-csl-handoff-{GENERIC_HANDOFF_CONTRACT_VERSION}"),
        corpus_id: rev.corpus_id,
        bibliography_revision: rev.bibliography_revision,
        corpus_revision: rev.corpus_revision,
        canonical_write_permitted: false,
        exported_records: u64_len(crosswalk.len()),
        preserved_citation_edges,
        unresolved_citation_edges,
        preserved_affiliations: u64_len(sidecars.affiliations.len()),
        missing_affiliations_records,
        crosswalk,
        losses: Vec::new(),
        limitations: vec![
            "Generic CSL handoff is a non-canonical consumer projection; canonical_write_permitted remains false."
                .to_owned(),
            "Downstream consumer qualification remains open outside this generic handoff contract."
                .to_owned(),
        ],
    };
    report.validate()?;

    Ok(GenericCorpusHandoffBundle {
        manifest,
        csl_bibliography_json,
        sidecars_json,
        report,
    })
}

/// Verify the schema, `SemVer` compatibility, digests, sidecars, and report parity of a handoff bundle.
///
/// Recomputes all payload and manifest `BLAKE3` digests, re-canonicalizes the embedded
/// `CSL-JSON` bibliography, verifies all sidecars via [`verify_csl_corpus_sidecars`],
/// and validates non-canonical write prohibition and crosswalk parity.
pub fn verify_generic_csl_handoff(
    bundle: &GenericCorpusHandoffBundle,
    expected_contract_version: &str,
) -> Result<CslCorpusBundleRevision, ConsumerInteropError> {
    if bundle.manifest.schema_id != GENERIC_HANDOFF_SCHEMA_ID {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "unexpected generic handoff schema_id",
        ));
    }

    check_handoff_semver_compatible(expected_contract_version, &bundle.manifest.contract_version)?;

    if bundle.manifest.canonical_write_permitted || bundle.report.canonical_write_permitted {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "canonical_write_permitted must remain false",
        ));
    }

    let computed_csl_digest = payload_blake3_digest(&bundle.csl_bibliography_json);
    if computed_csl_digest != bundle.manifest.csl_payload_digest {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: computed_csl_digest,
            actual: bundle.manifest.csl_payload_digest.clone(),
        });
    }

    let computed_sidecars_digest = payload_blake3_digest(&bundle.sidecars_json);
    if computed_sidecars_digest != bundle.manifest.sidecars_payload_digest {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: computed_sidecars_digest,
            actual: bundle.manifest.sidecars_payload_digest.clone(),
        });
    }

    let computed_manifest_digest = compute_manifest_digest(&bundle.manifest)?;
    if computed_manifest_digest != bundle.manifest.manifest_digest {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: computed_manifest_digest,
            actual: bundle.manifest.manifest_digest.clone(),
        });
    }

    let bib = canonical_csl_bibliography(&bundle.csl_bibliography_json)?;
    let sidecars: CslCorpusSidecars = serde_json::from_str(&bundle.sidecars_json)?;
    let rev = verify_csl_corpus_sidecars(&bib, &sidecars)?;

    if bundle.manifest.corpus_id != rev.corpus_id {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.corpus_id,
            actual: bundle.manifest.corpus_id.clone(),
        });
    }
    if bundle.manifest.bibliography_revision != rev.bibliography_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.bibliography_revision,
            actual: bundle.manifest.bibliography_revision.clone(),
        });
    }
    if bundle.manifest.corpus_revision != rev.corpus_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.corpus_revision,
            actual: bundle.manifest.corpus_revision.clone(),
        });
    }
    if bundle.manifest.sidecar_digests != rev.sidecar_digests {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: format!("{:?}", rev.sidecar_digests),
            actual: format!("{:?}", bundle.manifest.sidecar_digests),
        });
    }
    let expected_record_count = u64_len(bib.references.len());
    if bundle.manifest.record_count != expected_record_count {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: expected_record_count.to_string(),
            actual: bundle.manifest.record_count.to_string(),
        });
    }
    if bundle.manifest.access_partitions != collect_access_partitions(&sidecars) {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }
    if bundle.manifest.all_identities_exact != compute_all_identities_exact(&bib, &sidecars) {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }

    bundle.report.validate()?;

    if bundle.report.consumer != DownstreamConsumerKind::GenericCsl {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }
    if bundle.report.corpus_id != rev.corpus_id {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.corpus_id,
            actual: bundle.report.corpus_id.clone(),
        });
    }
    if bundle.report.bibliography_revision != rev.bibliography_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.bibliography_revision,
            actual: bundle.report.bibliography_revision.clone(),
        });
    }
    if bundle.report.corpus_revision != rev.corpus_revision {
        return Err(ConsumerInteropError::RevisionMismatch {
            expected: rev.corpus_revision,
            actual: bundle.report.corpus_revision.clone(),
        });
    }
    if bundle.report.exported_records != expected_record_count {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }

    let bib_ids: BTreeSet<&str> = bib
        .references
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect();
    if bundle.report.crosswalk.len() != bib_ids.len()
        || bundle.report.crosswalk.iter().any(|row| {
            row.consumer_record_id != row.csl_id || !bib_ids.contains(row.csl_id.as_str())
        })
    {
        return Err(ConsumerInteropError::CrosswalkMismatch);
    }

    Ok(rev)
}
