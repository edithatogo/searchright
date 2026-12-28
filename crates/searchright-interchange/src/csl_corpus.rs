//! Stable CSL-JSON bibliography identity with explicit, non-lossy admission rules.
//!
//! This is a Searchright-scoped content identity, not RFC 8785/JCS and not a
//! digest of source observations, rights or provenance sidecars. Those have
//! separate immutable revisions in the search-run evidence manifest.
//! Numeric values must be exact signed/unsigned 64-bit integer tokens. Fractional,
//! exponent, negative-zero and out-of-range numeric tokens are refused instead
//! of being rounded before hashing. Bibliographic string values are preserved.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use searchright_contracts::{
    BibliographicRecord, CSL_CORPUS_SIDECARS_SCHEMA_VERSION, ConsumerProjectionLossEntry,
    ContractError, CslCorpusSidecars, FieldLossDisposition, IdentityReconciliationStatus,
    IdentitySidecarEntry, InterchangeFormat, LineageSidecarEntry, RightsRedistributionStatus,
    RightsSidecarEntry, SourceReceipt, SourceRecordSidecarEntry, Validate,
};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::{InterchangeError, export_records};

/// A canonically ordered CSL-JSON bibliography and its BLAKE3 content revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CslBibliography {
    /// Items sorted by stable CSL reference id, with recursive object-key ordering.
    pub references: Vec<Value>,
    /// Searchright bibliography revision, prefixed to distinguish its hash domain.
    pub revision: String,
}

/// BLAKE3 digests of each canonicalised CSL corpus sidecar section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CslSidecarDigests {
    /// Digest of the sorted `rights` sidecar entries formatted as `blake3:<64-hex>`.
    pub rights: String,
    /// Digest of the sorted `lineage` sidecar entries formatted as `blake3:<64-hex>`.
    pub lineage: String,
    /// Digest of the sorted `source_records` sidecar entries formatted as `blake3:<64-hex>`.
    pub source_records: String,
    /// Digest of the sorted `citation_edges` sidecar entries formatted as `blake3:<64-hex>`.
    pub citation_edges: String,
    /// Digest of the sorted `affiliations` sidecar entries formatted as `blake3:<64-hex>`.
    pub affiliations: String,
    /// Digest of the sorted `identities` sidecar entries formatted as `blake3:<64-hex>`.
    pub identities: String,
}

/// Verified CSL corpus bundle revision linking a canonical bibliography and its sidecars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CslCorpusBundleRevision {
    /// Stable identifier for the exported CSL corpus.
    pub corpus_id: String,
    /// BLAKE3 revision digest of the companion bibliography formatted as `blake3:<64-hex>`.
    pub bibliography_revision: String,
    /// Individual BLAKE3 digests for each sidecar section.
    pub sidecar_digests: CslSidecarDigests,
    /// Combined BLAKE3 digest of the corpus bundle formatted as `blake3:<64-hex>`.
    pub corpus_revision: String,
}

/// Verified CSL corpus export produced from canonical source search records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCslExportResult {
    /// Canonically ordered `CSL-JSON` bibliography and its `BLAKE3` revision digest.
    pub bibliography: CslBibliography,
    /// Non-canonical provenance, lineage, rights, and identity sidecars bound to the bibliography.
    pub sidecars: CslCorpusSidecars,
    /// Verified corpus bundle revision linking the bibliography and its sidecars.
    pub bundle_revision: CslCorpusBundleRevision,
    /// Count of source records dropped during canonical CSL export (always `0` on success).
    pub dropped_source_records: u64,
    /// Explicit per-field loss entries for record metadata omitted or truncated in `CSL-JSON`.
    pub losses: Vec<ConsumerProjectionLossEntry>,
}

