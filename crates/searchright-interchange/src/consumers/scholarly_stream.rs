//! Bounded streaming producer for the `org.scholarly.stream` (`1.0.0-design.2`) contract.
//!
//! Streams NDJSON envelopes directly to any [`std::io::Write`] sink without
//! assembling the full export into an in-memory `String`, enforces
//! [`ConsumerExportPolicy`] fail-closed before writing any bytes, preserves
//! lossless `CSL-JSON` publication objects, and computes `SHA-256` digests over
//! `RFC 8785` canonical `change` payloads.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;

use searchright_contracts::{CslCorpusSidecars, RightsRedistributionStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};

use crate::csl_corpus::CslBibliography;

use super::{ConsumerExportPolicy, ConsumerInteropError, preflight_corpus_export};

/// Contract identifier emitted on every envelope.
pub const SCHOLARLY_STREAM_CONTRACT_ID: &str = "org.scholarly.stream";

/// Design-proposal wire version emitted on every envelope.
pub const SCHOLARLY_STREAM_VERSION: &str = "1.0.0-design.2";

/// Required canonicalization scheme identifier for `payload_digest`.
pub const SCHOLARLY_STREAM_CANONICALIZATION: &str = "rfc8785";

/// Lowercase hex SHA-256 digest descriptor matching `$defs.digest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamDigest {
    /// Hash algorithm identifier; must be `"sha256"`.
    pub algorithm: String,
    /// 64-character lowercase hexadecimal digest.
    pub hex: String,
}

impl StreamDigest {
    /// Construct a SHA-256 digest from raw bytes.
    #[must_use]
    pub fn sha256_bytes(bytes: &[u8]) -> Self {
        let mut hex = String::with_capacity(64);
        for byte in Sha256::digest(bytes) {
            let _ = write!(&mut hex, "{byte:02x}");
        }
        Self {
            algorithm: "sha256".to_owned(),
            hex,
        }
    }

    /// Construct a validated SHA-256 digest from a 64-character lowercase hex string.
    pub fn from_hex(hex: impl Into<String>) -> Result<Self, ConsumerInteropError> {
        let hex = hex.into();
        if hex.len() != 64
            || !hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "stream digest must be 64 lowercase hex characters",
            ));
        }
        Ok(Self {
            algorithm: "sha256".to_owned(),
            hex,
        })
    }
}

/// Artifact reference descriptor matching `$defs.artifact`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamArtifactRef {
    /// Logical artifact identifier.
    pub id: String,
    /// Schema identifier for the artifact.
    pub schema_id: String,
    /// SHA-256 digest of the artifact bytes.
    pub digest: StreamDigest,
    /// IANA media type of the artifact.
    pub media_type: String,
}

/// Rights metadata envelope matching `$defs.rights`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamRights {
    /// Metadata redistribution classification (`redistributable`, `restricted`, or `unknown`).
    pub metadata: String,
    /// Abstract redistribution classification (`redistributable`, `restricted`, `unknown`, or `absent`).
    pub abstracts: String,
    /// Full-text redistribution classification (`redistributable`, `restricted`, `unknown`, or `absent`).
    pub full_text: String,
    /// Policy artifact governing this event's rights determination.
    pub policy: StreamArtifactRef,
}

/// Optional lifecycle transition appended after publication upserts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScholarlyLifecycleAction {
    /// Record a correction pointing to an optional replacement artifact.
    Correct {
        /// Target object key being corrected.
        target: String,
        /// Non-empty rationale for the correction.
        reason: String,
        /// Optional replacement artifact reference.
        replacement: Option<StreamArtifactRef>,
    },
    /// Record a retraction of a previously upserted object.
    Retract {
        /// Target object key being retracted.
        target: String,
        /// Non-empty rationale for the retraction.
        reason: String,
        /// Optional replacement or retraction-notice artifact reference.
        replacement: Option<StreamArtifactRef>,
    },
    /// Record a rights-revocation deletion tombstone.
    Delete {
        /// Target object key being deleted.
        target: String,
        /// Non-empty rationale for the deletion (e.g., rights revocation).
        reason: String,
        /// Optional tombstone artifact reference.
        replacement: Option<StreamArtifactRef>,
    },
}

