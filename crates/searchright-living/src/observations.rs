//! Temporal source-observation ledger and wave delta tracking for living reviews.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{BibliographicRecord, ContractError, Validate};
use serde::{Deserialize, Serialize};

use crate::LivingError;

/// Classification of a temporal record observation across update waves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalObservationKind {
    /// Previously unseen record published after the prior indexed boundary.
    New,
    /// Previously observed record whose canonical content or lifecycle changed.
    Changed,
    /// Previously observed record explicitly retracted via a withdrawal tombstone.
    Withdrawn,
    /// Previously observed record updated under an authoritative correction notice.
    Corrected,
    /// Previously unseen record whose publication year precedes or matches prior coverage.
    DelayedIndex,
}

/// Lifecycle state of a tracked bibliographic record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordLifecycleState {
    /// Record is currently active in the corpus.
    Active,
    /// Record has been explicitly withdrawn while preserving observation history.
    Withdrawn,
}

/// Provider observation envelope submitted to a temporal wave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceObservationEnvelope {
    /// Unique identifier for this observation event.
    pub observation_id: String,
    /// Stable identifier of the observed bibliographic record.
    pub record_id: String,
    /// Source provider identifier.
    pub provider_id: String,
    /// Search or update run identifier.
    pub run_id: String,
    /// Execution attempt identifier within the run.
    pub attempt_id: String,
    /// RFC 3339 timestamp when the observation was recorded.
    pub observed_at: String,
    /// Publication year of the observed record when known.
    pub published_year: Option<u16>,
    /// Inclusive publication year covered by prior indexing before this wave.
    pub indexed_through_before: Option<u16>,
    /// Canonical bibliographic payload; absent only for explicit withdrawals.
    pub record: Option<BibliographicRecord>,
    /// Expected immediately preceding `observation_id` for the same `record_id`.
    pub prior_observation_id: Option<String>,
    /// Explanation required for authoritative corrections.
    pub correction_note: Option<String>,
    /// Whether this envelope is an explicit withdrawal tombstone.
    pub is_explicit_withdrawal: bool,
    /// Whether this envelope represents an authoritative provider correction.
    pub is_authoritative_correction: bool,
    /// Whether this envelope originated from a live source query rather than a replay/cache.
    pub is_live_observation: bool,
}

impl SourceObservationEnvelope {
    /// Validate structural and cross-field invariants on this observation envelope.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_non_blank_no_control(&self.observation_id, "observation_id")?;
        validate_non_blank_no_control(&self.record_id, "record_id")?;
        validate_non_blank_no_control(&self.provider_id, "provider_id")?;
        validate_non_blank_no_control(&self.run_id, "run_id")?;
        validate_non_blank_no_control(&self.attempt_id, "attempt_id")?;
        validate_non_blank_no_control(&self.observed_at, "observed_at")?;

        if let Some(prior_id) = self.prior_observation_id.as_deref() {
            validate_non_blank_no_control(prior_id, "prior_observation_id")?;
        }

        if self.is_explicit_withdrawal && self.is_authoritative_correction {
            return Err(LivingError::Contract(ContractError::Invariant(
                "observation cannot set both `is_explicit_withdrawal` and `is_authoritative_correction`"
                    .to_owned(),
            )));
        }

        if self.is_explicit_withdrawal {
            if self.record.is_some() {
                return Err(LivingError::Contract(ContractError::Invariant(
                    "explicit withdrawal observation must not include `record`".to_owned(),
                )));
            }
        } else {
            let Some(record) = self.record.as_ref() else {
                return Err(LivingError::Contract(ContractError::Invariant(
                    "non-withdrawal observation must include `record`".to_owned(),
                )));
            };
            if record.record_id != self.record_id {
                return Err(LivingError::Contract(ContractError::Invariant(format!(
                    "envelope `record_id` (`{}`) does not match `record.record_id` (`{}`)",
                    self.record_id, record.record_id
                ))));
            }
            record.validate()?;
        }

