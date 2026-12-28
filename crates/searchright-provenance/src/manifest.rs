//! Deterministic evidence package manifest and standards-compliant RO-Crate 1.3 and W3C PROV-O builders.

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_core::{canonical_blake3_hex, canonical_json_blake3_hex};
use schemars::JsonSchema;
use searchright_contracts::{AuditEvent, ReviewPlan, SourceReceipt, Validate};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ProvenanceError;

const RO_CRATE_1_3_CONTEXT: &str = "https://w3id.org/ro/crate/1.3/context";
const RO_CRATE_1_3_SPEC_URI: &str = "https://w3id.org/ro/crate/1.3";
const PROV_NAMESPACE: &str = "http://www.w3.org/ns/prov#";
const SR_PROV_NAMESPACE: &str = "https://schemas.searchright.dev/prov/";
const PROV_SERIALIZATION_PROFILE: &str = "W3C PROV-JSON Member Submission (2013)";
const PACKAGE_LICENCE_DESCRIPTION: &str = "Covers package metadata and original orchestration scripts only; never broadens rights to underlying abstracts, full text or restricted datasets.";

/// Classification of an asset included in or referenced by an evidence package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidencePackageAssetKind {
    /// Native provider query payload.
    NativeQuery,
    /// Execution source receipt document.
    SourceReceipt,
    /// Canonical `CSL-JSON` bibliography file.
    CslBibliography,
    /// Canonical `CSL` corpus sidecars bundle.
    SidecarBundle,
    /// Metadata-only descriptor for a restricted or non-redistributable source.
    ReferenceOnlySource,
    /// Software and repository revision descriptor.
    CodeRevision,
    /// Dependency lockfile or reproducible environment snapshot.
    EnvironmentLock,
    /// Recorded `TLS` transcript commitment artefact.
    TranscriptCommitment,
}

/// One packaged or reference-only asset recorded in an evidence package manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidencePackageAsset {
    /// Stable asset identifier unique within the package.
    pub asset_id: String,
    /// Semantic asset kind.
    pub kind: EvidencePackageAssetKind,
    /// `POSIX`-normalized path relative to the package root.
    pub relative_path: String,
    /// IANA media type of the asset payload.
    pub media_type: String,
    /// `BLAKE3` digest formatted as `blake3:<64 lowercase hex>`.
    pub digest_blake3: String,
    /// Exact byte length of the asset payload when packaged locally.
    pub byte_size: Option<u64>,
    /// Whether the asset is a metadata-only reference whose bytes are not redistributed.
    pub reference_only: bool,
    /// Optional `SPDX` licence expression governing this asset.
    pub licence_expression: Option<String>,
    /// Access partition label (for example `public` or `restricted`).
    pub access_partition: String,
    /// Acquisition or provenance note (required for `reference_only` assets).
    pub acquisition_note: Option<String>,
}

/// Reproducible software, toolchain and environment revision bound to the package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CodeEnvironmentRevision {
    /// Name of the software producing the evidence package.
    pub software_name: String,
    /// Version of the software producing the evidence package.
    pub software_version: String,
    /// Source repository Git commit SHA.
    pub git_commit_sha: String,
    /// Rust toolchain identifier used for the build or execution.
    pub rust_toolchain: String,
    /// `BLAKE3` digest of the dependency lockfile (`blake3:<64 lowercase hex>`).
    pub lockfile_digest_blake3: String,
    /// Target operating system and architecture triple or label.
    pub os_arch: String,
    /// Execution or build profile identifier.
    pub profile_id: String,
}

/// Top-level descriptive and governance metadata for an evidence package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidencePackageMetadata {
    /// Stable package identifier.
    pub package_id: String,
    /// Identifier of the associated systematic review.
    pub review_id: String,
    /// Version identifier of the evidence-package manifest schema.
    pub package_schema_version: String,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
    /// Publication date or timestamp string for the package metadata.
    pub date_published: String,
    /// `SPDX` identifier or URI for the package metadata licence.
    pub package_licence: String,
    /// Non-empty list of package authors.
    pub authors: Vec<String>,
    /// Whether the package includes live provider execution evidence.
    pub is_live_evidence: bool,
    /// Whether the package includes notary or transcript-commitment proof material.
    pub has_notary_proof: bool,
    /// Explicit scope and claim-boundary statement for the evidence package.
    pub claim_boundary: String,
}