/// Configuration for emitting a bounded `org.scholarly.stream` NDJSON sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScholarlyStreamOptions {
    /// Logical stream identifier.
    pub stream_id: String,
    /// Monotonic epoch number serialized as a decimal `u64` string.
    pub epoch: u64,
    /// Starting sequence number (normally `1`).
    pub start_sequence: u64,
    /// Prefix used to build deterministic `event_id` values.
    pub event_id_prefix: String,
    /// RFC 3339 observation timestamp attached to emitted events.
    pub observed_at: String,
    /// Source revision artifact reference.
    pub source_revision: StreamArtifactRef,
    /// Optional prior revision artifact reference.
    pub prior_revision: Option<StreamArtifactRef>,
    /// Policy artifact embedded in every event's `rights.policy`.
    pub rights_policy: StreamArtifactRef,
    /// Default abstracts rights status when absent from sidecars (`absent` by default).
    pub abstracts_status: String,
    /// Default full-text rights status when absent from sidecars (`absent` by default).
    pub full_text_status: String,
}

/// Summary receipt returned after streaming finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScholarlyStreamReceipt {
    /// Contract identifier emitted (`org.scholarly.stream`).
    pub contract_id: String,
    /// Wire version emitted (`1.0.0-design.2`).
    pub version: String,
    /// Logical stream identifier.
    pub stream_id: String,
    /// Epoch number as decimal string.
    pub epoch: String,
    /// Total envelopes emitted.
    pub event_count: u64,
    /// Final sequence number emitted as decimal string (`"0"` if no events).
    pub last_sequence: String,
    /// SHA-256 hex digest of the last event's canonical `change` payload.
    pub last_payload_digest_hex: Option<String>,
}

/// Input bundle accepted by the `export-scholarly-stream` CLI command.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScholarlyStreamExportInput {
    /// Stream envelope options.
    pub options: ScholarlyStreamOptions,
    /// Canonical CSL-JSON bibliography.
    pub bibliography: CslBibliography,
    /// Verified corpus sidecars.
    pub sidecars: CslCorpusSidecars,
    /// Optional post-upsert lifecycle actions (`correct`, `retract`, `delete`).
    #[serde(default)]
    pub lifecycle_actions: Vec<ScholarlyLifecycleAction>,
    /// Whether restricted records are allowed (defaults to `false`, fail-closed).
    #[serde(default)]
    pub allow_restricted: bool,
    /// Whether unclassified records are allowed (defaults to `false`, fail-closed).
    #[serde(default)]
    pub allow_unclassified_rights: bool,
}

fn validate_artifact_ref(artifact: &StreamArtifactRef) -> Result<(), ConsumerInteropError> {
    if artifact.id.is_empty() || artifact.schema_id.is_empty() || artifact.media_type.is_empty() {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "artifact reference fields must be non-empty",
        ));
    }
    if artifact.digest.algorithm != "sha256" {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "artifact digest algorithm must be sha256",
        ));
    }
    let _ = StreamDigest::from_hex(artifact.digest.hex.clone())?;
    Ok(())
}

fn validate_options(options: &ScholarlyStreamOptions) -> Result<(), ConsumerInteropError> {
    if options.stream_id.is_empty()
        || options.event_id_prefix.is_empty()
        || options.observed_at.is_empty()
    {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "stream_id, event_id_prefix, and observed_at must be non-empty",
        ));
    }
    if options.start_sequence == 0 {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "start_sequence must be at least 1",
        ));
    }
    if !matches!(
        options.abstracts_status.as_str(),
        "redistributable" | "restricted" | "unknown" | "absent"
    ) {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "invalid abstracts_status",
        ));
    }
    if !matches!(
        options.full_text_status.as_str(),
        "redistributable" | "restricted" | "unknown" | "absent"
    ) {
        return Err(ConsumerInteropError::MalformedConsumerInput(
            "invalid full_text_status",
        ));
    }
    validate_artifact_ref(&options.source_revision)?;
    if let Some(prior) = &options.prior_revision {
        validate_artifact_ref(prior)?;
    }
    validate_artifact_ref(&options.rights_policy)?;
    Ok(())
}

