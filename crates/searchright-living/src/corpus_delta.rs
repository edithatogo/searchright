//! Deterministic full and delta corpus snapshots with typed change notices
//! for living-review replay parity.

use std::collections::BTreeMap;

use searchright_contracts::ContractError;
use serde::{Deserialize, Serialize};

use crate::LivingError;

/// Contract version for deterministic full and delta corpus stream artefacts.
pub const CORPUS_STREAM_CONTRACT_VERSION: &str = "1.0.0";

const ITEM_DIGEST_DOMAIN: &[u8] = b"searchright/corpus-item/v1\n";
const SNAPSHOT_DIGEST_DOMAIN: &[u8] = b"searchright/corpus-snapshot/v1\n";
const DELTA_DIGEST_DOMAIN: &[u8] = b"searchright/corpus-delta/v1\n";

/// Typed mutation operation emitted in a [`VersionedCorpusDelta`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorpusChangeOp {
    /// Insert a new corpus item or replace an existing item with a clean active snapshot.
    Upsert,
    /// Apply an authoritative metadata or payload correction to an existing item.
    Correct,
    /// Non-destructively mark an existing item as retracted while preserving its payload.
    Retract,
    /// Remove an existing item from the active corpus snapshot.
    Delete,
}

/// Canonical snapshot of a single corpus item keyed by `csl_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusItemSnapshot {
    /// Stable CSL identifier of the corpus item.
    pub csl_id: String,
    /// Canonically key-sorted JSON payload of the corpus item.
    pub payload: serde_json::Value,
    /// Domain-separated `BLAKE3` digest (`blake3:<hex64>`) of the canonical `payload`.
    pub content_digest: String,
    /// Whether this item has been retracted non-destructively.
    pub retracted: bool,
    /// Human-auditable reason recorded when the item is retracted.
    pub retraction_reason: Option<String>,
    /// Human-auditable note recorded when the item has been corrected.
    pub correction_note: Option<String>,
}

impl CorpusItemSnapshot {
    /// Construct a new active [`CorpusItemSnapshot`] with canonicalized payload and `BLAKE3` digest.
    ///
    /// Rejects blank or control-character `csl_id` values fail-closed.
    pub fn new(
        csl_id: impl Into<String>,
        mut payload: serde_json::Value,
    ) -> Result<Self, LivingError> {
        let identifier = csl_id.into();
        validate_non_blank_no_control("csl_id", &identifier)?;
        sort_json_value(&mut payload);
        let content_digest = compute_item_content_digest(&payload)?;
        Ok(Self {
            csl_id: identifier,
            payload,
            content_digest,
            retracted: false,
            retraction_reason: None,
            correction_note: None,
        })
    }
}

/// Sequenced, typed change notice describing one item transition between epochs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusChangeNotice {
    /// Contiguous `1`-based sequence number within the enclosing [`VersionedCorpusDelta`].
    pub sequence: u64,
    /// Change operation performed on `csl_id`.
    pub op: CorpusChangeOp,
    /// Target CSL item identifier.
    pub csl_id: String,
    /// Expected item `content_digest` before this notice, or `None` when inserting a new item.
    pub prior_digest: Option<String>,
    /// Resulting item `content_digest` after this notice (`Some` for `Upsert`/`Correct`).
    pub after_digest: Option<String>,
    /// Canonical or raw JSON payload (`Some` for `Upsert`/`Correct`, `None` for `Retract`/`Delete`).
    pub payload: Option<serde_json::Value>,
    /// Non-blank human-auditable rationale for this change notice.
    pub reason: String,
    /// Non-blank identifier of the originating source observation event.
    pub source_observation_id: String,
}