/// Deterministic manifest binding package metadata, environment, assets and corpus digests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidencePackageManifest {
    /// Descriptive and governance metadata.
    pub metadata: EvidencePackageMetadata,
    /// Reproducible code and environment revision.
    pub code_environment: CodeEnvironmentRevision,
    /// Canonically sorted package asset entries.
    pub assets: Vec<EvidencePackageAsset>,
    /// Map from query identifier to `blake3:<64 lowercase hex>` digest.
    pub native_query_digests: BTreeMap<String, String>,
    /// Map from receipt identifier to `blake3:<64 lowercase hex>` digest.
    pub receipt_digests: BTreeMap<String, String>,
    /// Canonical `CSL` bibliography revision (`blake3:<64 lowercase hex>`).
    pub csl_revision: String,
    /// Combined canonical sidecar digest (`blake3:<64 lowercase hex>`).
    pub sidecar_summary_digest: String,
    /// Deterministic `BLAKE3` digest over the canonical manifest payload (`blake3:<64 lowercase hex>`).
    pub manifest_digest: String,
}

#[derive(Serialize)]
struct ManifestDigestPayload<'a> {
    metadata: &'a EvidencePackageMetadata,
    code_environment: &'a CodeEnvironmentRevision,
    assets: &'a [EvidencePackageAsset],
    native_query_digests: &'a BTreeMap<String, String>,
    receipt_digests: &'a BTreeMap<String, String>,
    csl_revision: &'a str,
    sidecar_summary_digest: &'a str,
}

/// Build and seal a deterministic [`EvidencePackageManifest`] from validated inputs.
#[allow(
    clippy::too_many_arguments,
    reason = "Public builder accepts all manifest components as explicit parameters"
)]
pub fn build_evidence_manifest(
    metadata: EvidencePackageMetadata,
    code_environment: CodeEnvironmentRevision,
    mut assets: Vec<EvidencePackageAsset>,
    native_query_digests: BTreeMap<String, String>,
    receipt_digests: BTreeMap<String, String>,
    csl_revision: String,
    sidecar_summary_digest: String,
) -> Result<EvidencePackageManifest, ProvenanceError> {
    validate_manifest_components(
        &metadata,
        &code_environment,
        &assets,
        &native_query_digests,
        &receipt_digests,
        &csl_revision,
        &sidecar_summary_digest,
    )?;

    assets.sort_by(|left, right| {
        left.relative_path
            .cmp(&right.relative_path)
            .then_with(|| left.asset_id.cmp(&right.asset_id))
    });

    let manifest_digest = compute_manifest_digest(
        &metadata,
        &code_environment,
        &assets,
        &native_query_digests,
        &receipt_digests,
        &csl_revision,
        &sidecar_summary_digest,
    )?;

    Ok(EvidencePackageManifest {
        metadata,
        code_environment,
        assets,
        native_query_digests,
        receipt_digests,
        csl_revision,
        sidecar_summary_digest,
        manifest_digest,
    })
}

/// Verify all invariants, canonical manifest digest, and packaged asset bytes for an [`EvidencePackageManifest`].
pub fn verify_evidence_manifest(
    manifest: &EvidencePackageManifest,
    actual_asset_bytes: &BTreeMap<String, Vec<u8>>,
) -> Result<(), ProvenanceError> {
    validate_manifest_invariants(manifest)?;

    let expected_manifest_digest = compute_manifest_digest(
        &manifest.metadata,
        &manifest.code_environment,
        &manifest.assets,
        &manifest.native_query_digests,
        &manifest.receipt_digests,
        &manifest.csl_revision,
        &manifest.sidecar_summary_digest,
    )?;
    if manifest.manifest_digest != expected_manifest_digest {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: manifest.metadata.package_id.clone(),
            expected: expected_manifest_digest,
            actual: manifest.manifest_digest.clone(),
        });
    }

    for asset in &manifest.assets {
        if asset.reference_only {
            if let Some(bytes) = actual_asset_bytes.get(&asset.relative_path) {
                verify_supplied_bytes(asset, bytes)?;
            }
        } else {
            let Some(bytes) = actual_asset_bytes.get(&asset.relative_path) else {
                return Err(ProvenanceError::MissingAsset {
                    asset_id: asset.asset_id.clone(),
                    relative_path: asset.relative_path.clone(),
                });
            };
            verify_supplied_bytes(asset, bytes)?;
        }
    }

    Ok(())
}

