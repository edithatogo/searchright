//! Independent preserved-input replay verification for evidence packages.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_core::canonical_json_blake3_hex;
use schemars::JsonSchema;
use searchright_contracts::{AuditEvent, CslCorpusSidecars, ReviewPlan, SourceReceipt};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    EvidencePackageManifest, ProvenanceError, SidecarDisclosurePolicy, build_compliant_prov_o,
    build_compliant_ro_crate_1_3, verify_evidence_manifest, verify_sidecars_for_provenance,
};

const RO_CRATE_1_3_SPEC_URI: &str = "https://w3id.org/ro/crate/1.3";
const RECEIPT_URN_PREFIX: &str = "urn:searchright:receipt:";

/// Preserved input artefacts required to independently replay and verify an evidence package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreservedPackageReplayInput {
    /// Systematic review plan bound to the package.
    pub plan: ReviewPlan,
    /// Preserved source execution receipts.
    pub receipts: Vec<SourceReceipt>,
    /// Preserved audit event chain.
    pub events: Vec<AuditEvent>,
    /// Reference-field provenance, identity reconciliation, and rights sidecar bundle.
    pub sidecars: CslCorpusSidecars,
    /// Expected `CSL` record identifiers covered by the corpus sidecars.
    pub expected_csl_ids: BTreeSet<String>,
    /// Disclosure policy governing sidecar rights verification.
    pub disclosure_policy: SidecarDisclosurePolicy,
    /// Sealed evidence package manifest.
    pub manifest: EvidencePackageManifest,
    /// Preserved `RO-Crate 1.3` `JSON-LD` document.
    pub ro_crate: Value,
    /// Preserved `W3C PROV-O` (`PROV-JSON`) document.
    pub prov_o: Value,
    /// Preserved asset byte payloads keyed by `POSIX`-normalized relative path.
    pub asset_bytes: BTreeMap<String, Vec<u8>>,
}

/// Deterministic report produced by [`verify_preserved_evidence_package`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreservedReplayReport {
    /// Stable package identifier from the verified manifest.
    pub package_id: String,
    /// Count of local (non-reference-only) package assets verified against supplied bytes.
    pub verified_asset_count: usize,
    /// Count of `reference_only` assets declared in the verified manifest.
    pub reference_only_asset_count: usize,
    /// Count of verified source receipts replayed.
    pub verified_receipt_count: usize,
    /// Whether the preserved `RO-Crate 1.3` document matches the recomputed canonical digest.
    pub ro_crate_matches: bool,
    /// Whether the preserved `W3C PROV-O` document matches the recomputed canonical digest.
    pub prov_o_matches: bool,
    /// Verified canonical `blake3:<hex64>` sidecar summary digest.
    pub sidecar_summary_digest: String,
    /// Verified canonical `blake3:<hex64>` manifest digest.
    pub manifest_digest: String,
    /// Deterministic `blake3:<hex64>` digest over the canonical replay report summary payload.
    pub replay_digest: String,
    /// Whether the manifest declares notary or transcript-commitment proof material.
    pub has_notary_proof: bool,
    /// Always `false`: local preserved-input replay does not establish independent external conformance.
    pub is_independent_external_conformance: bool,
}