/// Immutable full snapshot of a corpus at a specific epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionedCorpusSnapshot {
    /// Semantic version of the corpus stream contract (`MAJOR.MINOR.PATCH`).
    pub contract_version: String,
    /// Stable identifier of the logical corpus.
    pub corpus_id: String,
    /// Monotonic epoch index of this snapshot.
    pub epoch: u64,
    /// Canonically ordered map of corpus items keyed by `csl_id`.
    pub items: BTreeMap<String, CorpusItemSnapshot>,
    /// Domain-separated `BLAKE3` digest (`blake3:<hex64>`) over the snapshot contents.
    pub snapshot_digest: String,
}

/// Immutable single-epoch delta transitioning a corpus from `base_epoch` to `target_epoch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionedCorpusDelta {
    /// Semantic version of the corpus stream contract (`MAJOR.MINOR.PATCH`).
    pub contract_version: String,
    /// Stable identifier of the logical corpus.
    pub corpus_id: String,
    /// Epoch index of the expected base snapshot.
    pub base_epoch: u64,
    /// Epoch index of the resulting target snapshot (`base_epoch + 1`).
    pub target_epoch: u64,
    /// Expected `snapshot_digest` of the base snapshot.
    pub base_snapshot_digest: String,
    /// Expected `snapshot_digest` of the target snapshot after applying `notices`.
    pub target_snapshot_digest: String,
    /// Contiguously sequenced (`1..=notices.len()`) typed change notices.
    pub notices: Vec<CorpusChangeNotice>,
    /// Domain-separated `BLAKE3` digest (`blake3:<hex64>`) over all other delta fields.
    pub delta_digest: String,
}

#[derive(Serialize)]
struct SnapshotDigestInput<'a> {
    contract_version: &'a str,
    corpus_id: &'a str,
    epoch: u64,
    items: &'a BTreeMap<String, CorpusItemSnapshot>,
}

#[derive(Serialize)]
struct DeltaDigestInput<'a> {
    contract_version: &'a str,
    corpus_id: &'a str,
    base_epoch: u64,
    target_epoch: u64,
    base_snapshot_digest: &'a str,
    target_snapshot_digest: &'a str,
    notices: &'a [CorpusChangeNotice],
}

/// Build and seal a deterministic [`VersionedCorpusSnapshot`] from a slice of items.
///
/// Validates `corpus_id`, rejects blank or duplicate `csl_id` entries, canonicalizes
/// every item's JSON payload, verifies each item's `content_digest`, ensures retraction
/// and correction metadata are non-blank when present, and computes the domain-separated
/// `snapshot_digest`.
pub fn build_full_corpus_snapshot(
    corpus_id: &str,
    epoch: u64,
    items: &[CorpusItemSnapshot],
) -> Result<VersionedCorpusSnapshot, LivingError> {
    validate_non_blank_no_control("corpus_id", corpus_id)?;

    let mut item_map = BTreeMap::new();
    for item in items {
        let canonical_item = canonicalize_and_validate_item(item)?;
        if item_map
            .insert(canonical_item.csl_id.clone(), canonical_item)
            .is_some()
        {
            return Err(LivingError::DuplicateRecord(item.csl_id.clone()));
        }
    }

    let contract_version = CORPUS_STREAM_CONTRACT_VERSION.to_owned();
    let snapshot_digest = compute_snapshot_digest(&contract_version, corpus_id, epoch, &item_map)?;

    Ok(VersionedCorpusSnapshot {
        contract_version,
        corpus_id: corpus_id.to_owned(),
        epoch,
        items: item_map,
        snapshot_digest,
    })
}