/// Build a standards-compliant `RO-Crate 1.3` `JSON-LD` metadata document bound to `manifest`.
pub fn build_compliant_ro_crate_1_3(
    plan: &ReviewPlan,
    receipts: &[SourceReceipt],
    events: &[AuditEvent],
    manifest: &EvidencePackageManifest,
) -> Result<Value, ProvenanceError> {
    validate_provenance_inputs(plan, receipts, events, manifest)?;

    let mut sorted_receipts: Vec<&SourceReceipt> = receipts.iter().collect();
    sorted_receipts.sort_by(|left, right| left.receipt_id.cmp(&right.receipt_id));

    let mut sorted_events: Vec<&AuditEvent> = events.iter().collect();
    sorted_events.sort_by(|left, right| left.event_id.cmp(&right.event_id));

    let plan_json = serde_json::to_value(plan)?;
    let review_urn = format!("urn:searchright:review:{}", plan.review_id);

    let mut has_part: Vec<Value> = sorted_receipts
        .iter()
        .map(|receipt| json!({ "@id": format!("urn:searchright:receipt:{}", receipt.receipt_id) }))
        .collect();
    has_part.extend(
        manifest
            .assets
            .iter()
            .map(|asset| json!({ "@id": asset.relative_path })),
    );

    let mut graph = vec![
        json!({
            "@id": "ro-crate-metadata.json",
            "@type": "CreativeWork",
            "about": { "@id": "./" },
            "conformsTo": { "@id": RO_CRATE_1_3_SPEC_URI }
        }),
        json!({
            "@id": "./",
            "@type": "Dataset",
            "name": plan.title,
            "identifier": plan.review_id,
            "datePublished": manifest.metadata.date_published,
            "license": { "@id": manifest.metadata.package_licence },
            "author": manifest.metadata.authors,
            "description": manifest.metadata.claim_boundary,
            "hasPart": has_part,
            "mainEntity": { "@id": review_urn }
        }),
        json!({
            "@id": manifest.metadata.package_licence,
            "@type": "CreativeWork",
            "name": "Package metadata licence",
            "description": PACKAGE_LICENCE_DESCRIPTION
        }),
        json!({
            "@id": review_urn,
            "@type": "ScholarlyArticle",
            "name": plan.title,
            "additionalProperty": plan_json
        }),
    ];

    for receipt in &sorted_receipts {
        graph.push(json!({
            "@id": format!("urn:searchright:receipt:{}", receipt.receipt_id),
            "@type": "Dataset",
            "name": format!("Search receipt for {}", receipt.source_label),
            "identifier": receipt.receipt_id,
            "dateCreated": receipt.executed_at,
            "numberOfItems": receipt.records_retrieved,
            "encodingFormat": "application/json",
            "provider": { "@id": format!("urn:searchright:provider:{}", receipt.provider_id) },
            "isPartOf": { "@id": "./" }
        }));
    }

    for receipt in &sorted_receipts {
        graph.push(json!({
            "@id": format!("urn:searchright:provider:{}", receipt.provider_id),
            "@type": "SoftwareApplication",
            "name": receipt.provider_id
        }));
    }

    for asset in &manifest.assets {
        if asset.reference_only {
            let mut node = Map::new();
            node.insert("@id".to_owned(), Value::String(asset.relative_path.clone()));
            node.insert("@type".to_owned(), Value::String("CreativeWork".to_owned()));
            node.insert("name".to_owned(), Value::String(asset.asset_id.clone()));
            node.insert(
                "accessMode".to_owned(),
                Value::String("reference_only".to_owned()),
            );
            if let Some(note) = &asset.acquisition_note {
                node.insert("description".to_owned(), Value::String(note.clone()));
            }
            node.insert(
                "encodingFormat".to_owned(),
                Value::String(asset.media_type.clone()),
            );
            node.insert(
                "identifier".to_owned(),
                Value::String(asset.digest_blake3.clone()),
            );
            node.insert(
                "sr:blake3Digest".to_owned(),
                Value::String(asset.digest_blake3.clone()),
            );
            if let Some(licence) = &asset.licence_expression {
                node.insert("sdLicense".to_owned(), Value::String(licence.clone()));
            }
            if let Some(byte_size) = asset.byte_size {
                node.insert("contentSize".to_owned(), json!(byte_size));
            }
            node.insert("isPartOf".to_owned(), json!({ "@id": "./" }));
            graph.push(Value::Object(node));
        } else {
            let Some(byte_size) = asset.byte_size else {
                return Err(ProvenanceError::Invariant(format!(
                    "local asset `{}` must declare byte_size",
                    asset.asset_id
                )));
            };
            let mut node = Map::new();
            node.insert("@id".to_owned(), Value::String(asset.relative_path.clone()));
            node.insert("@type".to_owned(), Value::String("File".to_owned()));
            node.insert("name".to_owned(), Value::String(asset.asset_id.clone()));
            node.insert("contentSize".to_owned(), json!(byte_size));
            node.insert(
                "encodingFormat".to_owned(),
                Value::String(asset.media_type.clone()),
            );
            node.insert(
                "identifier".to_owned(),
                Value::String(asset.digest_blake3.clone()),
            );
            node.insert(
                "sr:blake3Digest".to_owned(),
                Value::String(asset.digest_blake3.clone()),
            );
            if let Some(licence) = &asset.licence_expression {
                node.insert("sdLicense".to_owned(), Value::String(licence.clone()));
            }
            node.insert("isPartOf".to_owned(), json!({ "@id": "./" }));
            graph.push(Value::Object(node));
        }
    }

    for event in &sorted_events {
        graph.push(json!({
            "@id": format!("urn:searchright:audit:{}", event.event_id),
            "@type": "CreateAction",
            "name": event.event_type,
            "startTime": event.occurred_at,
            "agent": { "@id": format!("urn:searchright:actor:{}", event.actor.actor_id) },
            "result": { "@id": format!("urn:searchright:review:{}", event.review_id) }
        }));
    }

    for event in &sorted_events {
        let actor_type = if event.actor.actor_type == "human" {
            "Person"
        } else {
            "SoftwareApplication"
        };
        graph.push(json!({
            "@id": format!("urn:searchright:actor:{}", event.actor.actor_id),
            "@type": actor_type,
            "name": event.actor.actor_id,
            "description": event.actor.provenance
        }));
    }

    deduplicate_graph_deterministically(&mut graph);
    if let Some(rest) = graph.get_mut(2..) {
        rest.sort_by(|left, right| {
            let left_id = left.get("@id").and_then(Value::as_str).unwrap_or("");
            let right_id = right.get("@id").and_then(Value::as_str).unwrap_or("");
            left_id.cmp(right_id)
        });
    }
    verify_ro_crate_internal_references(&graph)?;

    Ok(json!({
        "@context": RO_CRATE_1_3_CONTEXT,
        "@graph": graph
    }))
}