/// Failure to construct an unambiguous canonical bibliography or verify its sidecars.
#[derive(Debug, thiserror::Error)]
pub enum CslCorpusError {
    /// Malformed JSON or input outside the unambiguous identity profile.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Sidecar contract validation failed.
    #[error(transparent)]
    Contract(#[from] ContractError),
    /// Bibliographic interchange export failed.
    #[error(transparent)]
    Interchange(#[from] InterchangeError),
    /// Root must be an array.
    #[error("CSL-JSON bibliography must be an array")]
    NotArray,
    /// All entries must be CSL-JSON objects.
    #[error("CSL-JSON item at index {0} must be an object")]
    NotObject(usize),
    /// A missing or invalid CSL id cannot be silently replaced with a generated id.
    #[error("CSL-JSON item at index {0} needs a nonblank string id")]
    InvalidId(usize),
    /// All canonical reference ids are unique.
    #[error("duplicate CSL-JSON reference id: {0}")]
    DuplicateId(String),
    /// A CSL item must declare a nonblank type.
    #[error("CSL-JSON item at index {0} needs a nonblank string type")]
    InvalidType(usize),
    /// Sidecar `bibliography_revision` does not match the canonical bibliography revision.
    #[error("sidecar bibliography revision mismatch: expected {expected}, got {actual}")]
    BibliographyRevisionMismatch {
        /// Canonical bibliography revision expected by the verification boundary.
        expected: String,
        /// Revision declared in the sidecar bundle.
        actual: String,
    },
    /// A sidecar entry references a CSL id absent from the companion bibliography.
    #[error("orphaned CSL reference id in {kind} sidecar")]
    OrphanedSidecar {
        /// Sidecar section containing the orphaned CSL reference id.
        kind: &'static str,
    },
    /// A record's `source_receipt_id` does not match the supplied [`SourceReceipt`].
    #[error("bibliographic record source_receipt_id does not match source receipt")]
    SourceReceiptMismatch,
    /// Canonical CSL export record count differs from the input source record count.
    #[error("canonical CSL export record count differs from source record count")]
    DroppedSourceRecords,
}

/// Construct a stable, non-destructive bibliography projection from CSL-JSON.
///
/// The output is independent of JSON object key order and record order. This
/// function rejects duplicate JSON members at every nesting level before any
/// field can be overwritten, and refuses numbers outside the exact integer
/// profile. It checks the reference identity boundary; full CSL schema conformance
/// is deliberately delegated to a pinned upstream CSL schema validator.
/// It does not create source identifiers, merge records or discard extra fields.
pub fn canonical_csl_bibliography(input: &str) -> Result<CslBibliography, CslCorpusError> {
    let StrictJson(mut document) = serde_json::from_str(input)?;
    document.sort_all_objects();
    let Value::Array(items) = document else {
        return Err(CslCorpusError::NotArray);
    };
    let mut normalised = BTreeMap::new();
    for (index, item) in items.into_iter().enumerate() {
        let object = item.as_object().ok_or(CslCorpusError::NotObject(index))?;
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or(CslCorpusError::InvalidId(index))?;
        let slot = match normalised.entry(id.to_owned()) {
            std::collections::btree_map::Entry::Vacant(slot) => slot,
            std::collections::btree_map::Entry::Occupied(slot) => {
                return Err(CslCorpusError::DuplicateId(slot.key().clone()));
            }
        };
        if object
            .get("type")
            .and_then(Value::as_str)
            .is_none_or(|kind| kind.trim().is_empty())
        {
            return Err(CslCorpusError::InvalidType(index));
        }
        slot.insert(item);
    }
    let references: Vec<Value> = normalised.into_values().collect();
    let payload = serde_json::to_vec(&references)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"searchright/csl-bibliography/v1\n");
    hasher.update(&payload);
    let revision = format!("blake3:{}", hasher.finalize().to_hex());
    Ok(CslBibliography {
        references,
        revision,
    })
}

fn sidecar_section_digest<T: Serialize>(
    kind: &'static str,
    entries: &[T],
) -> Result<String, CslCorpusError> {
    let mut encoded = Vec::with_capacity(entries.len());
    for entry in entries {
        let mut value = serde_json::to_value(entry)?;
        value.sort_all_objects();
        encoded.push(serde_json::to_vec(&value)?);
    }
    encoded.sort();

    let mut hasher = blake3::Hasher::new();
    hasher.update(b"searchright/csl-sidecar/");
    hasher.update(kind.as_bytes());
    hasher.update(b"/v1\n");
    for bytes in encoded {
        hasher.update(&u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
        hasher.update(&bytes);
    }
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

/// Verify CSL corpus sidecars against a canonical bibliography and compute bundle digests.
pub fn verify_csl_corpus_sidecars(
    bibliography: &CslBibliography,
    sidecars: &CslCorpusSidecars,
) -> Result<CslCorpusBundleRevision, CslCorpusError> {
    sidecars.validate()?;
    if sidecars.bibliography_revision != bibliography.revision {
        return Err(CslCorpusError::BibliographyRevisionMismatch {
            expected: bibliography.revision.clone(),
            actual: sidecars.bibliography_revision.clone(),
        });
    }

    let known_ids: BTreeSet<&str> = bibliography
        .references
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .collect();

    for entry in &sidecars.rights {
        if !known_ids.contains(entry.csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar { kind: "rights" });
        }
    }
    for entry in &sidecars.lineage {
        if !known_ids.contains(entry.csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar { kind: "lineage" });
        }
    }
    for entry in &sidecars.source_records {
        if !known_ids.contains(entry.csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar {
                kind: "source_records",
            });
        }
    }
    for entry in &sidecars.citation_edges {
        if !known_ids.contains(entry.citing_csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar {
                kind: "citation_edges",
            });
        }
        if let Some(cited_csl_id) = entry.cited_csl_id.as_deref()
            && !known_ids.contains(cited_csl_id)
        {
            return Err(CslCorpusError::OrphanedSidecar {
                kind: "citation_edges",
            });
        }
    }
    for entry in &sidecars.affiliations {
        if !known_ids.contains(entry.csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar {
                kind: "affiliations",
            });
        }
    }
    for entry in &sidecars.identities {
        if !known_ids.contains(entry.csl_id.as_str()) {
            return Err(CslCorpusError::OrphanedSidecar { kind: "identities" });
        }
    }

    let sidecar_digests = CslSidecarDigests {
        rights: sidecar_section_digest("rights", &sidecars.rights)?,
        lineage: sidecar_section_digest("lineage", &sidecars.lineage)?,
        source_records: sidecar_section_digest("source_records", &sidecars.source_records)?,
        citation_edges: sidecar_section_digest("citation_edges", &sidecars.citation_edges)?,
        affiliations: sidecar_section_digest("affiliations", &sidecars.affiliations)?,
        identities: sidecar_section_digest("identities", &sidecars.identities)?,
    };

    let mut bundle_manifest = serde_json::json!({
        "bibliography_revision": bibliography.revision,
        "corpus_id": sidecars.corpus_id,
        "sidecar_digests": &sidecar_digests,
    });
    bundle_manifest.sort_all_objects();
    let payload = serde_json::to_vec(&bundle_manifest)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"searchright/csl-corpus-bundle/v1\n");
    hasher.update(&payload);
    let corpus_revision = format!("blake3:{}", hasher.finalize().to_hex());

    Ok(CslCorpusBundleRevision {
        corpus_id: sidecars.corpus_id.clone(),
        bibliography_revision: bibliography.revision.clone(),
        sidecar_digests,
        corpus_revision,
    })
}