/// Emit and seal a [`VersionedCorpusDelta`] bridging `base` to `target` via `notices`.
///
/// Validates both snapshots, enforces `SemVer` compatibility, identical `corpus_id`,
/// `target.epoch == base.epoch + 1`, and contiguous `1..=notices.len()` sequence numbers,
/// then applies `notices` to a clone of `base` using the same transition semantics as
/// [`apply_corpus_delta`] and verifies exact item and `snapshot_digest` equivalence with `target`.
pub fn emit_corpus_delta(
    base: &VersionedCorpusSnapshot,
    target: &VersionedCorpusSnapshot,
    notices: Vec<CorpusChangeNotice>,
) -> Result<VersionedCorpusDelta, LivingError> {
    let mut working_items = validate_snapshot(base)?;
    let canonical_target_items = validate_snapshot(target)?;

    check_semver_compatible(&base.contract_version, &target.contract_version)?;

    if base.corpus_id != target.corpus_id {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "corpus_id mismatch between base (`{}`) and target (`{}`)",
            base.corpus_id, target.corpus_id
        ))));
    }

    let expected_target_epoch = base.epoch.checked_add(1).ok_or_else(|| {
        LivingError::Contract(ContractError::Invariant(
            "base epoch overflowed u64 when computing target epoch".to_owned(),
        ))
    })?;
    if target.epoch != expected_target_epoch {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "target epoch {} must equal base epoch + 1 ({expected_target_epoch})",
            target.epoch
        ))));
    }

    apply_notices_to_items(&mut working_items, &notices)?;

    if working_items != canonical_target_items {
        return Err(LivingError::Contract(ContractError::Invariant(
            "applying notices to base snapshot did not produce target items".to_owned(),
        )));
    }

    let resulting_target_digest = compute_snapshot_digest(
        &target.contract_version,
        &target.corpus_id,
        target.epoch,
        &working_items,
    )?;
    if resulting_target_digest != target.snapshot_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "resulting snapshot_digest `{resulting_target_digest}` does not match target `{}`",
            target.snapshot_digest
        ))));
    }

    let contract_version = CORPUS_STREAM_CONTRACT_VERSION.to_owned();
    let delta_digest = compute_delta_digest(
        &contract_version,
        &base.corpus_id,
        base.epoch,
        target.epoch,
        &base.snapshot_digest,
        &target.snapshot_digest,
        &notices,
    )?;

    Ok(VersionedCorpusDelta {
        contract_version,
        corpus_id: base.corpus_id.clone(),
        base_epoch: base.epoch,
        target_epoch: target.epoch,
        base_snapshot_digest: base.snapshot_digest.clone(),
        target_snapshot_digest: target.snapshot_digest.clone(),
        notices,
        delta_digest,
    })
}

/// Apply a verified [`VersionedCorpusDelta`] to `base` and return the resulting snapshot.
///
/// Validates `base` and `delta` digests, `SemVer` compatibility against both
/// [`CORPUS_STREAM_CONTRACT_VERSION`] and `base.contract_version`, corpus identity,
/// epoch progression, contiguous notice sequence numbers, and every operation precondition.
///
/// Note on [`CorpusChangeOp::Upsert`]: `Upsert` installs a clean active
/// [`CorpusItemSnapshot`] (`retracted: false`, `retraction_reason: None`,
/// `correction_note: None`). Use [`CorpusChangeOp::Correct`] to update an existing item's
/// payload while preserving retraction state and recording a `correction_note`.
pub fn apply_corpus_delta(
    base: &VersionedCorpusSnapshot,
    delta: &VersionedCorpusDelta,
) -> Result<VersionedCorpusSnapshot, LivingError> {
    let mut working_items = validate_snapshot(base)?;

    check_semver_compatible(CORPUS_STREAM_CONTRACT_VERSION, &delta.contract_version)?;
    check_semver_compatible(&base.contract_version, &delta.contract_version)?;

    let expected_delta_digest = compute_delta_digest(
        &delta.contract_version,
        &delta.corpus_id,
        delta.base_epoch,
        delta.target_epoch,
        &delta.base_snapshot_digest,
        &delta.target_snapshot_digest,
        &delta.notices,
    )?;
    if delta.delta_digest != expected_delta_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "delta_digest mismatch: expected `{expected_delta_digest}`, found `{}`",
            delta.delta_digest
        ))));
    }

    if delta.corpus_id != base.corpus_id {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "delta corpus_id `{}` does not match base `{}`",
            delta.corpus_id, base.corpus_id
        ))));
    }
    if delta.base_epoch != base.epoch {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "delta base_epoch {} does not match base epoch {}",
            delta.base_epoch, base.epoch
        ))));
    }

    let expected_target_epoch = base.epoch.checked_add(1).ok_or_else(|| {
        LivingError::Contract(ContractError::Invariant(
            "base epoch overflowed u64 when computing target epoch".to_owned(),
        ))
    })?;
    if delta.target_epoch != expected_target_epoch {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "delta target_epoch {} must equal base epoch + 1 ({expected_target_epoch})",
            delta.target_epoch
        ))));
    }

    if delta.base_snapshot_digest != base.snapshot_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "delta base_snapshot_digest `{}` does not match base `{}`",
            delta.base_snapshot_digest, base.snapshot_digest
        ))));
    }

    apply_notices_to_items(&mut working_items, &delta.notices)?;

    let resulting_snapshot_digest = compute_snapshot_digest(
        &base.contract_version,
        &base.corpus_id,
        delta.target_epoch,
        &working_items,
    )?;
    if resulting_snapshot_digest != delta.target_snapshot_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "resulting snapshot_digest `{resulting_snapshot_digest}` does not match delta target_snapshot_digest `{}`",
            delta.target_snapshot_digest
        ))));
    }

    Ok(VersionedCorpusSnapshot {
        contract_version: base.contract_version.clone(),
        corpus_id: base.corpus_id.clone(),
        epoch: delta.target_epoch,
        items: working_items,
        snapshot_digest: resulting_snapshot_digest,
    })
}