        if self.is_authoritative_correction {
            let Some(note) = self.correction_note.as_deref() else {
                return Err(LivingError::Contract(ContractError::Invariant(
                    "authoritative correction must include `correction_note`".to_owned(),
                )));
            };
            validate_non_blank_no_control(note, "correction_note")?;
        } else if let Some(note) = self.correction_note.as_deref() {
            validate_non_blank_no_control(note, "correction_note")?;
        }

        Ok(())
    }
}

/// Emitted delta describing a state-changing observation within a wave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalDeltaEntry {
    /// Monotonic wave index in which the delta occurred.
    pub wave_index: u32,
    /// Identifier of the observation that produced this delta.
    pub observation_id: String,
    /// Identifier of the affected bibliographic record.
    pub record_id: String,
    /// Temporal classification of the delta.
    pub kind: TemporalObservationKind,
    /// Preceding `observation_id` for the record when one existed.
    pub prior_observation_id: Option<String>,
    /// Preceding canonical record digest when one existed.
    pub prior_digest: Option<String>,
    /// Current canonical record digest when active.
    pub current_digest: Option<String>,
    /// Preserved live-source flag from the originating envelope.
    pub is_live_observation: bool,
    /// Human-auditable explanation of the transition.
    pub note: String,
}

/// Current tracked state and full non-destructive observation lineage for one record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedRecordState {
    /// Stable record identifier.
    pub record_id: String,
    /// Current lifecycle state.
    pub lifecycle: RecordLifecycleState,
    /// Most recent `observation_id` applied to this record.
    pub latest_observation_id: String,
    /// Canonical `BLAKE3` digest of the active record, or `None` when withdrawn.
    pub latest_digest: Option<String>,
    /// Ordered chronological wave-applied `observation_id`s, never erased.
    pub observation_history: Vec<String>,
    /// Most recent delta classification recorded for this record.
    pub last_kind: TemporalObservationKind,
}

/// Deterministic receipt produced by applying one temporal wave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalWaveReceipt {
    /// Monotonic wave index applied.
    pub wave_index: u32,
    /// Deltas emitted by this wave, sorted by `(record_id, observation_id)`.
    pub deltas: Vec<TemporalDeltaEntry>,
    /// Deterministic `BLAKE3` digest of the ledger's tracked record map after the wave.
    pub corpus_state_digest: String,
}

/// Append-only, order-independent ledger of temporal record observations across waves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalWaveLedger {
    records: BTreeMap<String, TrackedRecordState>,
    seen_observations: BTreeSet<String>,
    deltas: Vec<TemporalDeltaEntry>,
    last_wave_index: Option<u32>,
}