/// Produce a deterministic RFC 8785 (JCS) canonical UTF-8 JSON representation for
/// objects, arrays, strings, integers, booleans, and `null`.
fn jcs_canonical_json(value: &Value, out: &mut String) -> Result<(), ConsumerInteropError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                let _ = write!(out, "{i}");
            } else if let Some(u) = n.as_u64() {
                let _ = write!(out, "{u}");
            } else if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    return Err(ConsumerInteropError::MalformedConsumerInput(
                        "non-finite number cannot be canonicalized per RFC 8785",
                    ));
                }
                let encoded = serde_json::to_string(n)?;
                out.push_str(&encoded);
            } else {
                return Err(ConsumerInteropError::MalformedConsumerInput(
                    "unsupported JSON number representation",
                ));
            }
        }
        Value::String(s) => {
            let encoded = serde_json::to_string(s)?;
            out.push_str(&encoded);
        }
        Value::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                jcs_canonical_json(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&str, &Value)> =
                map.iter().map(|(k, v)| (k.as_str(), v)).collect();
            // RFC 8785 sorts member names by UTF-16 code units.
            entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (idx, (key, val)) in entries.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let encoded_key = serde_json::to_string(key)?;
                out.push_str(&encoded_key);
                out.push(':');
                jcs_canonical_json(val, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

const fn rights_label(status: &RightsRedistributionStatus) -> &'static str {
    match status {
        RightsRedistributionStatus::Permitted => "redistributable",
        RightsRedistributionStatus::Restricted
        | RightsRedistributionStatus::ReferenceOnly
        | RightsRedistributionStatus::ReviewRequired => "restricted",
        RightsRedistributionStatus::Unknown => "unknown",
    }
}

fn emit_envelope<W: Write>(
    writer: &mut W,
    options: &ScholarlyStreamOptions,
    sequence: u64,
    prior_revision: Option<&StreamArtifactRef>,
    rights: &StreamRights,
    change: &Value,
) -> Result<String, ConsumerInteropError> {
    let mut canonical = String::new();
    jcs_canonical_json(change, &mut canonical)?;
    let payload_digest = StreamDigest::sha256_bytes(canonical.as_bytes());
    let payload_hex = payload_digest.hex.clone();

    let mut env = Map::new();
    env.insert(
        "contract_id".to_owned(),
        Value::String(SCHOLARLY_STREAM_CONTRACT_ID.to_owned()),
    );
    env.insert(
        "version".to_owned(),
        Value::String(SCHOLARLY_STREAM_VERSION.to_owned()),
    );
    env.insert(
        "stream_id".to_owned(),
        Value::String(options.stream_id.clone()),
    );
    env.insert("epoch".to_owned(), Value::String(options.epoch.to_string()));
    env.insert("sequence".to_owned(), Value::String(sequence.to_string()));
    env.insert(
        "event_id".to_owned(),
        Value::String(format!("{}-{sequence}", options.event_id_prefix)),
    );
    env.insert(
        "observed_at".to_owned(),
        Value::String(options.observed_at.clone()),
    );
    env.insert(
        "source_revision".to_owned(),
        serde_json::to_value(&options.source_revision)?,
    );
    env.insert(
        "prior_revision".to_owned(),
        match prior_revision {
            Some(prior) => serde_json::to_value(prior)?,
            None => Value::Null,
        },
    );
    env.insert("rights".to_owned(), serde_json::to_value(rights)?);
    env.insert(
        "canonicalization".to_owned(),
        Value::String(SCHOLARLY_STREAM_CANONICALIZATION.to_owned()),
    );
    env.insert(
        "payload_digest".to_owned(),
        serde_json::to_value(&payload_digest)?,
    );
    env.insert("change".to_owned(), change.clone());

    let line = serde_json::to_string(&Value::Object(env))?;
    writer
        .write_all(line.as_bytes())
        .and_then(|()| writer.write_all(b"\n"))
        .map_err(|_| ConsumerInteropError::MalformedConsumerInput("stream write failed"))?;
    Ok(payload_hex)
}