/// Fold `deltas` onto `initial` via [`apply_corpus_delta`] and verify exact state and
/// digest parity against `full_target`.
pub fn verify_corpus_delta_replay_parity(
    initial: &VersionedCorpusSnapshot,
    deltas: &[VersionedCorpusDelta],
    full_target: &VersionedCorpusSnapshot,
) -> Result<(), LivingError> {
    let _initial_items = validate_snapshot(initial)?;
    let canonical_target_items = validate_snapshot(full_target)?;

    let mut replayed = initial.clone();
    for delta in deltas {
        replayed = apply_corpus_delta(&replayed, delta)?;
    }

    if replayed.corpus_id != full_target.corpus_id {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "replayed corpus_id `{}` diverged from full_target `{}`",
            replayed.corpus_id, full_target.corpus_id
        ))));
    }
    if replayed.epoch != full_target.epoch {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "replayed epoch {} diverged from full_target {}",
            replayed.epoch, full_target.epoch
        ))));
    }
    if replayed.snapshot_digest != full_target.snapshot_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "replayed snapshot_digest `{}` diverged from full_target `{}`",
            replayed.snapshot_digest, full_target.snapshot_digest
        ))));
    }
    if replayed.items != canonical_target_items {
        return Err(LivingError::Contract(ContractError::Invariant(
            "replayed items diverged from full_target items".to_owned(),
        )));
    }

    Ok(())
}

fn validate_snapshot(
    snapshot: &VersionedCorpusSnapshot,
) -> Result<BTreeMap<String, CorpusItemSnapshot>, LivingError> {
    check_semver_compatible(CORPUS_STREAM_CONTRACT_VERSION, &snapshot.contract_version)?;
    validate_non_blank_no_control("snapshot.corpus_id", &snapshot.corpus_id)?;

    let mut canonical_items = BTreeMap::new();
    for (map_key, item) in &snapshot.items {
        if map_key != &item.csl_id {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "snapshot item map key `{map_key}` does not match item.csl_id `{}`",
                item.csl_id
            ))));
        }
        let canonical_item = canonicalize_and_validate_item(item)?;
        canonical_items.insert(map_key.clone(), canonical_item);
    }

    let expected_digest = compute_snapshot_digest(
        &snapshot.contract_version,
        &snapshot.corpus_id,
        snapshot.epoch,
        &canonical_items,
    )?;
    if snapshot.snapshot_digest != expected_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "snapshot_digest mismatch: expected `{expected_digest}`, found `{}`",
            snapshot.snapshot_digest
        ))));
    }

    Ok(canonical_items)
}

