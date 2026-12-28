//! Reference-field provenance, identity reconciliation, and disclosure-policy verification for
//! CSL corpus sidecars.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use searchright_contracts::{
    CslCorpusSidecars, IdentityReconciliationStatus, IdentitySidecarEntry,
    RightsRedistributionStatus, Validate,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ProvenanceError;

/// Disclosure profile governing sidecar rights and access-partition verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DisclosureProfile {
    /// Corpus is prepared for public redistribution.
    PublicRedistributable,
    /// Corpus is shared within approved institutional access partitions.
    InstitutionalRestricted,
    /// Corpus is restricted to local reference use only.
    LocalReferenceOnly,
}

/// Policy controlling fail-closed sidecar verification and disclosure eligibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SidecarDisclosurePolicy {
    /// Target disclosure profile enforced across rights sidecar entries.
    pub profile: DisclosureProfile,
    /// Access partitions permitted under [`DisclosureProfile::InstitutionalRestricted`].
    pub allowed_access_partitions: BTreeSet<String>,
    /// Whether every expected `CSL` record must have verified external identity reconciliation.
    pub require_resolved_identities: bool,
    /// Whether every expected `CSL` record must have at least one field-level lineage entry.
    pub require_field_lineage: bool,
    /// Whether `ReferenceOnly` rights entries are tolerated under public or institutional profiles.
    pub allow_reference_only_assets: bool,
}

/// Verified summary of a `CSL` corpus sidecar bundle and its canonical digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifiedSidecarSummary {
    /// Stable identifier of the `CSL` corpus.
    pub corpus_id: String,
    /// `BLAKE3` revision digest of the companion bibliography.
    pub bibliography_revision: String,
    /// Number of verified expected `CSL` items.
    pub csl_item_count: usize,
    /// Total number of rights sidecar entries.
    pub rights_entry_count: usize,
    /// Total number of field-level lineage sidecar entries.
    pub lineage_entry_count: usize,
    /// Total number of source-record sidecar entries.
    pub source_record_count: usize,
    /// Count of identity sidecar entries with `Exact` reconciliation status.
    pub resolved_identity_count: usize,
    /// Sorted, deduplicated `CSL` identifiers with at least one `ReferenceOnly` rights entry.
    pub reference_only_csl_ids: Vec<String>,
    /// Count of source-record sidecar entries marked as live observations.
    pub live_observation_count: usize,
    /// Deterministic `blake3:<hex64>` digest over canonically sorted sidecars and verification context.
    pub summary_digest: String,
}