/// Build a standards-compliant `W3C PROV-JSON` (`PROV-O`) provenance graph bound to `manifest`.
pub fn build_compliant_prov_o(
    plan: &ReviewPlan,
    receipts: &[SourceReceipt],
    events: &[AuditEvent],
    manifest: &EvidencePackageManifest,
) -> Result<Value, ProvenanceError> {
    validate_provenance_inputs(plan, receipts, events, manifest)?;

    let mut sorted_receipts: Vec<&SourceReceipt> = receipts.iter().collect();
    sorted_receipts.sort_by(|left, right| left.receipt_id.cmp(&right.receipt_id));

    let mut sorted_events: Vec<&AuditEvent> = events.iter().collect();
    sorted_events.sort_by(|left, right| left.event_id.cmp(&right.event_id));

    let package_id = &manifest.metadata.package_id;
    let corpus_entity_id = format!("sr:csl-corpus-{package_id}");
    let sidecars_entity_id = format!("sr:sidecars-{package_id}");
    let manifest_entity_id = format!("sr:manifest-{package_id}");
    let package_build_activity_id = format!("sr:package-build-{package_id}");
    let software_agent_id = format!("sr:software-{}", manifest.code_environment.profile_id);

    let mut entities = Map::new();
    entities.insert(
        format!("sr:review-{}", plan.review_id),
        json!({
            "prov:type": "sr:Review",
            "sr:title": plan.title
        }),
    );
    for receipt in &sorted_receipts {
        entities.insert(
            format!("sr:receipt-{}", receipt.receipt_id),
            json!({
                "prov:type": "sr:SourceReceipt",
                "sr:provider": receipt.provider_id,
                "sr:recordsRetrieved": receipt.records_retrieved,
                "prov:generatedAtTime": receipt.executed_at
            }),
        );
    }
    entities.insert(
        corpus_entity_id.clone(),
        json!({
            "prov:type": "sr:CslCorpus",
            "sr:cslRevision": manifest.csl_revision
        }),
    );
    entities.insert(
        sidecars_entity_id.clone(),
        json!({
            "prov:type": "sr:CslCorpusSidecars",
            "sr:sidecarSummaryDigest": manifest.sidecar_summary_digest
        }),
    );
    entities.insert(
        manifest_entity_id.clone(),
        json!({
            "prov:type": "sr:EvidencePackageManifest",
            "sr:packageSchemaVersion": manifest.metadata.package_schema_version,
            "sr:manifestDigest": manifest.manifest_digest,
            "prov:generatedAtTime": manifest.metadata.created_at
        }),
    );
    for asset in &manifest.assets {
        entities.insert(
            format!("sr:asset-{}", asset.asset_id),
            json!({
                "prov:type": if asset.reference_only { "sr:ReferenceOnlyAsset" } else { "sr:PackageAsset" },
                "sr:relativePath": asset.relative_path,
                "sr:digestBlake3": asset.digest_blake3,
                "sr:accessPartition": asset.access_partition
            }),
        );
    }

    let mut activities = Map::new();
    for event in &sorted_events {
        activities.insert(
            format!("sr:event-{}", event.event_id),
            json!({
                "prov:type": event.event_type,
                "prov:startedAtTime": event.occurred_at
            }),
        );
    }
    activities.insert(
        package_build_activity_id.clone(),
        json!({
            "prov:type": "sr:EvidencePackageBuild",
            "prov:startedAtTime": manifest.metadata.created_at,
            "prov:endedAtTime": manifest.metadata.created_at
        }),
    );

    let mut agents = Map::new();
    for event in &sorted_events {
        agents.insert(
            format!("sr:actor-{}", event.actor.actor_id),
            json!({
                "prov:type": event.actor.actor_type,
                "sr:provenance": event.actor.provenance
            }),
        );
    }
    agents.insert(
        software_agent_id.clone(),
        json!({
            "prov:type": "prov:SoftwareAgent",
            "sr:softwareName": manifest.code_environment.software_name,
            "sr:softwareVersion": manifest.code_environment.software_version,
            "sr:gitCommitSha": manifest.code_environment.git_commit_sha,
            "sr:rustToolchain": manifest.code_environment.rust_toolchain,
            "sr:lockfileDigestBlake3": manifest.code_environment.lockfile_digest_blake3,
            "sr:osArch": manifest.code_environment.os_arch
        }),
    );

    let mut associations = Map::new();
    for event in &sorted_events {
        associations.insert(
            format!("sr:association-{}", event.event_id),
            json!({
                "prov:activity": format!("sr:event-{}", event.event_id),
                "prov:agent": format!("sr:actor-{}", event.actor.actor_id)
            }),
        );
    }
    associations.insert(
        format!("sr:association-package-build-{package_id}"),
        json!({
            "prov:activity": package_build_activity_id,
            "prov:agent": software_agent_id
        }),
    );

    let event_ids_by_hash: BTreeMap<&str, &str> = sorted_events
        .iter()
        .map(|event| (event.event_hash.as_str(), event.event_id.as_str()))
        .collect();
    let mut informed_by = Map::new();
    for event in &sorted_events {
        if let Some(previous_id) = event_ids_by_hash.get(event.previous_hash.as_str()) {
            informed_by.insert(
                format!("sr:informed-{}", event.event_id),
                json!({
                    "prov:informed": format!("sr:event-{}", event.event_id),
                    "prov:informant": format!("sr:event-{previous_id}")
                }),
            );
        }
    }

    let mut derivations = Map::new();
    for receipt in &sorted_receipts {
        derivations.insert(
            format!("sr:derivation-corpus-{package_id}-{}", receipt.receipt_id),
            json!({
                "prov:generatedEntity": corpus_entity_id,
                "prov:usedEntity": format!("sr:receipt-{}", receipt.receipt_id)
            }),
        );
    }
    derivations.insert(
        format!("sr:derivation-manifest-corpus-{package_id}"),
        json!({
            "prov:generatedEntity": manifest_entity_id,
            "prov:usedEntity": corpus_entity_id
        }),
    );
    derivations.insert(
        format!("sr:derivation-manifest-sidecars-{package_id}"),
        json!({
            "prov:generatedEntity": manifest_entity_id,
            "prov:usedEntity": sidecars_entity_id
        }),
    );

    let mut generations = Map::new();
    generations.insert(
        format!("sr:generation-manifest-{package_id}"),
        json!({
            "prov:entity": manifest_entity_id,
            "prov:activity": package_build_activity_id,
            "prov:time": manifest.metadata.created_at
        }),
    );

    let mut usages = Map::new();
    usages.insert(
        format!("sr:usage-corpus-{package_id}"),
        json!({
            "prov:activity": package_build_activity_id,
            "prov:entity": corpus_entity_id
        }),
    );
    usages.insert(
        format!("sr:usage-sidecars-{package_id}"),
        json!({
            "prov:activity": package_build_activity_id,
            "prov:entity": sidecars_entity_id
        }),
    );
    for receipt in &sorted_receipts {
        usages.insert(
            format!("sr:usage-receipt-{package_id}-{}", receipt.receipt_id),
            json!({
                "prov:activity": package_build_activity_id,
                "prov:entity": format!("sr:receipt-{}", receipt.receipt_id)
            }),
        );
    }

    Ok(json!({
        "prefix": {
            "prov": PROV_NAMESPACE,
            "sr": SR_PROV_NAMESPACE
        },
        "sr:serializationProfile": PROV_SERIALIZATION_PROFILE,
        "entity": entities,
        "activity": activities,
        "agent": agents,
        "wasAssociatedWith": associations,
        "wasInformedBy": informed_by,
        "wasDerivedFrom": derivations,
        "wasGeneratedBy": generations,
        "used": usages
    }))
}