fn canonicalize_and_validate_item(
    item: &CorpusItemSnapshot,
) -> Result<CorpusItemSnapshot, LivingError> {
    validate_non_blank_no_control("item.csl_id", &item.csl_id)?;
    if let Some(reason) = item.retraction_reason.as_deref() {
        validate_non_blank_no_control("item.retraction_reason", reason)?;
    }
    if let Some(note) = item.correction_note.as_deref() {
        validate_non_blank_no_control("item.correction_note", note)?;
    }

    let mut canonical_payload = item.payload.clone();
    sort_json_value(&mut canonical_payload);
    let expected_digest = compute_item_content_digest(&canonical_payload)?;
    if item.content_digest != expected_digest {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "item `{}` content_digest mismatch: expected `{expected_digest}`, found `{}`",
            item.csl_id, item.content_digest
        ))));
    }

    Ok(CorpusItemSnapshot {
        csl_id: item.csl_id.clone(),
        payload: canonical_payload,
        content_digest: item.content_digest.clone(),
        retracted: item.retracted,
        retraction_reason: item.retraction_reason.clone(),
        correction_note: item.correction_note.clone(),
    })
}

fn apply_notices_to_items(
    items: &mut BTreeMap<String, CorpusItemSnapshot>,
    notices: &[CorpusChangeNotice],
) -> Result<(), LivingError> {
    for (idx, notice) in notices.iter().enumerate() {
        let expected_sequence = u64::try_from(idx + 1).map_err(|_| {
            LivingError::Contract(ContractError::Invariant(
                "notice sequence index overflowed u64".to_owned(),
            ))
        })?;
        if notice.sequence != expected_sequence {
            return Err(LivingError::Contract(ContractError::Invariant(format!(
                "non-contiguous notice sequence: expected {expected_sequence}, found {}",
                notice.sequence
            ))));
        }

        validate_non_blank_no_control("notice.csl_id", &notice.csl_id)?;
        validate_non_blank_no_control("notice.reason", &notice.reason)?;
        validate_non_blank_no_control(
            "notice.source_observation_id",
            &notice.source_observation_id,
        )?;

        match notice.op {
            CorpusChangeOp::Upsert => {
                let raw_payload = notice.payload.as_ref().ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "upsert notice `{}` for `{}` requires payload",
                        notice.sequence, notice.csl_id
                    )))
                })?;
                let after_digest = notice.after_digest.as_deref().ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "upsert notice `{}` for `{}` requires after_digest",
                        notice.sequence, notice.csl_id
                    )))
                })?;

                let mut canonical_payload = raw_payload.clone();
                sort_json_value(&mut canonical_payload);
                let recomputed_digest = compute_item_content_digest(&canonical_payload)?;
                if after_digest != recomputed_digest {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "upsert notice `{}` after_digest mismatch for `{}`: expected `{recomputed_digest}`, found `{after_digest}`",
                        notice.sequence, notice.csl_id
                    ))));
                }

                match items.get(&notice.csl_id) {
                    Some(existing) => {
                        if notice.prior_digest.as_deref() != Some(existing.content_digest.as_str())
                        {
                            return Err(LivingError::Contract(ContractError::Invariant(format!(
                                "upsert notice `{}` for existing item `{}` requires matching prior_digest `{}`",
                                notice.sequence, notice.csl_id, existing.content_digest
                            ))));
                        }
                    }
                    None => {
                        if notice.prior_digest.is_some() {
                            return Err(LivingError::Contract(ContractError::Invariant(format!(
                                "upsert notice `{}` for new item `{}` must have prior_digest = None",
                                notice.sequence, notice.csl_id
                            ))));
                        }
                    }
                }

                items.insert(
                    notice.csl_id.clone(),
                    CorpusItemSnapshot {
                        csl_id: notice.csl_id.clone(),
                        payload: canonical_payload,
                        content_digest: recomputed_digest,
                        retracted: false,
                        retraction_reason: None,
                        correction_note: None,
                    },
                );
            }
            CorpusChangeOp::Correct => {
                let raw_payload = notice.payload.as_ref().ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "correct notice `{}` for `{}` requires payload",
                        notice.sequence, notice.csl_id
                    )))
                })?;
                let after_digest = notice.after_digest.as_deref().ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "correct notice `{}` for `{}` requires after_digest",
                        notice.sequence, notice.csl_id
                    )))
                })?;

                let mut canonical_payload = raw_payload.clone();
                sort_json_value(&mut canonical_payload);
                let recomputed_digest = compute_item_content_digest(&canonical_payload)?;
                if after_digest != recomputed_digest {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "correct notice `{}` after_digest mismatch for `{}`: expected `{recomputed_digest}`, found `{after_digest}`",
                        notice.sequence, notice.csl_id
                    ))));
                }

                let existing = items.get_mut(&notice.csl_id).ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "correct notice `{}` targets missing item `{}`",
                        notice.sequence, notice.csl_id
                    )))
                })?;
                if notice.prior_digest.as_deref() != Some(existing.content_digest.as_str()) {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "correct notice `{}` prior_digest mismatch for `{}`: expected `{}`",
                        notice.sequence, notice.csl_id, existing.content_digest
                    ))));
                }

                existing.payload = canonical_payload;
                existing.content_digest = recomputed_digest;
                existing.correction_note = Some(notice.reason.clone());
            }
            CorpusChangeOp::Retract => {
                if notice.payload.is_some() {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "retract notice `{}` for `{}` must have payload = None",
                        notice.sequence, notice.csl_id
                    ))));
                }

                let existing = items.get_mut(&notice.csl_id).ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "retract notice `{}` targets missing item `{}`",
                        notice.sequence, notice.csl_id
                    )))
                })?;
                if notice.prior_digest.as_deref() != Some(existing.content_digest.as_str()) {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "retract notice `{}` prior_digest mismatch for `{}`: expected `{}`",
                        notice.sequence, notice.csl_id, existing.content_digest
                    ))));
                }
                if let Some(after_digest) = notice.after_digest.as_deref()
                    && after_digest != existing.content_digest
                {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "retract notice `{}` after_digest for `{}` must be None or match existing content_digest `{}`",
                        notice.sequence, notice.csl_id, existing.content_digest
                    ))));
                }

                existing.retracted = true;
                existing.retraction_reason = Some(notice.reason.clone());
            }
            CorpusChangeOp::Delete => {
                if notice.payload.is_some() {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "delete notice `{}` for `{}` must have payload = None",
                        notice.sequence, notice.csl_id
                    ))));
                }
                if notice.after_digest.is_some() {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "delete notice `{}` for `{}` must have after_digest = None",
                        notice.sequence, notice.csl_id
                    ))));
                }

                let existing = items.get(&notice.csl_id).ok_or_else(|| {
                    LivingError::Contract(ContractError::Invariant(format!(
                        "delete notice `{}` targets missing item `{}`",
                        notice.sequence, notice.csl_id
                    )))
                })?;
                if notice.prior_digest.as_deref() != Some(existing.content_digest.as_str()) {
                    return Err(LivingError::Contract(ContractError::Invariant(format!(
                        "delete notice `{}` prior_digest mismatch for `{}`: expected `{}`",
                        notice.sequence, notice.csl_id, existing.content_digest
                    ))));
                }

                items.remove(&notice.csl_id);
            }
        }
    }
    Ok(())
}