/// Stream a verified CSL corpus and optional lifecycle transitions as
/// `org.scholarly.stream` (`1.0.0-design.2`) NDJSON envelopes directly into `writer`.
pub fn write_scholarly_stream<W: Write>(
    writer: &mut W,
    options: &ScholarlyStreamOptions,
    bib: &CslBibliography,
    sidecars: &CslCorpusSidecars,
    lifecycle_actions: &[ScholarlyLifecycleAction],
    policy: ConsumerExportPolicy,
) -> Result<ScholarlyStreamReceipt, ConsumerInteropError> {
    validate_options(options)?;
    let _bundle = preflight_corpus_export(bib, sidecars, policy)?;

    let mut metadata_rights_by_id: BTreeMap<&str, &'static str> = BTreeMap::new();
    for entry in &sidecars.rights {
        metadata_rights_by_id.insert(
            entry.csl_id.as_str(),
            rights_label(&entry.redistribution_status),
        );
    }

    let mut sequence = options.start_sequence;
    let mut current_prior = options.prior_revision.clone();
    let mut event_count: u64 = 0;
    let mut last_sequence: u64 = 0;
    let mut last_payload_digest_hex: Option<String> = None;

    for item in &bib.references {
        let Some(key) = item
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "CSL publication item missing string id",
            ));
        };
        let Some(csl_type) = item
            .get("type")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "CSL publication item missing string type",
            ));
        };
        let _ = csl_type;

        let metadata_status = metadata_rights_by_id.get(key).copied().unwrap_or("unknown");
        let rights = StreamRights {
            metadata: metadata_status.to_owned(),
            abstracts: options.abstracts_status.clone(),
            full_text: options.full_text_status.clone(),
            policy: options.rights_policy.clone(),
        };

        let change = json!({
            "op": "upsert",
            "object": {
                "kind": "publication",
                "key": key,
                "csl": item,
                "extensions": [],
            }
        });

        let digest_hex = emit_envelope(
            writer,
            options,
            sequence,
            current_prior.as_ref(),
            &rights,
            &change,
        )?;
        current_prior = Some(options.source_revision.clone());
        last_payload_digest_hex = Some(digest_hex);
        last_sequence = sequence;
        event_count =
            event_count
                .checked_add(1)
                .ok_or(ConsumerInteropError::MalformedConsumerInput(
                    "event_count overflow",
                ))?;
        sequence = sequence
            .checked_add(1)
            .ok_or(ConsumerInteropError::MalformedConsumerInput(
                "sequence overflow",
            ))?;
    }

    for action in lifecycle_actions {
        let (target, reason, replacement, op) = match action {
            ScholarlyLifecycleAction::Correct {
                target,
                reason,
                replacement,
            } => (target, reason, replacement, "correct"),
            ScholarlyLifecycleAction::Retract {
                target,
                reason,
                replacement,
            } => (target, reason, replacement, "retract"),
            ScholarlyLifecycleAction::Delete {
                target,
                reason,
                replacement,
            } => (target, reason, replacement, "delete"),
        };
        if target.is_empty() || reason.is_empty() {
            return Err(ConsumerInteropError::MalformedConsumerInput(
                "lifecycle action target and reason must be non-empty",
            ));
        }
        if let Some(rep) = replacement {
            validate_artifact_ref(rep)?;
        }
        let metadata_status = if op == "delete" {
            "restricted"
        } else {
            metadata_rights_by_id
                .get(target.as_str())
                .copied()
                .unwrap_or("unknown")
        };
        let rights = StreamRights {
            metadata: metadata_status.to_owned(),
            abstracts: if op == "delete" {
                "absent".to_owned()
            } else {
                options.abstracts_status.clone()
            },
            full_text: if op == "delete" {
                "absent".to_owned()
            } else {
                options.full_text_status.clone()
            },
            policy: options.rights_policy.clone(),
        };
        let replacement_value = match replacement {
            Some(rep) => serde_json::to_value(rep)?,
            None => Value::Null,
        };
        let change = json!({
            "op": op,
            "target": target,
            "reason": reason,
            "replacement": replacement_value,
        });
        let digest_hex = emit_envelope(
            writer,
            options,
            sequence,
            current_prior.as_ref(),
            &rights,
            &change,
        )?;
        current_prior = Some(options.source_revision.clone());
        last_payload_digest_hex = Some(digest_hex);
        last_sequence = sequence;
        event_count =
            event_count
                .checked_add(1)
                .ok_or(ConsumerInteropError::MalformedConsumerInput(
                    "event_count overflow",
                ))?;
        sequence = sequence
            .checked_add(1)
            .ok_or(ConsumerInteropError::MalformedConsumerInput(
                "sequence overflow",
            ))?;
    }

    writer
        .flush()
        .map_err(|_| ConsumerInteropError::MalformedConsumerInput("stream flush failed"))?;

    Ok(ScholarlyStreamReceipt {
        contract_id: SCHOLARLY_STREAM_CONTRACT_ID.to_owned(),
        version: SCHOLARLY_STREAM_VERSION.to_owned(),
        stream_id: options.stream_id.clone(),
        epoch: options.epoch.to_string(),
        event_count,
        last_sequence: last_sequence.to_string(),
        last_payload_digest_hex,
    })
}

