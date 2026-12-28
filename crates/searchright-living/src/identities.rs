//! Canonical living-review identity separation and conflict-free registration.

use std::collections::BTreeMap;

use searchright_contracts::ContractError;
use serde::{Deserialize, Serialize};

use crate::LivingError;

const IDENTITY_TUPLE_DIGEST_DOMAIN: &[u8] = b"searchright/living-identity-tuple/v1";

/// Identifier of a logical bibliographic corpus tracked across living-review updates.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LogicalCorpusId(
    /// Raw logical corpus identifier string.
    pub String,
);

impl LogicalCorpusId {
    /// Return the underlying logical corpus identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the logical corpus identifier is non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("corpus_id", self.as_str())
    }
}

/// Content-addressed revision identifier (`blake3:` or `sha256:` prefixed lowercase hex digest).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ContentRevisionId(
    /// Raw content-addressed revision identifier string.
    pub String,
);

impl ContentRevisionId {
    /// Return the underlying content revision identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the content revision matches `blake3:<64 lowercase hex>` or `sha256:<64 lowercase hex>`.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("content_revision", self.as_str())?;
        let digest = self
            .0
            .strip_prefix("blake3:")
            .or_else(|| self.0.strip_prefix("sha256:"))
            .ok_or_else(|| {
                LivingError::Contract(ContractError::Invariant(
                    "`content_revision` must start with `blake3:` or `sha256:`".to_owned(),
                ))
            })?;
        if !is_lowercase_hex_64(digest) {
            return Err(LivingError::Contract(ContractError::Invariant(
                "`content_revision` digest must be 64 lowercase hexadecimal characters".to_owned(),
            )));
        }
        Ok(())
    }
}

/// Identifier of one concrete source observation event.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SourceObservationId(
    /// Raw source observation identifier string.
    pub String,
);

impl SourceObservationId {
    /// Return the underlying source observation identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the source observation identifier is non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("observation_id", self.as_str())
    }
}

/// Identifier of a logical living-review execution run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExecutionRunId(
    /// Raw execution run identifier string.
    pub String,
);

impl ExecutionRunId {
    /// Return the underlying execution run identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the execution run identifier is non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("run_id", self.as_str())
    }
}

/// Identifier of a concrete execution attempt within a living-review run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExecutionAttemptId(
    /// Raw execution attempt identifier string.
    pub String,
);

impl ExecutionAttemptId {
    /// Return the underlying execution attempt identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the execution attempt identifier is non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("attempt_id", self.as_str())
    }
}

/// Identifier of the configuration profile governing an execution attempt.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConfigurationProfileId(
    /// Raw configuration profile identifier string.
    pub String,
);

impl ConfigurationProfileId {
    /// Return the underlying configuration profile identifier slice.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Validate that the configuration profile identifier is non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control("profile_id", self.as_str())
    }
}

/// Complete, non-conflated identity tuple for a living-review source observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingIdentityTuple {
    /// Logical corpus tracked across update cycles.
    pub corpus_id: LogicalCorpusId,
    /// Immutable content-addressed revision observed for this attempt slot.
    pub content_revision: ContentRevisionId,
    /// Unique identifier for this concrete observation record.
    pub observation_id: SourceObservationId,
    /// Logical living-review execution run identifier.
    pub run_id: ExecutionRunId,
    /// Concrete attempt identifier within the execution run.
    pub attempt_id: ExecutionAttemptId,
    /// Configuration profile identifier under which the observation was captured.
    pub profile_id: ConfigurationProfileId,
    /// Whether this observation came from a live source query (`true`) or cached replay (`false`).
    pub is_live_observation: bool,
}

impl LivingIdentityTuple {
    /// Validate all six identity dimensions and enforce pairwise distinct raw values.
    pub fn validate(&self) -> Result<(), LivingError> {
        self.corpus_id.validate()?;
        self.content_revision.validate()?;
        self.observation_id.validate()?;
        self.run_id.validate()?;
        self.attempt_id.validate()?;
        self.profile_id.validate()?;

        let dimensions = [
            ("corpus_id", self.corpus_id.as_str()),
            ("content_revision", self.content_revision.as_str()),
            ("observation_id", self.observation_id.as_str()),
            ("run_id", self.run_id.as_str()),
            ("attempt_id", self.attempt_id.as_str()),
            ("profile_id", self.profile_id.as_str()),
        ];
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for (label, value) in dimensions {
            if let Some(existing_label) = seen.insert(value, label) {
                return Err(LivingError::Contract(ContractError::Invariant(format!(
                    "identity dimensions `{existing_label}` and `{label}` must be distinct, found shared value `{value}`"
                ))));
            }
        }
        Ok(())
    }