fn push_loss(
    losses: &mut Vec<ConsumerProjectionLossEntry>,
    csl_id: &str,
    field_path: &str,
    disposition: FieldLossDisposition,
    detail: &str,
) {
    losses.push(ConsumerProjectionLossEntry {
        csl_id: csl_id.to_owned(),
        field_path: field_path.to_owned(),
        disposition,
        detail: detail.to_owned(),
    });
}

fn collect_source_projection_losses(
    record: &BibliographicRecord,
    losses: &mut Vec<ConsumerProjectionLossEntry>,
) {
    let csl_id = record.native_id.as_str();
    if !record.subjects.is_empty() {
        push_loss(
            losses,
            csl_id,
            "/subjects",
            FieldLossDisposition::Omitted,
            "source record subjects are not projected to canonical CSL-JSON",
        );
    }
    if record.identifiers.pmcid.is_some() {
        push_loss(
            losses,
            csl_id,
            "/identifiers/pmcid",
            FieldLossDisposition::Omitted,
            "source record PMCID identifier is not projected to canonical CSL-JSON",
        );
    }
    if record.identifiers.openalex.is_some() {
        push_loss(
            losses,
            csl_id,
            "/identifiers/openalex",
            FieldLossDisposition::Omitted,
            "source record OpenAlex identifier is not projected to canonical CSL-JSON",
        );
    }
    if record.identifiers.trial_registration.is_some() {
        push_loss(
            losses,
            csl_id,
            "/identifiers/trial_registration",
            FieldLossDisposition::Omitted,
            "source record trial_registration identifier is not projected to canonical CSL-JSON",
        );
    }
    if !record.identifiers.other.is_empty() {
        push_loss(
            losses,
            csl_id,
            "/identifiers/other",
            FieldLossDisposition::Omitted,
            "source record additional namespaced identifiers are not projected to canonical CSL-JSON",
        );
    }
    if record.urls.len() > 1 {
        push_loss(
            losses,
            csl_id,
            "/urls",
            FieldLossDisposition::Truncated,
            "only the first source record URL is projected to CSL-JSON URL",
        );
    }
    if record.languages.len() > 1 {
        push_loss(
            losses,
            csl_id,
            "/languages",
            FieldLossDisposition::Truncated,
            "only the first source record language is projected to CSL-JSON language",
        );
    }
    if record.publication_date.is_some() {
        push_loss(
            losses,
            csl_id,
            "/publication_date",
            FieldLossDisposition::Omitted,
            "only publication_year is projected to CSL-JSON issued when no original CSL issued field is present",
        );
    }
    let has_non_empty_provider_metadata = match &record.provider_metadata {
        Value::Null => false,
        Value::Object(map) => !map.is_empty(),
        _ => true,
    };
    if has_non_empty_provider_metadata {
        push_loss(
            losses,
            csl_id,
            "/provider_metadata",
            FieldLossDisposition::Omitted,
            "raw provider_metadata payload is retained via source record digest rather than unconditional CSL-JSON projection",
        );
    }
}

