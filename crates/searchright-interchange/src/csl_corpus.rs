//! Stable CSL-JSON bibliography identity with explicit, non-lossy admission rules.
//!
//! This is a Searchright-scoped content identity, not RFC 8785/JCS and not a
//! digest of source observations, rights or provenance sidecars. Those have
//! separate immutable revisions in the search-run evidence manifest.
//! Numeric values must be exact signed/unsigned 64-bit integer tokens. Fractional,
//! exponent, negative-zero and out-of-range numeric tokens are refused instead
//! of being rounded before hashing. Bibliographic string values are preserved.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// A canonically ordered CSL-JSON bibliography and its BLAKE3 content revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CslBibliography {
    /// Items sorted by stable CSL reference id, with recursive object-key ordering.
    pub references: Vec<Value>,
    /// Searchright bibliography revision, prefixed to distinguish its hash domain.
    pub revision: String,
}

/// Failure to construct an unambiguous canonical bibliography.
#[derive(Debug, thiserror::Error)]
pub enum CslCorpusError {
    /// Malformed JSON or input outside the unambiguous identity profile.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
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
}