fn compute_item_content_digest(payload: &serde_json::Value) -> Result<String, LivingError> {
    let mut canonical = payload.clone();
    sort_json_value(&mut canonical);
    let bytes = serde_json::to_vec(&canonical)?;
    Ok(domain_blake3_hex(ITEM_DIGEST_DOMAIN, &bytes))
}

fn compute_snapshot_digest(
    contract_version: &str,
    corpus_id: &str,
    epoch: u64,
    items: &BTreeMap<String, CorpusItemSnapshot>,
) -> Result<String, LivingError> {
    let input = SnapshotDigestInput {
        contract_version,
        corpus_id,
        epoch,
        items,
    };
    let mut value = serde_json::to_value(&input)?;
    sort_json_value(&mut value);
    let bytes = serde_json::to_vec(&value)?;
    Ok(domain_blake3_hex(SNAPSHOT_DIGEST_DOMAIN, &bytes))
}

fn compute_delta_digest(
    contract_version: &str,
    corpus_id: &str,
    base_epoch: u64,
    target_epoch: u64,
    base_snapshot_digest: &str,
    target_snapshot_digest: &str,
    notices: &[CorpusChangeNotice],
) -> Result<String, LivingError> {
    let input = DeltaDigestInput {
        contract_version,
        corpus_id,
        base_epoch,
        target_epoch,
        base_snapshot_digest,
        target_snapshot_digest,
        notices,
    };
    let mut value = serde_json::to_value(&input)?;
    sort_json_value(&mut value);
    let bytes = serde_json::to_vec(&value)?;
    Ok(domain_blake3_hex(DELTA_DIGEST_DOMAIN, &bytes))
}