fn validate_manifest_components(
    metadata: &EvidencePackageMetadata,
    code_environment: &CodeEnvironmentRevision,
    assets: &[EvidencePackageAsset],
    native_query_digests: &BTreeMap<String, String>,
    receipt_digests: &BTreeMap<String, String>,
    csl_revision: &str,
    sidecar_summary_digest: &str,
) -> Result<(), ProvenanceError> {
    require_clean_text(&metadata.package_id, "metadata.package_id")?;
    require_clean_text(&metadata.review_id, "metadata.review_id")?;
    require_clean_text(
        &metadata.package_schema_version,
        "metadata.package_schema_version",
    )?;
    require_clean_text(&metadata.created_at, "metadata.created_at")?;
    require_clean_text(&metadata.date_published, "metadata.date_published")?;
    require_clean_text(&metadata.package_licence, "metadata.package_licence")?;
    require_clean_text(&metadata.claim_boundary, "metadata.claim_boundary")?;
    if metadata.authors.is_empty() {
        return Err(ProvenanceError::Invariant(
            "`metadata.authors` must not be empty".to_owned(),
        ));
    }
    for author in &metadata.authors {
        require_clean_text(author, "metadata.authors")?;
    }

    require_clean_text(
        &code_environment.software_name,
        "code_environment.software_name",
    )?;
    require_clean_text(
        &code_environment.software_version,
        "code_environment.software_version",
    )?;
    require_clean_text(
        &code_environment.git_commit_sha,
        "code_environment.git_commit_sha",
    )?;
    require_clean_text(
        &code_environment.rust_toolchain,
        "code_environment.rust_toolchain",
    )?;
    validate_blake3_digest(
        &code_environment.lockfile_digest_blake3,
        "code_environment.lockfile_digest_blake3",
    )?;
    require_clean_text(&code_environment.os_arch, "code_environment.os_arch")?;
    require_clean_text(&code_environment.profile_id, "code_environment.profile_id")?;

    let mut seen_asset_ids = BTreeSet::new();
    let mut seen_relative_paths = BTreeSet::new();
    let mut has_transcript_commitment = false;

    for asset in assets {
        require_clean_text(&asset.asset_id, "asset.asset_id")?;
        if !seen_asset_ids.insert(asset.asset_id.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "asset",
                identifier: asset.asset_id.clone(),
            });
        }
        validate_relative_path(&asset.relative_path)?;
        if !seen_relative_paths.insert(asset.relative_path.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "asset path",
                identifier: asset.relative_path.clone(),
            });
        }
        require_clean_text(&asset.media_type, "asset.media_type")?;
        validate_blake3_digest(&asset.digest_blake3, "asset.digest_blake3")?;
        require_clean_text(&asset.access_partition, "asset.access_partition")?;

        if let Some(licence) = &asset.licence_expression {
            require_clean_text(licence, "asset.licence_expression")?;
        }
        if let Some(note) = &asset.acquisition_note {
            require_clean_text(note, "asset.acquisition_note")?;
        }

        if (asset.reference_only || asset.kind == EvidencePackageAssetKind::ReferenceOnlySource)
            && asset.acquisition_note.is_none()
        {
            return Err(ProvenanceError::Invariant(format!(
                "reference-only asset `{}` must include a non-blank acquisition_note",
                asset.asset_id
            )));
        }
        if !asset.reference_only && asset.byte_size.is_none() {
            return Err(ProvenanceError::Invariant(format!(
                "local asset `{}` must declare byte_size",
                asset.asset_id
            )));
        }
        if asset.kind == EvidencePackageAssetKind::TranscriptCommitment {
            has_transcript_commitment = true;
        }
    }

    if metadata.has_notary_proof && !has_transcript_commitment {
        return Err(ProvenanceError::Invariant(
            "`metadata.has_notary_proof` requires at least one `transcript_commitment` asset"
                .to_owned(),
        ));
    }

    for (key, digest) in native_query_digests {
        require_clean_text(key, "native_query_digests.key")?;
        validate_blake3_digest(digest, "native_query_digests.value")?;
    }
    for (key, digest) in receipt_digests {
        require_clean_text(key, "receipt_digests.key")?;
        validate_blake3_digest(digest, "receipt_digests.value")?;
    }

    validate_blake3_digest(csl_revision, "csl_revision")?;
    validate_blake3_digest(sidecar_summary_digest, "sidecar_summary_digest")?;

    Ok(())
}