/// Export validated source records into a verified canonical CSL corpus bundle.
///
/// Builds canonical `CSL-JSON` entries alongside provenance, lineage, rights, and identity
/// sidecars plus explicit field-loss receipts.
///
/// Each input record must validate and belong to `receipt` (`record.source_receipt_id ==
/// receipt.receipt_id`). Canonical `CSL-JSON` requires nonblank, unique `native_id` identifiers
/// and rejects non-integer JSON numbers under the unambiguous identity profile; therefore, if
/// `record.provider_metadata` carries an original `CSL-JSON` object containing floating-point
/// numbers, [`canonical_csl_bibliography`] will reject it rather than rounding before hashing.
pub fn export_search_records_to_csl_corpus(
    corpus_id: &str,
    receipt: &SourceReceipt,
    records: &[BibliographicRecord],
    run_id: &str,
    attempt_id: &str,
    is_live_observation: bool,
) -> Result<SourceCslExportResult, CslCorpusError> {
    receipt.validate()?;
    for record in records {
        record.validate()?;
        if record.source_receipt_id != receipt.receipt_id {
            return Err(CslCorpusError::SourceReceiptMismatch);
        }
    }

    let csl_json = export_records(records, InterchangeFormat::CslJson)?;
    let bibliography = canonical_csl_bibliography(&csl_json)?;
    if bibliography.references.len() != records.len() {
        return Err(CslCorpusError::DroppedSourceRecords);
    }

    let mut sorted_records: Vec<&BibliographicRecord> = records.iter().collect();
    sorted_records.sort_by(|left, right| left.native_id.cmp(&right.native_id));

    let mut rights = Vec::with_capacity(sorted_records.len());
    let mut lineage = Vec::with_capacity(sorted_records.len());
    let mut source_records = Vec::with_capacity(sorted_records.len());
    let mut identities = Vec::with_capacity(sorted_records.len());
    let mut losses = Vec::new();

    for record in sorted_records {
        let csl_id = record.native_id.clone();
        let source_observation_id = format!("{}:{}", receipt.receipt_id, record.record_id);

        let mut canonical_record_value = serde_json::to_value(record)?;
        canonical_record_value.sort_all_objects();
        let raw_payload_digest = format!(
            "blake3:{}",
            blake3::hash(&serde_json::to_vec(&canonical_record_value)?).to_hex()
        );

        source_records.push(SourceRecordSidecarEntry {
            csl_id: csl_id.clone(),
            source_observation_id: source_observation_id.clone(),
            source_receipt_id: receipt.receipt_id.clone(),
            provider_id: receipt.provider_id.clone(),
            native_id: record.native_id.clone(),
            raw_payload_digest,
            media_type: "application/vnd.searchright.bibliographic-record+json".to_owned(),
            is_live_observation,
        });

        lineage.push(LineageSidecarEntry {
            csl_id: csl_id.clone(),
            field_path: "/".to_owned(),
            source_observation_id: source_observation_id.clone(),
            run_id: run_id.to_owned(),
            attempt_id: attempt_id.to_owned(),
            provider_id: receipt.provider_id.clone(),
            captured_at: receipt.executed_at.clone(),
            transform_note: Some(
                "projected from canonical BibliographicRecord to CSL-JSON".to_owned(),
            ),
        });

        rights.push(RightsSidecarEntry {
            csl_id: csl_id.clone(),
            source_observation_id,
            redistribution_status: RightsRedistributionStatus::ReviewRequired,
            licence_expression: None,
            access_partition: format!("provider:{}", receipt.provider_id),
            full_text_retained: false,
            policy_note: Some(
                "conservative default until provider rights clearance is recorded".to_owned(),
            ),
        });

        identities.push(IdentitySidecarEntry {
            csl_id,
            source_system: receipt.provider_id.clone(),
            external_id: record.record_id.clone(),
            reconciliation_owner: "searchright_local".to_owned(),
            status: IdentityReconciliationStatus::Unverified,
        });

        collect_source_projection_losses(record, &mut losses);
    }

    let sidecars = CslCorpusSidecars {
        schema_version: CSL_CORPUS_SIDECARS_SCHEMA_VERSION.to_owned(),
        corpus_id: corpus_id.to_owned(),
        bibliography_revision: bibliography.revision.clone(),
        canonical_write_permitted: false,
        rights,
        lineage,
        source_records,
        citation_edges: Vec::new(),
        affiliations: Vec::new(),
        identities,
    };

    let bundle_revision = verify_csl_corpus_sidecars(&bibliography, &sidecars)?;
    Ok(SourceCslExportResult {
        bibliography,
        sidecars,
        bundle_revision,
        dropped_source_records: 0,
        losses,
    })
}