fn domain_blake3_hex(domain: &[u8], payload: &[u8]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain);
    hasher.update(payload);
    format!("blake3:{}", hasher.finalize().to_hex())
}

fn sort_json_value(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Array(elements) => {
            for element in elements {
                sort_json_value(element);
            }
        }
        serde_json::Value::Object(map) => {
            let mut sorted: BTreeMap<String, serde_json::Value> = BTreeMap::new();
            for (key, mut entry) in std::mem::take(map) {
                sort_json_value(&mut entry);
                sorted.insert(key, entry);
            }
            for (key, entry) in sorted {
                map.insert(key, entry);
            }
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {}
    }
}

fn check_semver_compatible(expected: &str, actual: &str) -> Result<(), LivingError> {
    let (expected_major, expected_minor, _) = parse_semver(expected)?;
    let (actual_major, actual_minor, _) = parse_semver(actual)?;
    let compatible =
        expected_major == actual_major && (expected_major != 0 || expected_minor == actual_minor);
    if !compatible {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "incompatible contract_version `{actual}` for expected `{expected}`"
        ))));
    }
    Ok(())
}

fn parse_semver(version: &str) -> Result<(u64, u64, u64), LivingError> {
    validate_non_blank_no_control("contract_version", version)?;
    let mut parts = version.split('.');
    let major = parse_semver_component(parts.next(), version)?;
    let minor = parse_semver_component(parts.next(), version)?;
    let patch = parse_semver_component(parts.next(), version)?;
    if parts.next().is_some() {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "invalid SemVer contract_version `{version}`"
        ))));
    }
    Ok((major, minor, patch))
}

fn parse_semver_component(component: Option<&str>, full: &str) -> Result<u64, LivingError> {
    let part = component.ok_or_else(|| {
        LivingError::Contract(ContractError::Invariant(format!(
            "invalid SemVer contract_version `{full}`"
        )))
    })?;
    if part.is_empty()
        || !part.bytes().all(|byte| byte.is_ascii_digit())
        || (part.len() > 1 && part.starts_with('0'))
    {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "invalid SemVer component `{part}` in `{full}`"
        ))));
    }
    part.parse::<u64>().map_err(|_| {
        LivingError::Contract(ContractError::Invariant(format!(
            "overflowing SemVer component `{part}` in `{full}`"
        )))
    })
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