/// Verify `CSL` corpus sidecars for provenance integrity, identity resolution, and disclosure rules.
pub fn verify_sidecars_for_provenance(
    sidecars: &CslCorpusSidecars,
    expected_csl_ids: &BTreeSet<String>,
    known_receipt_ids: &BTreeSet<String>,
    policy: &SidecarDisclosurePolicy,
) -> Result<VerifiedSidecarSummary, ProvenanceError> {
    if sidecars.canonical_write_permitted {
        return Err(ProvenanceError::Invariant(
            "CSL corpus sidecars cannot permit canonical writes".to_owned(),
        ));
    }
    sidecars.validate()?;

    if expected_csl_ids.is_empty() {
        return Err(ProvenanceError::Invariant(
            "expected_csl_ids must not be empty".to_owned(),
        ));
    }
    validate_identifier_set(expected_csl_ids, "expected_csl_ids")?;
    validate_identifier_set(known_receipt_ids, "known_receipt_ids")?;
    validate_identifier_set(
        &policy.allowed_access_partitions,
        "policy.allowed_access_partitions",
    )?;

    verify_expected_csl_membership(sidecars, expected_csl_ids)?;

    let mut known_observations = BTreeSet::new();
    let mut covered_by_sources = BTreeSet::new();
    let mut live_observation_count: usize = 0;

    for entry in &sidecars.source_records {
        if !known_receipt_ids.contains(&entry.source_receipt_id) {
            return Err(ProvenanceError::UnresolvedIdentity {
                csl_id: entry.csl_id.clone(),
                detail: format!(
                    "source record references unknown receipt `{}`",
                    entry.source_receipt_id
                ),
            });
        }
        known_observations.insert(entry.source_observation_id.as_str());
        covered_by_sources.insert(entry.csl_id.as_str());
        if entry.is_live_observation {
            live_observation_count += 1;
        }
    }

    let mut covered_by_rights = BTreeSet::new();
    for entry in &sidecars.rights {
        require_known_observation(
            &known_observations,
            &entry.csl_id,
            &entry.source_observation_id,
            "rights",
        )?;
        covered_by_rights.insert(entry.csl_id.as_str());
    }

    let mut covered_by_lineage = BTreeSet::new();
    for entry in &sidecars.lineage {
        require_known_observation(
            &known_observations,
            &entry.csl_id,
            &entry.source_observation_id,
            "lineage",
        )?;
        covered_by_lineage.insert(entry.csl_id.as_str());
    }

    for entry in &sidecars.citation_edges {
        require_known_observation(
            &known_observations,
            &entry.citing_csl_id,
            &entry.source_observation_id,
            "citation_edges",
        )?;
    }

    for entry in &sidecars.affiliations {
        require_known_observation(
            &known_observations,
            &entry.csl_id,
            &entry.source_observation_id,
            "affiliations",
        )?;
    }

    for csl_id in expected_csl_ids {
        if !covered_by_rights.contains(csl_id.as_str()) {
            return Err(ProvenanceError::UnresolvedIdentity {
                csl_id: csl_id.clone(),
                detail: "missing rights sidecar entry".to_owned(),
            });
        }
        if !covered_by_sources.contains(csl_id.as_str()) {
            return Err(ProvenanceError::UnresolvedIdentity {
                csl_id: csl_id.clone(),
                detail: "missing source_records sidecar entry".to_owned(),
            });
        }
        if policy.require_field_lineage && !covered_by_lineage.contains(csl_id.as_str()) {
            return Err(ProvenanceError::UnresolvedIdentity {
                csl_id: csl_id.clone(),
                detail: "missing lineage sidecar entry".to_owned(),
            });
        }
    }

    let mut identities_by_csl: BTreeMap<&str, Vec<&IdentitySidecarEntry>> = BTreeMap::new();
    let mut resolved_identity_count: usize = 0;
    for entry in &sidecars.identities {
        match entry.status {
            IdentityReconciliationStatus::Exact => {
                resolved_identity_count += 1;
            }
            IdentityReconciliationStatus::Ambiguous
            | IdentityReconciliationStatus::Conflicting
            | IdentityReconciliationStatus::Unverified => {
                if policy.require_resolved_identities {
                    return Err(ProvenanceError::UnresolvedIdentity {
                        csl_id: entry.csl_id.clone(),
                        detail: format!(
                            "identity reconciliation for `{}` is not exact",
                            entry.source_system
                        ),
                    });
                }
            }
        }
        identities_by_csl
            .entry(entry.csl_id.as_str())
            .or_default()
            .push(entry);
    }

    if policy.require_resolved_identities {
        for csl_id in expected_csl_ids {
            if !identities_by_csl.contains_key(csl_id.as_str()) {
                return Err(ProvenanceError::UnresolvedIdentity {
                    csl_id: csl_id.clone(),
                    detail: "missing identity sidecar entry".to_owned(),
                });
            }
        }
    }

    let mut reference_only_set = BTreeSet::new();
    for entry in &sidecars.rights {
        match entry.redistribution_status {
            RightsRedistributionStatus::ReviewRequired | RightsRedistributionStatus::Unknown => {
                return Err(ProvenanceError::RestrictedDisclosure {
                    csl_id: entry.csl_id.clone(),
                    reason: "rights status is unreviewed or unknown".to_owned(),
                });
            }
            RightsRedistributionStatus::ReferenceOnly => {
                reference_only_set.insert(entry.csl_id.clone());
            }
            RightsRedistributionStatus::Permitted | RightsRedistributionStatus::Restricted => {}
        }

        match policy.profile {
            DisclosureProfile::PublicRedistributable => {
                if entry.redistribution_status == RightsRedistributionStatus::Restricted {
                    return Err(ProvenanceError::RestrictedDisclosure {
                        csl_id: entry.csl_id.clone(),
                        reason: "restricted entry cannot be disclosed under public_redistributable"
                            .to_owned(),
                    });
                }
                if entry.redistribution_status == RightsRedistributionStatus::ReferenceOnly
                    && !policy.allow_reference_only_assets
                {
                    return Err(ProvenanceError::RestrictedDisclosure {
                        csl_id: entry.csl_id.clone(),
                        reason:
                            "reference-only asset is disallowed under public_redistributable policy"
                                .to_owned(),
                    });
                }
                if entry.full_text_retained
                    && !(entry.redistribution_status == RightsRedistributionStatus::Permitted
                        && entry.licence_expression.is_some())
                {
                    return Err(ProvenanceError::RestrictedDisclosure {
                        csl_id: entry.csl_id.clone(),
                        reason:
                            "retained full text requires permitted status and licence_expression"
                                .to_owned(),
                    });
                }
            }
            DisclosureProfile::InstitutionalRestricted => {
                if !policy
                    .allowed_access_partitions
                    .contains(&entry.access_partition)
                {
                    return Err(ProvenanceError::RestrictedDisclosure {
                        csl_id: entry.csl_id.clone(),
                        reason: format!(
                            "access partition `{}` is not allowed",
                            entry.access_partition
                        ),
                    });
                }
                if entry.redistribution_status == RightsRedistributionStatus::ReferenceOnly
                    && !policy.allow_reference_only_assets
                {
                    return Err(ProvenanceError::RestrictedDisclosure {
                        csl_id: entry.csl_id.clone(),
                        reason: "reference-only asset is disallowed under institutional_restricted policy"
                            .to_owned(),
                    });
                }
            }
            DisclosureProfile::LocalReferenceOnly => {}
        }
    }

    let reference_only_csl_ids: Vec<String> = reference_only_set.into_iter().collect();
    let canonical_summary_payload = json!({
        "schema_version": &sidecars.schema_version,
        "corpus_id": &sidecars.corpus_id,
        "bibliography_revision": &sidecars.bibliography_revision,
        "canonical_write_permitted": sidecars.canonical_write_permitted,
        "expected_csl_ids": expected_csl_ids,
        "known_receipt_ids": known_receipt_ids,
        "policy": policy,
        "rights": canonical_sorted_entries(&sidecars.rights)?,
        "lineage": canonical_sorted_entries(&sidecars.lineage)?,
        "source_records": canonical_sorted_entries(&sidecars.source_records)?,
        "citation_edges": canonical_sorted_entries(&sidecars.citation_edges)?,
        "affiliations": canonical_sorted_entries(&sidecars.affiliations)?,
        "identities": canonical_sorted_entries(&sidecars.identities)?,
        "reference_only_csl_ids": &reference_only_csl_ids,
        "resolved_identity_count": resolved_identity_count,
        "live_observation_count": live_observation_count,
    });
    let digest_hex = evidence_search_core::canonical_json_blake3_hex(&canonical_summary_payload)
        .map_err(|err| ProvenanceError::Invariant(err.to_string()))?;

    Ok(VerifiedSidecarSummary {
        corpus_id: sidecars.corpus_id.clone(),
        bibliography_revision: sidecars.bibliography_revision.clone(),
        csl_item_count: expected_csl_ids.len(),
        rights_entry_count: sidecars.rights.len(),
        lineage_entry_count: sidecars.lineage.len(),
        source_record_count: sidecars.source_records.len(),
        resolved_identity_count,
        reference_only_csl_ids,
        live_observation_count,
        summary_digest: format!("blake3:{digest_hex}"),
    })
}