/// Refuse ambiguous members and numeric conversions before constructing values.
struct StrictJson(Value);

impl<'de> Deserialize<'de> for StrictJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StrictVisitor;

        impl<'de> Visitor<'de> for StrictVisitor {
            type Value = StrictJson;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON value with unique object members")
            }

            fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::Bool(value)))
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::Number(value.into())))
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::Number(value.into())))
            }

            fn visit_f64<E: serde::de::Error>(self, _value: f64) -> Result<Self::Value, E> {
                Err(E::custom(
                    "CSL identity requires exact 64-bit integer JSON numbers",
                ))
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::String(value.to_owned())))
            }

            fn visit_string<E: serde::de::Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::String(value)))
            }

            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(StrictJson(Value::Null))
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut sequence: A,
            ) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(StrictJson(value)) = sequence.next_element()? {
                    items.push(value);
                }
                Ok(StrictJson(Value::Array(items)))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Self::Value, A::Error> {
                let mut fields = Map::new();
                while let Some(key) = object.next_key::<String>()? {
                    if fields.contains_key(&key) {
                        // Object keys can contain sensitive metadata; keep the error redacted.
                        return Err(serde::de::Error::custom("duplicate JSON member"));
                    }
                    let StrictJson(value) = object.next_value()?;
                    fields.insert(key, value);
                }
                Ok(StrictJson(Value::Object(fields)))
            }
        }

        deserializer.deserialize_any(StrictVisitor)
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, reason = "bounded CSL regression fixtures")]
mod tests {
    use super::*;

    #[test]
    fn input_order_and_object_order_do_not_change_revision() -> Result<(), CslCorpusError> {
        let first = r#"[{"id":"z","type":"report","custom":{"b":2,"a":1}},{"type":"article-journal","id":"a","title":"Study"}]"#;
        let second = r#"[{"title":"Study","id":"a","type":"article-journal"},{"custom":{"a":1,"b":2},"type":"report","id":"z"}]"#;
        let a = canonical_csl_bibliography(first)?;
        let b = canonical_csl_bibliography(second)?;
        assert_eq!(a, b);
        assert_eq!(a.references[0]["id"], "a");
        Ok(())
    }

