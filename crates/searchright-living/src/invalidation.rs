//! Narrow dependency-axis invalidation for living systematic reviews.
//!
//! Fresh live source observation is never inferred from cache. This module
//! computes the minimal invalidation surface across the four dependency axes
//! (`Strategy`, `Metadata`, `Vocabulary`, `Identity`) and screening content
//! digests so unaffected records and deduplication clusters remain preserved.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::ContractError;
use serde::{Deserialize, Serialize};

use crate::LivingError;

/// Independent dependency axes tracked across living-review cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyAxis {
    /// Acquisition query or search strategy configuration for a source.
    Strategy,
    /// Non-screening bibliographic or export metadata for a record.
    Metadata,
    /// Controlled vocabulary or term-mapping definitions.
    Vocabulary,
    /// Record identity reconciliation or deduplication cluster membership.
    Identity,
}

/// Snapshot of per-axis digests and record-to-dependency mappings for one cycle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingDependencyState {
    /// Mapping from `source_id` to acquisition strategy digest.
    pub strategy_digests: BTreeMap<String, String>,
    /// Mapping from `record_id` to non-screening metadata digest.
    pub metadata_digests: BTreeMap<String, String>,
    /// Mapping from `vocab_id` to vocabulary definition digest.
    pub vocabulary_digests: BTreeMap<String, String>,
    /// Mapping from `record_id` to identity and reconciliation digest.
    pub identity_digests: BTreeMap<String, String>,
    /// Mapping from `record_id` to screening-significant content digest.
    pub screening_content_digests: BTreeMap<String, String>,
    /// Mapping from `record_id` to originating `source_id`.
    pub record_to_source: BTreeMap<String, String>,
    /// Mapping from `record_id` to bound `vocab_id` identifiers.
    pub record_to_vocabs: BTreeMap<String, BTreeSet<String>>,
    /// Mapping from `record_id` to deduplication `cluster_id`.
    pub record_to_cluster: BTreeMap<String, String>,
}

impl LivingDependencyState {
    /// Validate that every key, identifier, and digest across all maps is
    /// non-blank and free of control characters.
    pub fn validate(&self) -> Result<(), LivingError> {
        validate_pair_map(
            &self.strategy_digests,
            "strategy_digests source_id",
            "strategy_digests digest",
        )?;
        validate_pair_map(
            &self.metadata_digests,
            "metadata_digests record_id",
            "metadata_digests digest",
        )?;
        validate_pair_map(
            &self.vocabulary_digests,
            "vocabulary_digests vocab_id",
            "vocabulary_digests digest",
        )?;
        validate_pair_map(
            &self.identity_digests,
            "identity_digests record_id",
            "identity_digests digest",
        )?;
        validate_pair_map(
            &self.screening_content_digests,
            "screening_content_digests record_id",
            "screening_content_digests digest",
        )?;
        validate_pair_map(
            &self.record_to_source,
            "record_to_source record_id",
            "record_to_source source_id",
        )?;
        validate_pair_map(
            &self.record_to_cluster,
            "record_to_cluster record_id",
            "record_to_cluster cluster_id",
        )?;

        for (record_id, vocabs) in &self.record_to_vocabs {
            validate_token(record_id, "record_to_vocabs record_id")?;
            for vocab_id in vocabs {
                validate_token(vocab_id, "record_to_vocabs vocab_id")?;
            }
        }

        Ok(())
    }

    fn current_record_ids(&self) -> BTreeSet<String> {
        self.metadata_digests
            .keys()
            .chain(self.identity_digests.keys())
            .chain(self.screening_content_digests.keys())
            .chain(self.record_to_source.keys())
            .chain(self.record_to_cluster.keys())
            .cloned()
            .collect()
    }
}

/// Deterministic narrow invalidation plan between two dependency states.
///
/// Fresh live source observation is never inferred from cache: whenever
/// `requires_fresh_live_observation` is `true`, the listed acquisition sources
/// must be observed live rather than satisfied from cached pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvalidationPlan {
    /// Dependency axes that changed between `previous` and `current`.
    pub changed_axes: BTreeSet<DependencyAxis>,
    /// Acquisition `source_id` values requiring fresh live observation.
    pub invalidated_acquisition_sources: BTreeSet<String>,
    /// `record_id` values whose metadata exports must be regenerated.
    pub invalidated_metadata_exports: BTreeSet<String>,
    /// `cluster_id` values whose deduplication state is invalidated.
    pub invalidated_dedup_clusters: BTreeSet<String>,
    /// `record_id` values whose screening state is invalidated.
    pub invalidated_screening_records: BTreeSet<String>,
    /// `record_id` values in `current` preserved across both screening and metadata exports.
    pub preserved_clean_records: BTreeSet<String>,
    /// `cluster_id` values in `current` whose deduplication state remains clean.
    pub preserved_clean_clusters: BTreeSet<String>,
    /// Whether any acquisition source requires a fresh live source observation.
    pub requires_fresh_live_observation: bool,
}