/// Replay and verify all preserved inputs, sidecars, manifest bindings, and standards exports fail-closed.
pub fn verify_preserved_evidence_package(
    input: &PreservedPackageReplayInput,
) -> Result<PreservedReplayReport, ProvenanceError> {
    let known_receipt_ids: BTreeSet<String> = input
        .receipts
        .iter()
        .map(|receipt| receipt.receipt_id.clone())
        .collect();
    let sidecar_summary = verify_sidecars_for_provenance(
        &input.sidecars,
        &input.expected_csl_ids,
        &known_receipt_ids,
        &input.disclosure_policy,
    )?;

    if sidecar_summary.summary_digest != input.manifest.sidecar_summary_digest {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: format!("sidecar-summary:{}", input.manifest.metadata.package_id),
            expected: sidecar_summary.summary_digest,
            actual: input.manifest.sidecar_summary_digest.clone(),
        });
    }
    if input.sidecars.bibliography_revision != input.manifest.csl_revision {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: format!("csl-revision:{}", input.manifest.metadata.package_id),
            expected: input.sidecars.bibliography_revision.clone(),
            actual: input.manifest.csl_revision.clone(),
        });
    }

    verify_evidence_manifest(&input.manifest, &input.asset_bytes)?;

    verify_ro_crate_structural_invariants(&input.ro_crate)?;
    verify_prov_o_structural_invariants(&input.prov_o)?;

    let expected_ro_crate =
        build_compliant_ro_crate_1_3(&input.plan, &input.receipts, &input.events, &input.manifest)?;
    let expected_ro_crate_hex = canonical_json_blake3_hex(&expected_ro_crate).map_err(|err| {
        ProvenanceError::Invariant(format!("canonical RO-Crate digest failed: {err}"))
    })?;
    let actual_ro_crate_hex = canonical_json_blake3_hex(&input.ro_crate).map_err(|err| {
        ProvenanceError::Invariant(format!("canonical RO-Crate digest failed: {err}"))
    })?;
    if actual_ro_crate_hex != expected_ro_crate_hex {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: format!("ro-crate:{}", input.manifest.metadata.package_id),
            expected: format!("blake3:{expected_ro_crate_hex}"),
            actual: format!("blake3:{actual_ro_crate_hex}"),
        });
    }

    let expected_prov_o =
        build_compliant_prov_o(&input.plan, &input.receipts, &input.events, &input.manifest)?;
    let expected_prov_o_hex = canonical_json_blake3_hex(&expected_prov_o).map_err(|err| {
        ProvenanceError::Invariant(format!("canonical PROV-O digest failed: {err}"))
    })?;
    let actual_prov_o_hex = canonical_json_blake3_hex(&input.prov_o).map_err(|err| {
        ProvenanceError::Invariant(format!("canonical PROV-O digest failed: {err}"))
    })?;
    if actual_prov_o_hex != expected_prov_o_hex {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: format!("prov-o:{}", input.manifest.metadata.package_id),
            expected: format!("blake3:{expected_prov_o_hex}"),
            actual: format!("blake3:{actual_prov_o_hex}"),
        });
    }

    let reference_only_asset_count = input
        .manifest
        .assets
        .iter()
        .filter(|asset| asset.reference_only)
        .count();
    let verified_asset_count = input.manifest.assets.len() - reference_only_asset_count;
    let verified_receipt_count = input.receipts.len();
    let has_notary_proof = input.manifest.metadata.has_notary_proof;
    let is_independent_external_conformance = false;

    let replay_summary_payload = json!({
        "package_id": &input.manifest.metadata.package_id,
        "review_id": &input.manifest.metadata.review_id,
        "verified_asset_count": verified_asset_count,
        "reference_only_asset_count": reference_only_asset_count,
        "verified_receipt_count": verified_receipt_count,
        "ro_crate_matches": true,
        "prov_o_matches": true,
        "ro_crate_digest": format!("blake3:{expected_ro_crate_hex}"),
        "prov_o_digest": format!("blake3:{expected_prov_o_hex}"),
        "sidecar_summary_digest": &sidecar_summary.summary_digest,
        "manifest_digest": &input.manifest.manifest_digest,
        "csl_revision": &input.manifest.csl_revision,
        "has_notary_proof": has_notary_proof,
        "is_independent_external_conformance": is_independent_external_conformance,
    });
    let replay_hex = canonical_json_blake3_hex(&replay_summary_payload).map_err(|err| {
        ProvenanceError::Invariant(format!("canonical replay digest failed: {err}"))
    })?;

    Ok(PreservedReplayReport {
        package_id: input.manifest.metadata.package_id.clone(),
        verified_asset_count,
        reference_only_asset_count,
        verified_receipt_count,
        ro_crate_matches: true,
        prov_o_matches: true,
        sidecar_summary_digest: sidecar_summary.summary_digest,
        manifest_digest: input.manifest.manifest_digest.clone(),
        replay_digest: format!("blake3:{replay_hex}"),
        has_notary_proof,
        is_independent_external_conformance,
    })
}