fn validate_manifest_invariants(manifest: &EvidencePackageManifest) -> Result<(), ProvenanceError> {
    validate_manifest_components(
        &manifest.metadata,
        &manifest.code_environment,
        &manifest.assets,
        &manifest.native_query_digests,
        &manifest.receipt_digests,
        &manifest.csl_revision,
        &manifest.sidecar_summary_digest,
    )?;

    for pair in manifest.assets.windows(2) {
        if let [left, right] = pair
            && (left.relative_path.as_str(), left.asset_id.as_str())
                > (right.relative_path.as_str(), right.asset_id.as_str())
        {
            return Err(ProvenanceError::Invariant(
                "manifest assets must be sorted canonically by `(relative_path, asset_id)`"
                    .to_owned(),
            ));
        }
    }

    Ok(())
}

fn compute_manifest_digest(
    metadata: &EvidencePackageMetadata,
    code_environment: &CodeEnvironmentRevision,
    assets: &[EvidencePackageAsset],
    native_query_digests: &BTreeMap<String, String>,
    receipt_digests: &BTreeMap<String, String>,
    csl_revision: &str,
    sidecar_summary_digest: &str,
) -> Result<String, ProvenanceError> {
    let payload = ManifestDigestPayload {
        metadata,
        code_environment,
        assets,
        native_query_digests,
        receipt_digests,
        csl_revision,
        sidecar_summary_digest,
    };
    let payload_json = serde_json::to_value(payload)?;
    let hex = canonical_json_blake3_hex(&payload_json).map_err(|error| {
        ProvenanceError::Invariant(format!("canonical manifest digest failed: {error}"))
    })?;
    Ok(format!("blake3:{hex}"))
}