    /// Compute the deterministic `blake3:` digest over canonical length-prefixed domain-separated bytes.
    pub fn canonical_digest(&self) -> Result<String, LivingError> {
        self.validate()?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(IDENTITY_TUPLE_DIGEST_DOMAIN);
        update_length_prefixed(
            &mut hasher,
            b"corpus_id",
            self.corpus_id.as_str().as_bytes(),
        )?;
        update_length_prefixed(
            &mut hasher,
            b"content_revision",
            self.content_revision.as_str().as_bytes(),
        )?;
        update_length_prefixed(
            &mut hasher,
            b"observation_id",
            self.observation_id.as_str().as_bytes(),
        )?;
        update_length_prefixed(&mut hasher, b"run_id", self.run_id.as_str().as_bytes())?;
        update_length_prefixed(
            &mut hasher,
            b"attempt_id",
            self.attempt_id.as_str().as_bytes(),
        )?;
        update_length_prefixed(
            &mut hasher,
            b"profile_id",
            self.profile_id.as_str().as_bytes(),
        )?;
        hasher.update(&[u8::from(self.is_live_observation)]);
        let digest = hasher.finalize().to_hex();
        Ok(format!("blake3:{digest}"))
    }
}

/// Fail-closed registry enforcing immutable observation bindings and attempt-slot revisions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingIdentityRegistry {
    by_observation: BTreeMap<SourceObservationId, LivingIdentityTuple>,
    #[serde(with = "attempt_slot_map_serde")]
    by_attempt_slot:
        BTreeMap<(LogicalCorpusId, ExecutionRunId, ExecutionAttemptId), ContentRevisionId>,
}

impl LivingIdentityRegistry {
    /// Construct an empty living-identity registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            by_observation: BTreeMap::new(),
            by_attempt_slot: BTreeMap::new(),
        }
    }

    /// Register an identity tuple, allowing exact idempotent replay and rejecting any conflicting rebind.
    pub fn register(&mut self, tuple: LivingIdentityTuple) -> Result<(), LivingError> {
        tuple.validate()?;

        if let Some(existing) = self.by_observation.get(&tuple.observation_id) {
            if existing == &tuple {
                return Ok(());
            }
            let obs_id = tuple.observation_id.as_str();
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "source observation `{obs_id}` is already registered with a different identity tuple"
            ))));
        }

        let slot = (
            tuple.corpus_id.clone(),
            tuple.run_id.clone(),
            tuple.attempt_id.clone(),
        );
        if let Some(existing_revision) = self.by_attempt_slot.get(&slot)
            && existing_revision != &tuple.content_revision
        {
            let corpus = tuple.corpus_id.as_str();
            let run = tuple.run_id.as_str();
            let attempt = tuple.attempt_id.as_str();
            let existing_rev = existing_revision.as_str();
            let incoming_rev = tuple.content_revision.as_str();
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "attempt slot (`{corpus}`, `{run}`, `{attempt}`) is already bound to content revision `{existing_rev}` and cannot be rebound to `{incoming_rev}`"
            ))));
        }

        self.by_attempt_slot
            .entry(slot)
            .or_insert_with(|| tuple.content_revision.clone());
        self.by_observation
            .insert(tuple.observation_id.clone(), tuple);
        Ok(())
    }

    /// Look up a registered identity tuple by its [`SourceObservationId`].
    #[must_use]
    pub fn get_observation(
        &self,
        observation_id: &SourceObservationId,
    ) -> Option<&LivingIdentityTuple> {
        self.by_observation.get(observation_id)
    }

    /// Return the number of registered observations.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_observation.len()
    }

    /// Return `true` if no observations have been registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_observation.is_empty()
    }
}

fn validate_non_blank_no_control(field: &str, value: &str) -> Result<(), LivingError> {
    if value.trim().is_empty() {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "`{field}` must not be blank"
        ))));
    }
    if value.chars().any(char::is_control) {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "`{field}` must not contain control characters"
        ))));
    }
    Ok(())
}

fn is_lowercase_hex_64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn update_length_prefixed(
    hasher: &mut blake3::Hasher,
    field: &[u8],
    value: &[u8],
) -> Result<(), LivingError> {
    let field_len = u64::try_from(field.len()).map_err(|_| {
        LivingError::Contract(ContractError::Invariant(
            "identity field label exceeds u64 length".to_owned(),
        ))
    })?;
    let value_len = u64::try_from(value.len()).map_err(|_| {
        LivingError::Contract(ContractError::Invariant(
            "identity field value exceeds u64 length".to_owned(),
        ))
    })?;
    hasher.update(&field_len.to_le_bytes());
    hasher.update(field);
    hasher.update(&value_len.to_le_bytes());
    hasher.update(value);
    Ok(())
}

mod attempt_slot_map_serde {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{ContentRevisionId, ExecutionAttemptId, ExecutionRunId, LogicalCorpusId};

    type SlotKey = (LogicalCorpusId, ExecutionRunId, ExecutionAttemptId);

    pub(super) fn serialize<S>(
        map: &BTreeMap<SlotKey, ContentRevisionId>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<(&SlotKey, &ContentRevisionId)> = map.iter().collect();
        entries.serialize(serializer)
    }

    pub(super) fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<SlotKey, ContentRevisionId>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<(SlotKey, ContentRevisionId)>::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        for (slot, revision) in entries {
            if map.insert(slot, revision).is_some() {
                return Err(serde::de::Error::custom(
                    "duplicate attempt slot entry in serialized LivingIdentityRegistry",
                ));
            }
        }
        Ok(map)
    }
}