#[cfg(test)]
mod tests {
    use searchright_contracts::{
        CSL_CORPUS_SIDECARS_SCHEMA_VERSION, RightsRedistributionStatus, RightsSidecarEntry,
    };

    use super::*;
    use crate::csl_corpus::{CslCorpusError, canonical_csl_bibliography};

    fn sample_digest(byte: char) -> StreamDigest {
        StreamDigest {
            algorithm: "sha256".to_owned(),
            hex: std::iter::repeat_n(byte, 64).collect(),
        }
    }

    fn sample_options() -> ScholarlyStreamOptions {
        ScholarlyStreamOptions {
            stream_id: "searchright-e06-stream".to_owned(),
            epoch: 1,
            start_sequence: 1,
            event_id_prefix: "sr-e06".to_owned(),
            observed_at: "2026-12-31T00:00:00Z".to_owned(),
            source_revision: StreamArtifactRef {
                id: "searchright:e06-corpus".to_owned(),
                schema_id: "org.searchright.csl-corpus.v1".to_owned(),
                digest: sample_digest('1'),
                media_type: "application/json".to_owned(),
            },
            prior_revision: None,
            rights_policy: StreamArtifactRef {
                id: "searchright:public-policy".to_owned(),
                schema_id: "org.searchright.rights-policy.v1".to_owned(),
                digest: sample_digest('2'),
                media_type: "application/json".to_owned(),
            },
            abstracts_status: "absent".to_owned(),
            full_text_status: "absent".to_owned(),
        }
    }

    fn sample_corpus(
        redistribution_status: RightsRedistributionStatus,
    ) -> Result<(CslBibliography, CslCorpusSidecars), CslCorpusError> {
        let bib = canonical_csl_bibliography(
            r#"[{"id":"work:1","type":"article-journal","title":"Sample systematic review record","issued":{"date-parts":[[2025]]}}]"#,
        )?;
        let sidecars = CslCorpusSidecars {
            schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
            corpus_id: "e06-corpus".to_owned(),
            bibliography_revision: bib.revision.clone(),
            canonical_write_permitted: false,
            rights: vec![RightsSidecarEntry {
                csl_id: "work:1".to_owned(),
                source_observation_id: "obs:1".to_owned(),
                redistribution_status,
                licence_expression: Some("CC0-1.0".to_owned()),
                access_partition: "public".to_owned(),
                full_text_retained: false,
                policy_note: None,
            }],
            lineage: Vec::new(),
            source_records: Vec::new(),
            affiliations: Vec::new(),
            citation_edges: Vec::new(),
            identities: Vec::new(),
        };
        Ok((bib, sidecars))
    }