fn verify_supplied_bytes(
    asset: &EvidencePackageAsset,
    bytes: &[u8],
) -> Result<(), ProvenanceError> {
    if let Some(expected_size) = asset.byte_size {
        let actual_size = u64::try_from(bytes.len()).map_err(|_| {
            ProvenanceError::Invariant("asset byte length exceeds u64 range".to_owned())
        })?;
        if actual_size != expected_size {
            return Err(ProvenanceError::Invariant(format!(
                "byte_size mismatch for asset `{}` at `{}`: expected {expected_size}, actual {actual_size}",
                asset.asset_id, asset.relative_path
            )));
        }
    }
    let actual_digest = format!("blake3:{}", canonical_blake3_hex(bytes));
    if actual_digest != asset.digest_blake3 {
        return Err(ProvenanceError::DigestMismatch {
            asset_id: asset.asset_id.clone(),
            expected: asset.digest_blake3.clone(),
            actual: actual_digest,
        });
    }
    Ok(())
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

fn validate_blake3_digest(digest: &str, field: &'static str) -> Result<(), ProvenanceError> {
    let Some(hex) = digest.strip_prefix("blake3:") else {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must start with `blake3:`"
        )));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ProvenanceError::Invariant(format!(
            "`{field}` must be `blake3:` followed by 64 lowercase hexadecimal characters"
        )));
    }
    Ok(())
}