    #[test]
    fn bibliographic_change_creates_new_revision() -> Result<(), CslCorpusError> {
        let a = canonical_csl_bibliography(r#"[{"id":"a","type":"report","title":"Before"}]"#)?;
        let b = canonical_csl_bibliography(r#"[{"id":"a","type":"report","title":"After"}]"#)?;
        assert_ne!(a.revision, b.revision);
        Ok(())
    }

    #[test]
    fn rejects_missing_blank_duplicate_and_non_object_ids() {
        assert!(matches!(
            canonical_csl_bibliography(r#"[{"type":"report"}]"#),
            Err(CslCorpusError::InvalidId(0))
        ));
        assert!(matches!(
            canonical_csl_bibliography(r#"[{"id":" ","type":"report"}]"#),
            Err(CslCorpusError::InvalidId(0))
        ));
        assert!(matches!(
            canonical_csl_bibliography(
                r#"[{"id":"a","type":"report"},{"id":"a","type":"report"}]"#
            ),
            Err(CslCorpusError::DuplicateId(_))
        ));
        assert!(matches!(
            canonical_csl_bibliography("[null]"),
            Err(CslCorpusError::NotObject(0))
        ));
        assert!(matches!(
            canonical_csl_bibliography("{}"),
            Err(CslCorpusError::NotArray)
        ));
    }

    #[test]
    fn requires_type_and_preserves_source_fields() -> Result<(), CslCorpusError> {
        assert!(matches!(
            canonical_csl_bibliography(r#"[{"id":"a"}]"#),
            Err(CslCorpusError::InvalidType(0))
        ));
        let a = canonical_csl_bibliography(
            r#"[{"id":"a","type":"article-journal","publisher":"Example","author":[{"given":"Jane","family":"Doe"}]}]"#,
        )?;
        assert_eq!(a.references[0]["publisher"], "Example");
        assert_eq!(a.references[0]["author"][0]["family"], "Doe");
        Ok(())
    }

    #[test]
    fn empty_bibliography_has_stable_revision() -> Result<(), CslCorpusError> {
        let a = canonical_csl_bibliography("[]")?;
        let b = canonical_csl_bibliography("[ ]")?;
        assert_eq!(a.revision, b.revision);
        Ok(())
    }

    fn unique_csl_items_strategy()
    -> impl proptest::strategy::Strategy<Value = Vec<(String, String)>> {
        use proptest::strategy::Strategy as _;

        proptest::collection::btree_map("[A-Za-z0-9_-]{1,12}", "[A-Za-z0-9 _-]{1,24}", 1..=6)
            .prop_map(|entries| entries.into_iter().collect())
    }

    proptest::proptest! {
        #[test]
        fn permutation_of_unique_items_preserves_bibliography(
            (original, shuffled) in {
                use proptest::strategy::Strategy as _;
                unique_csl_items_strategy().prop_flat_map(|items| {
                    let perm = proptest::strategy::Just(items.clone()).prop_shuffle();
                    (proptest::strategy::Just(items), perm)
                })
            }
        ) {
            let original_json = serde_json::to_string(
                &original
                    .into_iter()
                    .map(|(id, title)| serde_json::json!({ "id": id, "type": "report", "title": title }))
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let shuffled_json = serde_json::to_string(
                &shuffled
                    .into_iter()
                    .map(|(id, title)| serde_json::json!({ "title": title, "type": "report", "id": id }))
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;

            let a = canonical_csl_bibliography(&original_json)
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let b = canonical_csl_bibliography(&shuffled_json)
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            proptest::prop_assert_eq!(a, b);
        }

        #[test]
        fn title_edit_changes_bibliography_revision(
            items in unique_csl_items_strategy(),
            target in proptest::prelude::any::<proptest::sample::Index>(),
            suffix in "[A-Za-z0-9]{1,8}",
        ) {
            let idx = target.index(items.len());
            let before_json = serde_json::to_string(
                &items
                    .iter()
                    .map(|(id, title)| serde_json::json!({ "id": id, "type": "report", "title": title }))
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let mut edited = items;
            if let Some((_, title)) = edited.get_mut(idx) {
                title.push_str(&suffix);
            }
            let after_json = serde_json::to_string(
                &edited
                    .iter()
                    .map(|(id, title)| serde_json::json!({ "id": id, "type": "report", "title": title }))
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;

            let before = canonical_csl_bibliography(&before_json)
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            let after = canonical_csl_bibliography(&after_json)
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            proptest::prop_assert_ne!(before.revision, after.revision);
        }
    }
}