impl TemporalWaveLedger {
    /// Create an empty temporal wave ledger.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            records: BTreeMap::new(),
            seen_observations: BTreeSet::new(),
            deltas: Vec::new(),
            last_wave_index: None,
        }
    }

    /// Tracked state keyed by `record_id`.
    #[must_use]
    pub const fn records(&self) -> &BTreeMap<String, TrackedRecordState> {
        &self.records
    }

    /// Set of all accepted `observation_id` values across applied waves.
    #[must_use]
    pub const fn seen_observations(&self) -> &BTreeSet<String> {
        &self.seen_observations
    }

    /// Chronological sequence of all emitted temporal deltas.
    #[must_use]
    pub const fn deltas(&self) -> &[TemporalDeltaEntry] {
        self.deltas.as_slice()
    }

    /// Highest applied `wave_index`, or `None` if no wave has been applied.
    #[must_use]
    pub const fn last_wave_index(&self) -> Option<u32> {
        self.last_wave_index
    }

    /// Atomically validate and apply one wave of observation envelopes.
    ///
    /// On any validation or invariant failure, the ledger remains unchanged.
    pub fn apply_wave(
        &mut self,
        wave_index: u32,
        envelopes: &[SourceObservationEnvelope],
    ) -> Result<TemporalWaveReceipt, LivingError> {
        let mut candidate = self.clone();
        let receipt = candidate.apply_wave_inner(wave_index, envelopes)?;
        *self = candidate;
        Ok(receipt)
    }

    /// Compute the deterministic `BLAKE3` digest over the sorted `records` map.
    pub fn corpus_state_digest(&self) -> Result<String, LivingError> {
        let bytes = serde_json::to_vec(&self.records)?;
        Ok(format!("blake3:{}", blake3::hash(&bytes).to_hex()))
    }

    fn apply_wave_inner(
        &mut self,
        wave_index: u32,
        envelopes: &[SourceObservationEnvelope],
    ) -> Result<TemporalWaveReceipt, LivingError> {
        if let Some(last) = self.last_wave_index
            && wave_index <= last
        {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "wave_index {wave_index} must be strictly greater than last_wave_index {last}"
            ))));
        }

        let mut wave_observation_ids = BTreeSet::new();
        let mut wave_record_ids = BTreeSet::new();
        for env in envelopes {
            env.validate()?;
            if self.seen_observations.contains(&env.observation_id)
                || !wave_observation_ids.insert(env.observation_id.as_str())
            {
                return Err(LivingError::Contract(ContractError::Invariant(format!(
                    "duplicate observation_id `{}`",
                    env.observation_id
                ))));
            }
            if !wave_record_ids.insert(env.record_id.as_str()) {
                return Err(LivingError::Contract(ContractError::Invariant(format!(
                    "multiple observations for record_id `{}` in wave {wave_index}",
                    env.record_id
                ))));
            }
        }

        let mut sorted: Vec<&SourceObservationEnvelope> = envelopes.iter().collect();
        sorted.sort_by(|left, right| {
            left.record_id
                .cmp(&right.record_id)
                .then_with(|| left.observation_id.cmp(&right.observation_id))
        });

        let mut wave_deltas = Vec::new();

        for env in sorted {
            if env.is_explicit_withdrawal {
                let Some(prior) = self.records.get_mut(&env.record_id) else {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "cannot withdraw unknown record `{}`",
                        env.record_id
                    ))));
                };
                if let Some(expected_prior) = env.prior_observation_id.as_deref()
                    && expected_prior != prior.latest_observation_id
                {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "observation `{}` specifies prior_observation_id `{expected_prior}`, expected `{}`",
                        env.observation_id, prior.latest_observation_id
                    ))));
                }

                let prior_observation_id = prior.latest_observation_id.clone();
                let prior_digest = prior.latest_digest.take();
                prior.lifecycle = RecordLifecycleState::Withdrawn;
                prior.latest_observation_id.clone_from(&env.observation_id);
                prior.observation_history.push(env.observation_id.clone());
                prior.last_kind = TemporalObservationKind::Withdrawn;

                wave_deltas.push(TemporalDeltaEntry {
                    wave_index,
                    observation_id: env.observation_id.clone(),
                    record_id: env.record_id.clone(),
                    kind: TemporalObservationKind::Withdrawn,
                    prior_observation_id: Some(prior_observation_id),
                    prior_digest,
                    current_digest: None,
                    is_live_observation: env.is_live_observation,
                    note: format!(
                        "explicit withdrawal observed from provider `{}`",
                        env.provider_id
                    ),
                });
            } else {
                let Some(record) = env.record.as_ref() else {
                    return Err(LivingError::Contract(ContractError::Invariant(
                        "non-withdrawal observation must include `record`".to_owned(),
                    )));
                };
                let digest = crate::record_digest(record)?;

                if let Some(prior) = self.records.get_mut(&env.record_id) {
                    if let Some(expected_prior) = env.prior_observation_id.as_deref()
                        && expected_prior != prior.latest_observation_id
                    {
                        return Err(LivingError::Contract(ContractError::Invariant(format!(
                            "observation `{}` specifies prior_observation_id `{expected_prior}`, expected `{}`",
                            env.observation_id, prior.latest_observation_id
                        ))));
                    }

                    if env.is_authoritative_correction {
                        let prior_observation_id = prior.latest_observation_id.clone();
                        let prior_digest = prior.latest_digest.clone();
                        let note = match env.correction_note.as_deref() {
                            Some(note) => note.to_owned(),
                            None => "authoritative correction".to_owned(),
                        };

                        prior.lifecycle = RecordLifecycleState::Active;
                        prior.latest_observation_id.clone_from(&env.observation_id);
                        prior.latest_digest = Some(digest.clone());
                        prior.observation_history.push(env.observation_id.clone());
                        prior.last_kind = TemporalObservationKind::Corrected;

                        wave_deltas.push(TemporalDeltaEntry {
                            wave_index,
                            observation_id: env.observation_id.clone(),
                            record_id: env.record_id.clone(),
                            kind: TemporalObservationKind::Corrected,
                            prior_observation_id: Some(prior_observation_id),
                            prior_digest,
                            current_digest: Some(digest),
                            is_live_observation: env.is_live_observation,
                            note,
                        });
                    } else if prior.lifecycle == RecordLifecycleState::Withdrawn
                        || prior.latest_digest.as_deref() != Some(digest.as_str())
                    {
                        let prior_observation_id = prior.latest_observation_id.clone();
                        let prior_digest = prior.latest_digest.clone();
                        let was_withdrawn = prior.lifecycle == RecordLifecycleState::Withdrawn;

                        prior.lifecycle = RecordLifecycleState::Active;
                        prior.latest_observation_id.clone_from(&env.observation_id);
                        prior.latest_digest = Some(digest.clone());
                        prior.observation_history.push(env.observation_id.clone());
                        prior.last_kind = TemporalObservationKind::Changed;

                        let note = if was_withdrawn {
                            format!(
                                "withdrawn record re-observed as active from provider `{}`",
                                env.provider_id
                            )
                        } else {
                            format!(
                                "canonical record digest changed for provider `{}`",
                                env.provider_id
                            )
                        };

                        wave_deltas.push(TemporalDeltaEntry {
                            wave_index,
                            observation_id: env.observation_id.clone(),
                            record_id: env.record_id.clone(),
                            kind: TemporalObservationKind::Changed,
                            prior_observation_id: Some(prior_observation_id),
                            prior_digest,
                            current_digest: Some(digest),
                            is_live_observation: env.is_live_observation,
                            note,
                        });
                    } else {
                        prior.latest_observation_id.clone_from(&env.observation_id);
                        prior.observation_history.push(env.observation_id.clone());
                    }
                } else {
                    if let Some(expected_prior) = env.prior_observation_id.as_deref() {
                        return Err(LivingError::Contract(ContractError::Invariant(format!(
                            "unseen record `{}` observation `{}` cannot reference prior_observation_id `{expected_prior}`",
                            env.record_id, env.observation_id
                        ))));
                    }

                    let kind = if let (Some(pub_yr), Some(covered_yr)) =
                        (env.published_year, env.indexed_through_before)
                        && pub_yr <= covered_yr
                    {
                        TemporalObservationKind::DelayedIndex
                    } else {
                        TemporalObservationKind::New
                    };

                    self.records.insert(
                        env.record_id.clone(),
                        TrackedRecordState {
                            record_id: env.record_id.clone(),
                            lifecycle: RecordLifecycleState::Active,
                            latest_observation_id: env.observation_id.clone(),
                            latest_digest: Some(digest.clone()),
                            observation_history: vec![env.observation_id.clone()],
                            last_kind: kind,
                        },
                    );

                    let note = match kind {
                        TemporalObservationKind::DelayedIndex => format!(
                            "delayed-index record observed from provider `{}`",
                            env.provider_id
                        ),
                        _ => format!("new record observed from provider `{}`", env.provider_id),
                    };

                    wave_deltas.push(TemporalDeltaEntry {
                        wave_index,
                        observation_id: env.observation_id.clone(),
                        record_id: env.record_id.clone(),
                        kind,
                        prior_observation_id: None,
                        prior_digest: None,
                        current_digest: Some(digest),
                        is_live_observation: env.is_live_observation,
                        note,
                    });
                }
            }

            self.seen_observations.insert(env.observation_id.clone());
        }

        wave_deltas.sort_by(|left, right| {
            left.record_id
                .cmp(&right.record_id)
                .then_with(|| left.observation_id.cmp(&right.observation_id))
        });

        self.deltas.extend(wave_deltas.iter().cloned());
        self.last_wave_index = Some(wave_index);
        let corpus_state_digest = self.corpus_state_digest()?;

        Ok(TemporalWaveReceipt {
            wave_index,
            deltas: wave_deltas,
            corpus_state_digest,
        })
    }
}

fn validate_non_blank_no_control(value: &str, field: &str) -> Result<(), LivingError> {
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