fn validate_relative_path(path: &str) -> Result<(), ProvenanceError> {
    require_clean_text(path, "asset.relative_path")?;
    if path.starts_with('/') || path.ends_with('/') {
        return Err(ProvenanceError::Invariant(format!(
            "asset relative_path `{path}` must not have leading or trailing `/`"
        )));
    }
    if path.contains('\\') {
        return Err(ProvenanceError::Invariant(format!(
            "asset relative_path `{path}` must not contain `\\`"
        )));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(ProvenanceError::Invariant(format!(
                "asset relative_path `{path}` must be POSIX-normalized without empty, `.` or `..` segments"
            )));
        }
    }
    Ok(())
}

fn validate_provenance_inputs(
    plan: &ReviewPlan,
    receipts: &[SourceReceipt],
    events: &[AuditEvent],
    manifest: &EvidencePackageManifest,
) -> Result<(), ProvenanceError> {
    plan.validate()?;

    let mut receipt_ids = BTreeSet::new();
    for receipt in receipts {
        receipt.validate()?;
        if receipt.review_id != plan.review_id {
            return Err(ProvenanceError::ReviewMismatch {
                kind: "receipt",
                identifier: receipt.receipt_id.clone(),
            });
        }
        if !receipt_ids.insert(receipt.receipt_id.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "receipt",
                identifier: receipt.receipt_id.clone(),
            });
        }
    }

    let mut event_ids = BTreeSet::new();
    let mut event_hashes = BTreeSet::new();
    for event in events {
        event.validate()?;
        if event.review_id != plan.review_id {
            return Err(ProvenanceError::ReviewMismatch {
                kind: "audit event",
                identifier: event.event_id.clone(),
            });
        }
        if !event_ids.insert(event.event_id.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "audit event",
                identifier: event.event_id.clone(),
            });
        }
        if !event_hashes.insert(event.event_hash.as_str()) {
            return Err(ProvenanceError::DuplicateIdentifier {
                kind: "audit event hash",
                identifier: event.event_hash.clone(),
            });
        }
    }

    for event in events {
        if event.previous_hash != "GENESIS" && !event_hashes.contains(event.previous_hash.as_str())
        {
            return Err(ProvenanceError::UnresolvedPredecessor {
                event_id: event.event_id.clone(),
            });
        }
    }

    if manifest.metadata.review_id != plan.review_id {
        return Err(ProvenanceError::ReviewMismatch {
            kind: "manifest",
            identifier: manifest.metadata.package_id.clone(),
        });
    }
    validate_manifest_invariants(manifest)?;

    Ok(())
}

fn deduplicate_graph_deterministically(graph: &mut Vec<Value>) {
    let mut seen = BTreeSet::new();
    graph.retain(|entity| {
        entity
            .get("@id")
            .and_then(Value::as_str)
            .is_none_or(|identifier| seen.insert(identifier.to_owned()))
    });
}

fn verify_ro_crate_internal_references(graph: &[Value]) -> Result<(), ProvenanceError> {
    let defined_ids: BTreeSet<&str> = graph
        .iter()
        .filter_map(|node| node.get("@id").and_then(Value::as_str))
        .collect();

    for node in graph {
        let Some(object) = node.as_object() else {
            continue;
        };
        for (key, value) in object {
            if key == "@id" || key == "additionalProperty" {
                continue;
            }
            verify_value_references(value, &defined_ids)?;
        }
    }
    Ok(())
}

fn verify_value_references(
    value: &Value,
    defined_ids: &BTreeSet<&str>,
) -> Result<(), ProvenanceError> {
    match value {
        Value::Array(items) => {
            for item in items {
                verify_value_references(item, defined_ids)?;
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
                verify_value_references(child, defined_ids)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}