fn verify_ro_crate_structural_invariants(ro_crate: &Value) -> Result<(), ProvenanceError> {
    let Some(graph) = ro_crate.get("@graph").and_then(Value::as_array) else {
        return Err(ProvenanceError::Invariant(
            "RO-Crate document must contain an `@graph` array".to_owned(),
        ));
    };

    let mut defined_ids = BTreeSet::new();
    let mut root_entity: Option<&Map<String, Value>> = None;

    for node in graph {
        let Some(object) = node.as_object() else {
            return Err(ProvenanceError::Invariant(
                "RO-Crate `@graph` entries must be JSON objects".to_owned(),
            ));
        };
        let Some(node_id) = object.get("@id").and_then(Value::as_str) else {
            return Err(ProvenanceError::Invariant(
                "every RO-Crate `@graph` node must declare a string `@id`".to_owned(),
            ));
        };
        if node_id.trim().is_empty() {
            return Err(ProvenanceError::Invariant(
                "RO-Crate `@graph` node `@id` must not be blank".to_owned(),
            ));
        }
        defined_ids.insert(node_id);

        if node_id == "./" {
            root_entity = Some(object);
        }

        if node_id.starts_with(RECEIPT_URN_PREFIX) {
            if object.contains_key("contentSize") {
                return Err(ProvenanceError::Invariant(format!(
                    "RO-Crate receipt entity `{node_id}` must not contain `contentSize`; use `numberOfItems`"
                )));
            }
            if object
                .get("numberOfItems")
                .and_then(Value::as_u64)
                .is_none()
            {
                return Err(ProvenanceError::Invariant(format!(
                    "RO-Crate receipt entity `{node_id}` must declare integer `numberOfItems`"
                )));
            }
        }
    }

    let Some(root) = root_entity else {
        return Err(ProvenanceError::Invariant(
            "RO-Crate `@graph` must contain root `./` entity".to_owned(),
        ));
    };

    let date_published_valid = root
        .get("datePublished")
        .and_then(Value::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    if !date_published_valid {
        return Err(ProvenanceError::Invariant(
            "RO-Crate root `./` entity must declare a non-blank `datePublished`".to_owned(),
        ));
    }

    let license_valid = root
        .get("license")
        .and_then(Value::as_object)
        .and_then(|license_obj| license_obj.get("@id"))
        .and_then(Value::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    if !license_valid {
        return Err(ProvenanceError::Invariant(
            "RO-Crate root `./` entity must declare `license` with a non-blank `@id`".to_owned(),
        ));
    }

    for node in graph {
        let Some(object) = node.as_object() else {
            continue;
        };
        for (key, value) in object {
            if key == "@id" || key == "additionalProperty" {
                continue;
            }
            verify_ro_crate_value_references(value, &defined_ids)?;
        }
    }

    Ok(())
}

fn verify_ro_crate_value_references(
    value: &Value,
    defined_ids: &BTreeSet<&str>,
) -> Result<(), ProvenanceError> {
    match value {
        Value::Array(items) => {
            for item in items {
                verify_ro_crate_value_references(item, defined_ids)?;
            }
        }
        Value::Object(object) => {
            if let Some(target) = object.get("@id").and_then(Value::as_str)
                && target != RO_CRATE_1_3_SPEC_URI
                && !defined_ids.contains(target)
            {
                return Err(ProvenanceError::Invariant(format!(
                    "unresolved internal RO-Crate @id reference `{target}`"
                )));
            }
            for (key, child) in object {
                if key == "@id" {
                    continue;
                }
                verify_ro_crate_value_references(child, defined_ids)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

fn verify_prov_o_structural_invariants(prov_o: &Value) -> Result<(), ProvenanceError> {
    let Some(entities) = prov_o.get("entity").and_then(Value::as_object) else {
        return Err(ProvenanceError::Invariant(
            "PROV-O document must contain an `entity` object".to_owned(),
        ));
    };
    let Some(activities) = prov_o.get("activity").and_then(Value::as_object) else {
        return Err(ProvenanceError::Invariant(
            "PROV-O document must contain an `activity` object".to_owned(),
        ));
    };

    if let Some(derived_value) = prov_o.get("wasDerivedFrom") {
        let Some(derived_map) = derived_value.as_object() else {
            return Err(ProvenanceError::Invariant(
                "PROV-O `wasDerivedFrom` must be an object".to_owned(),
            ));
        };
        for (edge_id, relation) in derived_map {
            let Some(relation_obj) = relation.as_object() else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasDerivedFrom` entry `{edge_id}` must be an object"
                )));
            };
            let Some(generated_entity) = relation_obj
                .get("prov:generatedEntity")
                .and_then(Value::as_str)
            else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasDerivedFrom` entry `{edge_id}` must declare string `prov:generatedEntity`"
                )));
            };
            let Some(source_entity) = relation_obj.get("prov:usedEntity").and_then(Value::as_str)
            else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasDerivedFrom` entry `{edge_id}` must declare string `prov:usedEntity`"
                )));
            };
            if activities.contains_key(generated_entity) || !entities.contains_key(generated_entity)
            {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasDerivedFrom` entry `{edge_id}` must reference an entity in `prov:generatedEntity`, not `{generated_entity}`"
                )));
            }
            if activities.contains_key(source_entity) || !entities.contains_key(source_entity) {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasDerivedFrom` entry `{edge_id}` must reference an entity in `prov:usedEntity`, not `{source_entity}`"
                )));
            }
        }
    }

    if let Some(informed_value) = prov_o.get("wasInformedBy") {
        let Some(informed_map) = informed_value.as_object() else {
            return Err(ProvenanceError::Invariant(
                "PROV-O `wasInformedBy` must be an object".to_owned(),
            ));
        };
        for (edge_id, relation) in informed_map {
            let Some(relation_obj) = relation.as_object() else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasInformedBy` entry `{edge_id}` must be an object"
                )));
            };
            let Some(target_activity) = relation_obj.get("prov:informed").and_then(Value::as_str)
            else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasInformedBy` entry `{edge_id}` must declare string `prov:informed`"
                )));
            };
            let Some(source_activity) = relation_obj.get("prov:informant").and_then(Value::as_str)
            else {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasInformedBy` entry `{edge_id}` must declare string `prov:informant`"
                )));
            };
            if entities.contains_key(target_activity) || !activities.contains_key(target_activity) {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasInformedBy` entry `{edge_id}` must reference an activity in `prov:informed`, not `{target_activity}`"
                )));
            }
            if entities.contains_key(source_activity) || !activities.contains_key(source_activity) {
                return Err(ProvenanceError::Invariant(format!(
                    "PROV-O `wasInformedBy` entry `{edge_id}` must reference an activity in `prov:informant`, not `{source_activity}`"
                )));
            }
        }
    }

    Ok(())
}