fn validate_identifier_set(
    values: &BTreeSet<String>,
    field_name: &'static str,
) -> Result<(), ProvenanceError> {
    for value in values {
        if value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(ProvenanceError::Invariant(format!(
                "{field_name} contains a blank or control-character identifier"
            )));
        }
    }
    Ok(())
}

fn verify_expected_csl_membership(
    sidecars: &CslCorpusSidecars,
    expected_csl_ids: &BTreeSet<String>,
) -> Result<(), ProvenanceError> {
    for entry in &sidecars.rights {
        require_expected_csl_id(expected_csl_ids, &entry.csl_id, "rights")?;
    }
    for entry in &sidecars.lineage {
        require_expected_csl_id(expected_csl_ids, &entry.csl_id, "lineage")?;
    }
    for entry in &sidecars.source_records {
        require_expected_csl_id(expected_csl_ids, &entry.csl_id, "source_records")?;
    }
    for entry in &sidecars.citation_edges {
        require_expected_csl_id(
            expected_csl_ids,
            &entry.citing_csl_id,
            "citation_edges.citing_csl_id",
        )?;
        if let Some(cited_csl_id) = &entry.cited_csl_id {
            require_expected_csl_id(
                expected_csl_ids,
                cited_csl_id,
                "citation_edges.cited_csl_id",
            )?;
        }
    }
    for entry in &sidecars.affiliations {
        require_expected_csl_id(expected_csl_ids, &entry.csl_id, "affiliations")?;
    }
    for entry in &sidecars.identities {
        require_expected_csl_id(expected_csl_ids, &entry.csl_id, "identities")?;
    }
    Ok(())
}

fn require_expected_csl_id(
    expected_csl_ids: &BTreeSet<String>,
    csl_id: &str,
    section: &'static str,
) -> Result<(), ProvenanceError> {
    if expected_csl_ids.contains(csl_id) {
        Ok(())
    } else {
        Err(ProvenanceError::UnresolvedIdentity {
            csl_id: csl_id.to_owned(),
            detail: format!("unexpected csl_id in {section} sidecar"),
        })
    }
}

fn require_known_observation(
    known_observations: &BTreeSet<&str>,
    csl_id: &str,
    observation_id: &str,
    section: &'static str,
) -> Result<(), ProvenanceError> {
    if known_observations.contains(observation_id) {
        Ok(())
    } else {
        Err(ProvenanceError::UnresolvedIdentity {
            csl_id: csl_id.to_owned(),
            detail: format!("unresolved source_observation_id `{observation_id}` in {section}"),
        })
    }
}

fn canonicalize_json(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(canonicalize_json).collect()),
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map
                .into_iter()
                .map(|(key, item)| (key, canonicalize_json(item)))
                .collect();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            let mut sorted = Map::new();
            for (key, item) in entries {
                sorted.insert(key, item);
            }
            Value::Object(sorted)
        }
        other => other,
    }
}

fn canonical_sorted_entries<T: Serialize>(entries: &[T]) -> Result<Vec<Value>, ProvenanceError> {
    let mut keyed = Vec::with_capacity(entries.len());
    for entry in entries {
        let value = canonicalize_json(serde_json::to_value(entry)?);
        let bytes = serde_json::to_vec(&value)?;
        keyed.push((bytes, value));
    }
    keyed.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(keyed.into_iter().map(|(_, value)| value).collect())
}