    #[test]
    fn jcs_matches_reference_fixture_digest() -> Result<(), Box<dyn std::error::Error>> {
        let change = json!({
            "op": "upsert",
            "object": {
                "kind": "publication",
                "key": "fixture:paper-1",
                "csl": {
                    "id": "fixture:paper-1",
                    "type": "article-journal",
                    "title": "Synthetic scholarly stream fixture",
                    "issued": { "date-parts": [[2025]] }
                },
                "extensions": []
            }
        });
        let mut canonical = String::new();
        jcs_canonical_json(&change, &mut canonical)?;
        let digest = StreamDigest::sha256_bytes(canonical.as_bytes());
        assert_eq!(
            digest.hex,
            "12619bcc464977a8d18ea097202b502bcc2487b54ea689e30d356947bb26fd56"
        );
        Ok(())
    }

    #[test]
    fn streams_full_lifecycle_and_matches_rfc8785_digests() -> Result<(), Box<dyn std::error::Error>>
    {
        let (bib, sidecars) = sample_corpus(RightsRedistributionStatus::Permitted)?;
        let actions = vec![
            ScholarlyLifecycleAction::Correct {
                target: "work:1".to_owned(),
                reason: "Metadata year correction".to_owned(),
                replacement: None,
            },
            ScholarlyLifecycleAction::Retract {
                target: "work:1".to_owned(),
                reason: "Publisher retraction notice".to_owned(),
                replacement: None,
            },
            ScholarlyLifecycleAction::Delete {
                target: "work:1".to_owned(),
                reason: "Source rights revoked".to_owned(),
                replacement: None,
            },
        ];
        let mut out = Vec::new();
        let receipt = write_scholarly_stream(
            &mut out,
            &sample_options(),
            &bib,
            &sidecars,
            &actions,
            ConsumerExportPolicy::default(),
        )?;
        assert_eq!(receipt.event_count, 4);
        assert_eq!(receipt.last_sequence, "4");
        let text = String::from_utf8(out)?;
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4);

        for (idx, line) in lines.iter().enumerate() {
            let env: Value = serde_json::from_str(line)?;
            assert_eq!(
                env.get("contract_id").and_then(Value::as_str),
                Some(SCHOLARLY_STREAM_CONTRACT_ID)
            );
            assert_eq!(
                env.get("version").and_then(Value::as_str),
                Some(SCHOLARLY_STREAM_VERSION)
            );
            assert_eq!(
                env.get("sequence").and_then(Value::as_str),
                Some((idx + 1).to_string().as_str())
            );
            let mut canonical = String::new();
            let change = env
                .get("change")
                .ok_or("missing change object in envelope")?;
            jcs_canonical_json(change, &mut canonical)?;
            let expected = StreamDigest::sha256_bytes(canonical.as_bytes()).hex;
            assert_eq!(
                env.get("payload_digest")
                    .and_then(|d| d.get("hex"))
                    .and_then(Value::as_str),
                Some(expected.as_str())
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_restricted_record_before_emitting_bytes() -> Result<(), Box<dyn std::error::Error>> {
        let (bib, sidecars) = sample_corpus(RightsRedistributionStatus::Restricted)?;
        let mut out = Vec::new();
        let err = write_scholarly_stream(
            &mut out,
            &sample_options(),
            &bib,
            &sidecars,
            &[],
            ConsumerExportPolicy::default(),
        )
        .err();
        assert!(matches!(err, Some(ConsumerInteropError::RestrictedRecord)));
        assert!(out.is_empty());
        Ok(())
    }
}