/// Compute the minimal invalidation plan from `previous` to `current`.
///
/// Validates both states fail-closed before computing symmetric diffs across
/// `Strategy`, `Metadata`, `Vocabulary`, `Identity`, and
/// `screening_content_digests`. Fresh live source observation is never inferred
/// from cache.
pub fn plan_narrow_invalidation(
    previous: &LivingDependencyState,
    current: &LivingDependencyState,
) -> Result<InvalidationPlan, LivingError> {
    previous.validate()?;
    current.validate()?;

    let mut changed_axes = BTreeSet::new();
    let mut invalidated_acquisition_sources = BTreeSet::new();
    let mut invalidated_metadata_exports = BTreeSet::new();
    let mut invalidated_dedup_clusters = BTreeSet::new();
    let mut invalidated_screening_records = BTreeSet::new();

    let changed_strategies = diff_keys(&previous.strategy_digests, &current.strategy_digests);
    if !changed_strategies.is_empty() {
        changed_axes.insert(DependencyAxis::Strategy);
        invalidated_acquisition_sources.extend(changed_strategies);
    }

    let changed_metadata = diff_keys(&previous.metadata_digests, &current.metadata_digests);
    if !changed_metadata.is_empty() {
        changed_axes.insert(DependencyAxis::Metadata);
        invalidated_metadata_exports.extend(changed_metadata);
    }

    let changed_vocabs = diff_keys(&previous.vocabulary_digests, &current.vocabulary_digests);
    if !changed_vocabs.is_empty() {
        changed_axes.insert(DependencyAxis::Vocabulary);
        let mut affected_records = BTreeSet::new();
        for (record_id, vocabs) in &previous.record_to_vocabs {
            if vocabs
                .iter()
                .any(|vocab_id| changed_vocabs.contains(vocab_id))
            {
                affected_records.insert(record_id.clone());
            }
        }
        for (record_id, vocabs) in &current.record_to_vocabs {
            if vocabs
                .iter()
                .any(|vocab_id| changed_vocabs.contains(vocab_id))
            {
                affected_records.insert(record_id.clone());
            }
        }
        for record_id in &affected_records {
            if let Some(source_id) = previous.record_to_source.get(record_id) {
                invalidated_acquisition_sources.insert(source_id.clone());
            }
            if let Some(source_id) = current.record_to_source.get(record_id) {
                invalidated_acquisition_sources.insert(source_id.clone());
            }
        }
        invalidated_metadata_exports.extend(affected_records.iter().cloned());
        invalidated_screening_records.extend(affected_records);
    }

    let mut changed_identity_records =
        diff_keys(&previous.identity_digests, &current.identity_digests);
    changed_identity_records.extend(diff_keys(
        &previous.record_to_cluster,
        &current.record_to_cluster,
    ));
    if !changed_identity_records.is_empty() {
        changed_axes.insert(DependencyAxis::Identity);
        let mut identity_clusters = BTreeSet::new();
        for record_id in &changed_identity_records {
            if let Some(cluster_id) = previous.record_to_cluster.get(record_id) {
                identity_clusters.insert(cluster_id.clone());
            }
            if let Some(cluster_id) = current.record_to_cluster.get(record_id) {
                identity_clusters.insert(cluster_id.clone());
            }
        }
        let mut affected_records = changed_identity_records;
        if !identity_clusters.is_empty() {
            for (record_id, cluster_id) in &previous.record_to_cluster {
                if identity_clusters.contains(cluster_id) {
                    affected_records.insert(record_id.clone());
                }
            }
            for (record_id, cluster_id) in &current.record_to_cluster {
                if identity_clusters.contains(cluster_id) {
                    affected_records.insert(record_id.clone());
                }
            }
            invalidated_dedup_clusters.extend(identity_clusters);
        }
        invalidated_metadata_exports.extend(affected_records.iter().cloned());
        invalidated_screening_records.extend(affected_records);
    }

    let changed_screening = diff_keys(
        &previous.screening_content_digests,
        &current.screening_content_digests,
    );
    for record_id in changed_screening {
        if let Some(cluster_id) = previous.record_to_cluster.get(&record_id) {
            invalidated_dedup_clusters.insert(cluster_id.clone());
        }
        if let Some(cluster_id) = current.record_to_cluster.get(&record_id) {
            invalidated_dedup_clusters.insert(cluster_id.clone());
        }
        invalidated_screening_records.insert(record_id);
    }

    let preserved_clean_records = current
        .current_record_ids()
        .into_iter()
        .filter(|record_id| {
            !invalidated_screening_records.contains(record_id)
                && !invalidated_metadata_exports.contains(record_id)
        })
        .collect();

    let preserved_clean_clusters = current
        .record_to_cluster
        .values()
        .filter(|cluster_id| !invalidated_dedup_clusters.contains(*cluster_id))
        .cloned()
        .collect();

    let requires_fresh_live_observation = !invalidated_acquisition_sources.is_empty();

    Ok(InvalidationPlan {
        changed_axes,
        invalidated_acquisition_sources,
        invalidated_metadata_exports,
        invalidated_dedup_clusters,
        invalidated_screening_records,
        preserved_clean_records,
        preserved_clean_clusters,
        requires_fresh_live_observation,
    })
}

fn validate_pair_map(
    map: &BTreeMap<String, String>,
    key_role: &str,
    value_role: &str,
) -> Result<(), LivingError> {
    for (key, value) in map {
        validate_token(key, key_role)?;
        validate_token(value, value_role)?;
    }
    Ok(())
}

fn validate_token(value: &str, role: &str) -> Result<(), LivingError> {
    if value.trim().is_empty() {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "{role} must not be blank"
        ))));
    }
    if value.chars().any(char::is_control) {
        return Err(LivingError::Contract(ContractError::Invariant(format!(
            "{role} must not contain control characters"
        ))));
    }
    Ok(())
}

fn diff_keys<V: PartialEq>(
    previous: &BTreeMap<String, V>,
    current: &BTreeMap<String, V>,
) -> BTreeSet<String> {
    let mut changed = BTreeSet::new();
    for (key, prev_value) in previous {
        if current.get(key) != Some(prev_value) {
            changed.insert(key.clone());
        }
    }
    for key in current.keys() {
        if !previous.contains_key(key) {
            changed.insert(key.clone());
        }
    }
    changed
}
