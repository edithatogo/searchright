//! Order-independent wave replay and equivalence verification for living reviews.

use std::collections::BTreeSet;

use searchright_contracts::ContractError;
use serde::{Deserialize, Serialize};

use crate::LivingError;
use crate::observations::{SourceObservationEnvelope, TemporalWaveLedger};

const ORDERING_RULE: &str = "Waves applied in strictly ascending wave_index; intra-wave envelopes sorted by (record_id, observation_id).";

/// Ordered input bundle representing one observation wave for deterministic replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayWaveInput {
    /// Monotonic index of this observation wave.
    pub wave_index: u32,
    /// Observation envelopes submitted in this wave (arbitrary initial order).
    pub envelopes: Vec<SourceObservationEnvelope>,
}

/// Verification report comparing incremental wave application against cold full replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayEquivalenceReport {
    /// Number of waves replayed from scratch.
    pub waves_replayed: usize,
    /// Canonical `BLAKE3` corpus-state digest of the incremental ledger.
    pub incremental_digest: String,
    /// Canonical `BLAKE3` corpus-state digest of the cold full-replay ledger.
    pub full_replay_digest: String,
    /// Whether the incremental ledger matched cold full replay across all verified fields.
    pub equivalent: bool,
    /// Canonical ordering rule enforced during wave replay.
    pub ordering_rule: String,
}

/// Return a canonically sorted clone of `envelopes` ordered by `(record_id, observation_id)`.
#[must_use]
pub fn canonical_wave_sort(
    envelopes: &[SourceObservationEnvelope],
) -> Vec<SourceObservationEnvelope> {
    let mut sorted = envelopes.to_vec();
    sorted.sort_by(|left, right| {
        left.record_id
            .cmp(&right.record_id)
            .then_with(|| left.observation_id.cmp(&right.observation_id))
    });
    sorted
}

/// Replay `waves` from a fresh [`TemporalWaveLedger`] in strictly ascending `wave_index` order.
///
/// Rejects duplicate `wave_index` values fail-closed and applies
/// [`canonical_wave_sort`] to every wave's observation envelopes prior to ledger ingestion.
pub fn replay_waves_from_scratch(
    waves: &[ReplayWaveInput],
) -> Result<TemporalWaveLedger, LivingError> {
    let mut seen_waves = BTreeSet::new();
    let mut ordered: Vec<&ReplayWaveInput> = Vec::with_capacity(waves.len());
    for wave in waves {
        if !seen_waves.insert(wave.wave_index) {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "duplicate wave_index {} in replay input",
                wave.wave_index
            ))));
        }
        ordered.push(wave);
    }
    ordered.sort_by_key(|wave| wave.wave_index);

    let mut ledger = TemporalWaveLedger::new();
    for wave in ordered {
        let sorted_envelopes = canonical_wave_sort(&wave.envelopes);
        ledger.apply_wave(wave.wave_index, &sorted_envelopes)?;
    }
    Ok(ledger)
}

/// Verify that an incremental [`TemporalWaveLedger`] matches a cold full replay of `waves`.
///
/// Compares `corpus_state_digest`, `records`, `deltas`, and `seen_observations` against
/// [`replay_waves_from_scratch`]. Fails closed with [`LivingError::Contract`]
/// (`ContractError::Invariant`) if replay fails or any verified ledger state diverges.
pub fn verify_incremental_matches_full_replay(
    incremental: &TemporalWaveLedger,
    waves: &[ReplayWaveInput],
) -> Result<ReplayEquivalenceReport, LivingError> {
    let full_replay = replay_waves_from_scratch(waves)?;
    let incremental_digest = incremental.corpus_state_digest()?;
    let full_replay_digest = full_replay.corpus_state_digest()?;

    if incremental_digest != full_replay_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "incremental corpus_state_digest `{incremental_digest}` diverged from cold full replay `{full_replay_digest}`"
        ))));
    }
    if incremental.records() != full_replay.records() {
        return Err(LivingError::Contract(ContractError::Invariant(
            "incremental tracked records diverged from cold full replay".to_owned(),
        )));
    }
    if incremental.deltas() != full_replay.deltas() {
        return Err(LivingError::Contract(ContractError::Invariant(
            "incremental delta log diverged from cold full replay".to_owned(),
        )));
    }
    if incremental.seen_observations() != full_replay.seen_observations() {
        return Err(LivingError::Contract(ContractError::Invariant(
            "incremental seen_observations diverged from cold full replay".to_owned(),
        )));
    }

    Ok(ReplayEquivalenceReport {
        waves_replayed: waves.len(),
        incremental_digest,
        full_replay_digest,
        equivalent: true,
        ordering_rule: ORDERING_RULE.to_owned(),
    })
}
