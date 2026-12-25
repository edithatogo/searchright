//! Demand-driven projections over explicit, immutable review inputs.
//!
//! Validation and fingerprinting inspect the supplied revision. A changed corpus
//! uses the existing batch deduplicator, reported separately in work receipts.
//! Memo counts are not measurements of wall-time savings.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{
    BibliographicRecord, ClusterScreeningState, CriterionOutcome, CriterionScreeningState,
    DagNodeKey, EligibilityCriterion, EligibilitySet, IncrementalUpdateReceipt,
    LivingScreeningCounts, NodeMemoEntry, RecordedCriterionDecision, ReviewCluster,
    ReviewDagSnapshot, ReviewDemand, ReviewRevision, ScreeningDisposition, ScreeningPolicy,
    ScreeningStage, StudyScreeningFrontier, Validate,
};
use searchright_dedup::{DedupConfig, DedupResult, Deduplicator};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// In-memory derived projections; canonical human decisions remain with the caller.
#[derive(Debug, Clone)]
pub struct IncrementalReviewDag {
    revision: u64,
    review_id: Option<String>,
    config: DedupConfig,
    policy: ScreeningPolicy,
    memos: BTreeMap<DagNodeKey, NodeMemoEntry>,
    values: BTreeMap<DagNodeKey, Value>,
    inputs: BTreeMap<DagNodeKey, String>,
    decision_history: BTreeMap<String, RecordedCriterionDecision>,
    eligibility_versions: BTreeMap<String, String>,
    dedup_input_sha256: Option<String>,
    dedup_result: Option<DedupResult>,
}

impl IncrementalReviewDag {
    /// Create an isolated cache under explicit immutable policies.
    pub fn new(config: DedupConfig, policy: ScreeningPolicy) -> Result<Self, ReviewDagError> {
        Deduplicator::new(config.clone())?;
        policy.validate()?;
        searchright_screening::ScreeningBoard::new(policy.clone())?;
        Ok(Self {
            revision: 0,
            review_id: None,
            config,
            policy,
            memos: BTreeMap::new(),
            values: BTreeMap::new(),
            inputs: BTreeMap::new(),
            decision_history: BTreeMap::new(),
            eligibility_versions: BTreeMap::new(),
            dedup_input_sha256: None,
            dedup_result: None,
        })
    }

    /// Current local revision; failed evaluations do not advance it.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Cache evidence; undemanded nodes may have an older verified revision.
    #[must_use]
    pub const fn memos(&self) -> &BTreeMap<DagNodeKey, NodeMemoEntry> {
        &self.memos
    }

    /// Atomically evaluate requested projections, retaining original human evidence.
    ///
    /// Only source-receipt references are omitted from screening-content hashes.
    /// Historical decisions cannot be edited or omitted; an observed criterion
    /// version cannot be rebound to different rules. No protocol is edited here.
    pub fn evaluate(
        &mut self,
        input: &ReviewRevision,
        demand: &ReviewDemand,
    ) -> Result<(ReviewDagSnapshot, IncrementalUpdateReceipt), ReviewDagError> {
        let mut candidate = self.clone();
        let result = candidate.evaluate_inner(input, demand)?;
        *self = candidate;
        Ok(result)
    }

    fn evaluate_inner(
        &mut self,
        input: &ReviewRevision,
        demand: &ReviewDemand,
    ) -> Result<(ReviewDagSnapshot, IncrementalUpdateReceipt), ReviewDagError> {
        let input = canonical_revision(input);
        self.validate_revision(&input)?;
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(ReviewDagError::RevisionOverflow)?;
        let input_sha256 = fingerprint(&(&self.config, &self.policy, &input))?;
        let mut receipt = IncrementalUpdateReceipt {
            revision: self.revision,
            input_sha256,
            dirty_input_keys: Vec::new(),
            recomputed_nodes: Vec::new(),
            recomputed_unchanged_nodes: Vec::new(),
            early_cutoff_nodes: Vec::new(),
            reused_clean_nodes: 0,
            observations_fingerprinted: input.observations.len(),
            full_dedup_pass: false,
            dedup_pair_comparisons: 0,
            state_root_sha256: String::new(),
        };
        let content_hashes: BTreeMap<String, String> = input
            .observations
            .iter()
            .map(|record| {
                Ok((
                    record.record_id.clone(),
                    record_content_fingerprint(record)?,
                ))
            })
            .collect::<Result<_, ReviewDagError>>()?;
        let dedup_input = fingerprint(&content_hashes)?;
        if self.dedup_input_sha256.as_ref() != Some(&dedup_input) {
            let result = Deduplicator::new(self.config.clone())?.cluster(&input.observations)?;
            receipt.full_dedup_pass = true;
            receipt.dedup_pair_comparisons = result.comparisons;
            self.dedup_result = Some(result);
            self.dedup_input_sha256 = Some(dedup_input);
        }
        let dedup = self
            .dedup_result
            .as_ref()
            .ok_or_else(|| ReviewDagError::Invariant("missing deduplication result".to_owned()))?
            .clone();
        let topology = cluster_topology(&input.observations, &dedup)?;
        let current_inputs = input_fingerprints(&input, &self.policy)?;
        for (key, digest) in &current_inputs {
            let previous = self.memos.get(key);
            let changed = self.inputs.get(key) != Some(digest);
            if changed {
                receipt.dirty_input_keys.push(key.clone());
            }
            let last_changed_revision = if changed {
                self.revision
            } else {
                previous.map_or(self.revision, |memo| memo.last_changed_revision)
            };
            self.memos.insert(
                key.clone(),
                NodeMemoEntry {
                    node_key: key.clone(),
                    input_dependencies: Vec::new(),
                    output_sha256: digest.clone(),
                    last_verified_revision: self.revision,
                    last_changed_revision,
                },
            );
        }
        for key in self
            .inputs
            .keys()
            .filter(|key| !current_inputs.contains_key(*key))
        {
            receipt.dirty_input_keys.push(key.clone());
            self.memos.remove(key);
        }
        self.inputs = current_inputs;
        let mut evaluation = Evaluation {
            revision: self.revision,
            input: &input,
            policy: &self.policy,
            topology,
            content_hashes,
            memos: &mut self.memos,
            values: &mut self.values,
            visited: BTreeSet::new(),
            cutoff_propagation: BTreeSet::new(),
            receipt,
        };
        let cluster_ids: Vec<String> = evaluation.topology.keys().cloned().collect();
        let mut clusters = Vec::new();
        for cluster_id in &cluster_ids {
            clusters.push(evaluation.cluster(cluster_id)?);
        }
        let mut screening_ids = BTreeSet::new();
        for record_id in &demand.record_ids {
            screening_ids.insert(evaluation.cluster_for_record(record_id)?);
        }
        if demand.screening_counts {
            screening_ids.extend(cluster_ids);
        }
        let mut screening = BTreeMap::new();
        for cluster_id in &screening_ids {
            screening.insert(cluster_id.clone(), evaluation.record(cluster_id)?);
        }
        let mut studies = Vec::new();
        let study_ids: BTreeSet<&str> = demand.study_ids.iter().map(String::as_str).collect();
        for study_id in study_ids {
            let (frontier, records) = evaluation.study(study_id)?;
            studies.push(frontier);
            screening.extend(records);
        }
        let screening_counts = if demand.screening_counts {
            Some(evaluation.counts(&screening, dedup.proposed_duplicate_count)?)
        } else {
            None
        };
        let snapshot = ReviewDagSnapshot {
            review_id: input.review_id.clone(),
            provenance_sha256: fingerprint(&input.observations)?,
            eligibility_sha256: fingerprint(&input.eligibility)?,
            clusters,
            screening: screening.into_values().collect(),
            studies,
            screening_counts,
        };
        evaluation.receipt.state_root_sha256 = fingerprint(&snapshot)?;
        evaluation.receipt.dirty_input_keys.sort();
        evaluation.receipt.recomputed_nodes.sort();
        evaluation.receipt.recomputed_unchanged_nodes.sort();
        evaluation.receipt.early_cutoff_nodes.sort();
        Ok((snapshot, evaluation.receipt))
    }

    fn validate_revision(&mut self, input: &ReviewRevision) -> Result<(), ReviewDagError> {
        if input.review_id.trim().is_empty()
            || input.study_graph.review_id != input.review_id
            || self
                .review_id
                .as_ref()
                .is_some_and(|id| id != &input.review_id)
        {
            return Err(ReviewDagError::InvalidInput(
                "inconsistent review identity".to_owned(),
            ));
        }
        input.eligibility.validate()?;
        if !criteria(input)
            .iter()
            .any(|(_, criterion)| criterion.stage != ScreeningStage::FullText)
        {
            return Err(ReviewDagError::InvalidInput(
                "the projection requires an applicable title/abstract criterion".to_owned(),
            ));
        }
        let eligibility_hash = fingerprint(&input.eligibility)?;
        if self
            .eligibility_versions
            .get(&input.eligibility.version)
            .is_some_and(|old| old != &eligibility_hash)
        {
            return Err(ReviewDagError::ChangedEligibilityVersion(
                input.eligibility.version.clone(),
            ));
        }
        let mut record_ids = BTreeSet::new();
        for record in &input.observations {
            record.validate()?;
            if !record_ids.insert(&record.record_id) {
                return Err(ReviewDagError::InvalidInput(format!(
                    "duplicate observation `{}`",
                    record.record_id,
                )));
            }
        }
        searchright_study::validate_graph(&input.study_graph)?;
        let mut decisions = BTreeMap::new();
        for recorded in &input.recorded_decisions {
            searchright_screening::validate_recorded_criterion_decision(recorded, &self.policy)?;
            if recorded.decision.review_id != input.review_id
                || !is_sha256(&recorded.criterion_sha256)
                || !is_sha256(&recorded.cluster_content_sha256)
            {
                return Err(ReviewDagError::InvalidInput(
                    "decision has an invalid review or content binding".to_owned(),
                ));
            }
            if decisions
                .insert(recorded.decision.decision_id.clone(), recorded.clone())
                .is_some()
            {
                return Err(ReviewDagError::ChangedDecisionHistory(
                    recorded.decision.decision_id.clone(),
                ));
            }
        }
        for (id, old) in &self.decision_history {
            if decisions.get(id) != Some(old) {
                return Err(ReviewDagError::ChangedDecisionHistory(id.clone()));
            }
        }
        self.review_id = Some(input.review_id.clone());
        self.eligibility_versions
            .insert(input.eligibility.version.clone(), eligibility_hash);
        self.decision_history = decisions;
        Ok(())
    }
}

struct Evaluation<'a> {
    revision: u64,
    input: &'a ReviewRevision,
    policy: &'a ScreeningPolicy,
    topology: BTreeMap<String, ReviewCluster>,
    content_hashes: BTreeMap<String, String>,
    memos: &'a mut BTreeMap<DagNodeKey, NodeMemoEntry>,
    values: &'a mut BTreeMap<DagNodeKey, Value>,
    visited: BTreeSet<DagNodeKey>,
    // Unchanged recomputations and their skipped descendants in this evaluation.
    cutoff_propagation: BTreeSet<DagNodeKey>,
    receipt: IncrementalUpdateReceipt,
}

impl Evaluation<'_> {
    fn dependency(&self, key: DagNodeKey) -> Result<(DagNodeKey, String), ReviewDagError> {
        let memo = self
            .memos
            .get(&key)
            .ok_or_else(|| ReviewDagError::Invariant(format!("missing dependency {key:?}")))?;
        Ok((key, memo.output_sha256.clone()))
    }

    fn memo<T: Serialize + DeserializeOwned>(
        &mut self,
        key: DagNodeKey,
        mut dependencies: Vec<(DagNodeKey, String)>,
        compute: impl FnOnce() -> Result<T, ReviewDagError>,
    ) -> Result<T, ReviewDagError> {
        dependencies.sort();
        dependencies.dedup();
        let old = self.memos.get(&key);
        if let Some(old) = old
            && old.input_dependencies == dependencies
            && let Some(value) = self.values.get(&key)
        {
            let result = serde_json::from_value(value.clone())?;
            if self.visited.insert(key.clone()) {
                self.receipt.reused_clean_nodes += 1;
                if dependencies
                    .iter()
                    .any(|(upstream, _)| self.cutoff_propagation.contains(upstream))
                {
                    self.receipt.early_cutoff_nodes.push(key.clone());
                    self.cutoff_propagation.insert(key.clone());
                }
            }
            if let Some(memo) = self.memos.get_mut(&key) {
                memo.last_verified_revision = self.revision;
            }
            return Ok(result);
        }
        let result = compute()?;
        let value = serde_json::to_value(&result)?;
        let output_sha256 = fingerprint(&value)?;
        let unchanged = old.is_some_and(|memo| memo.output_sha256 == output_sha256);
        let last_changed_revision = if unchanged {
            old.map_or(self.revision, |memo| memo.last_changed_revision)
        } else {
            self.revision
        };
        self.memos.insert(
            key.clone(),
            NodeMemoEntry {
                node_key: key.clone(),
                input_dependencies: dependencies,
                output_sha256,
                last_verified_revision: self.revision,
                last_changed_revision,
            },
        );
        self.values.insert(key.clone(), value);
        self.visited.insert(key.clone());
        self.receipt.recomputed_nodes.push(key.clone());
        if unchanged {
            self.receipt.recomputed_unchanged_nodes.push(key.clone());
            self.cutoff_propagation.insert(key);
        }
        Ok(result)
    }

    fn cluster(&mut self, cluster_id: &str) -> Result<ReviewCluster, ReviewDagError> {
        let mut cluster = self.topology.get(cluster_id).cloned().ok_or_else(|| {
            ReviewDagError::Invariant(format!("unknown candidate cluster `{cluster_id}`"))
        })?;
        let mut dependencies = Vec::new();
        let mut members = Vec::new();
        for record_id in &cluster.record_ids {
            dependencies.push(self.dependency(DagNodeKey::SourceObservation {
                observation_id: record_id.clone(),
            })?);
            let digest = self.content_hashes.get(record_id).ok_or_else(|| {
                ReviewDagError::Invariant(format!("missing member `{record_id}`"))
            })?;
            members.push((record_id.clone(), digest.clone()));
        }
        self.memo(
            DagNodeKey::DedupCluster {
                cluster_id: cluster_id.to_owned(),
            },
            dependencies,
            || {
                cluster.content_sha256 = fingerprint(&members)?;
                Ok(cluster)
            },
        )
    }

    fn cell(
        &mut self,
        cluster_id: &str,
        criterion_id: &str,
    ) -> Result<CriterionScreeningState, ReviewDagError> {
        let cluster = self.cluster(cluster_id)?;
        let criterion_dependency = self.dependency(DagNodeKey::EligibilityCriterion {
            criterion_id: criterion_id.to_owned(),
        })?;
        let records: Vec<RecordedCriterionDecision> = self
            .input
            .recorded_decisions
            .iter()
            .filter(|record| {
                record.decision.subject_id == cluster_id
                    && record.criterion_id == criterion_id
                    && record.criterion_sha256 == criterion_dependency.1
                    && record.cluster_content_sha256 == cluster.content_sha256
            })
            .cloned()
            .collect();
        let mut dependencies = vec![
            self.dependency(DagNodeKey::DedupCluster {
                cluster_id: cluster_id.to_owned(),
            })?,
            criterion_dependency,
            self.dependency(DagNodeKey::ScreeningPolicy)?,
        ];
        for record in &records {
            dependencies.push(self.dependency(DagNodeKey::RecordedDecision {
                decision_id: record.decision.decision_id.clone(),
            })?);
        }
        let policy = self.policy;
        self.memo(
            DagNodeKey::ScreeningCell {
                cluster_id: cluster_id.to_owned(),
                criterion_id: criterion_id.to_owned(),
            },
            dependencies,
            || {
                Ok(searchright_screening::replay_criterion_decisions(
                    policy,
                    cluster_id,
                    criterion_id,
                    &records,
                )?)
            },
        )
    }

    fn record(&mut self, cluster_id: &str) -> Result<ClusterScreeningState, ReviewDagError> {
        self.cluster(cluster_id)?;
        let mut applicable: Vec<(u16, String)> = criteria(self.input)
            .into_iter()
            .filter(|(_, criterion)| criterion.stage != ScreeningStage::FullText)
            .map(|(_, criterion)| (criterion.priority, criterion.id.clone()))
            .collect();
        applicable.sort();
        let mut dependencies = vec![
            self.dependency(DagNodeKey::DedupCluster {
                cluster_id: cluster_id.to_owned(),
            })?,
            self.dependency(DagNodeKey::EligibilitySchedule)?,
        ];
        let mut cells = Vec::new();
        for (_, criterion_id) in applicable {
            let cell = self.cell(cluster_id, &criterion_id)?;
            dependencies.push(self.dependency(DagNodeKey::ScreeningCell {
                cluster_id: cluster_id.to_owned(),
                criterion_id: criterion_id.clone(),
            })?);
            let excluded = cell.outcome == CriterionOutcome::NotSatisfied;
            cells.push((criterion_id, cell));
            if excluded {
                break;
            }
        }
        self.memo(
            DagNodeKey::RecordDecision {
                cluster_id: cluster_id.to_owned(),
            },
            dependencies,
            || {
                let mut result = ClusterScreeningState {
                    cluster_id: cluster_id.to_owned(),
                    disposition: ScreeningDisposition::Eligible,
                    pending_criterion_ids: Vec::new(),
                    decisive_criterion_id: None,
                    decision_ids: Vec::new(),
                };
                for (criterion_id, cell) in cells {
                    match cell.outcome {
                        CriterionOutcome::NotSatisfied => {
                            result.disposition = ScreeningDisposition::Excluded;
                            result.decisive_criterion_id = Some(criterion_id);
                            result.pending_criterion_ids.clear();
                            result.decision_ids = cell.decision_ids;
                            break;
                        }
                        CriterionOutcome::Satisfied => {
                            result.decision_ids.extend(cell.decision_ids);
                        }
                        CriterionOutcome::Pending
                        | CriterionOutcome::Conflict
                        | CriterionOutcome::Unclear => {
                            result.disposition = ScreeningDisposition::Pending;
                            result.pending_criterion_ids.push(criterion_id);
                        }
                    }
                }
                result.decision_ids.sort();
                Ok(result)
            },
        )
    }

    fn cluster_for_record(&self, record_id: &str) -> Result<String, ReviewDagError> {
        self.topology
            .values()
            .find(|cluster| cluster.record_ids.iter().any(|id| id == record_id))
            .map(|cluster| cluster.cluster_id.clone())
            .ok_or_else(|| ReviewDagError::UnknownRecord(record_id.to_owned()))
    }

    fn study(
        &mut self,
        study_id: &str,
    ) -> Result<
        (
            StudyScreeningFrontier,
            BTreeMap<String, ClusterScreeningState>,
        ),
        ReviewDagError,
    > {
        let study = self
            .input
            .study_graph
            .studies
            .iter()
            .find(|study| study.study_id == study_id)
            .ok_or_else(|| ReviewDagError::UnknownStudy(study_id.to_owned()))?
            .clone();
        let reports: Vec<_> = self
            .input
            .study_graph
            .reports
            .iter()
            .filter(|report| study.report_ids.contains(&report.report_id))
            .cloned()
            .collect();
        let mut dependencies = vec![self.dependency(DagNodeKey::StudyLinkage {
            study_id: study_id.to_owned(),
        })?];
        let mut states = BTreeMap::new();
        let mut record_states = BTreeMap::new();
        for report in &reports {
            for record_id in &report.record_ids {
                if let Ok(cluster_id) = self.cluster_for_record(record_id) {
                    let state = self.record(&cluster_id)?;
                    dependencies.push(self.dependency(DagNodeKey::RecordDecision {
                        cluster_id: cluster_id.clone(),
                    })?);
                    record_states.insert(record_id.clone(), state.disposition);
                    states.insert(cluster_id, state);
                }
            }
        }
        let frontier = self.memo(
            DagNodeKey::StudyGroup {
                study_id: study_id.to_owned(),
            },
            dependencies,
            || {
                Ok(searchright_study::study_screening_frontier(
                    &study,
                    &reports,
                    &record_states,
                )?)
            },
        )?;
        Ok((frontier, states))
    }

    fn counts(
        &mut self,
        states: &BTreeMap<String, ClusterScreeningState>,
        proposed_duplicates: u64,
    ) -> Result<LivingScreeningCounts, ReviewDagError> {
        let mut dependencies = Vec::new();
        for cluster_id in self.topology.keys() {
            dependencies.push(self.dependency(DagNodeKey::DedupCluster {
                cluster_id: cluster_id.clone(),
            })?);
            dependencies.push(self.dependency(DagNodeKey::RecordDecision {
                cluster_id: cluster_id.clone(),
            })?);
        }
        let observations = u64::try_from(self.input.observations.len())
            .map_err(|_| ReviewDagError::Invariant("observation count overflow".to_owned()))?;
        let values: Vec<_> = states.values().cloned().collect();
        self.memo(
            DagNodeKey::PrismaCounter {
                counter_name: "screening_frontier".to_owned(),
            },
            dependencies,
            || {
                Ok(searchright_prisma::living_screening_counts(
                    observations,
                    proposed_duplicates,
                    &values,
                )?)
            },
        )
    }
}

/// Hash every record field except its source-receipt reference.
///
/// Provider metadata, native identities and URLs stay meaningful by default.
pub fn record_content_fingerprint(record: &BibliographicRecord) -> Result<String, ReviewDagError> {
    record.validate()?;
    let mut value = serde_json::to_value(record)?;
    if let Value::Object(fields) = &mut value {
        fields.remove("source_receipt_id");
    }
    fingerprint(&value)
}

/// Hash one complete criterion and its role, independent of unrelated rules.
pub fn criterion_fingerprint(
    eligibility: &EligibilitySet,
    id: &str,
) -> Result<String, ReviewDagError> {
    eligibility.validate()?;
    if let Some(criterion) = eligibility
        .include
        .iter()
        .find(|criterion| criterion.id == id)
    {
        fingerprint(&("include", criterion))
    } else if let Some(criterion) = eligibility
        .exclude
        .iter()
        .find(|criterion| criterion.id == id)
    {
        fingerprint(&("exclude", criterion))
    } else {
        Err(ReviewDagError::UnknownCriterion(id.to_owned()))
    }
}

fn criteria(input: &ReviewRevision) -> Vec<(&'static str, &EligibilityCriterion)> {
    input
        .eligibility
        .include
        .iter()
        .map(|criterion| ("include", criterion))
        .chain(
            input
                .eligibility
                .exclude
                .iter()
                .map(|criterion| ("exclude", criterion)),
        )
        .collect()
}

fn input_fingerprints(
    input: &ReviewRevision,
    policy: &ScreeningPolicy,
) -> Result<BTreeMap<DagNodeKey, String>, ReviewDagError> {
    let mut inputs = BTreeMap::new();
    inputs.insert(DagNodeKey::ScreeningPolicy, fingerprint(policy)?);
    let mut schedule: Vec<_> = criteria(input)
        .into_iter()
        .filter(|(_, criterion)| criterion.stage != ScreeningStage::FullText)
        .map(|(_, criterion)| (criterion.priority, &criterion.id))
        .collect();
    schedule.sort();
    inputs.insert(DagNodeKey::EligibilitySchedule, fingerprint(&schedule)?);
    for record in &input.observations {
        inputs.insert(
            DagNodeKey::SourceObservation {
                observation_id: record.record_id.clone(),
            },
            fingerprint(record)?,
        );
    }
    for (role, criterion) in criteria(input) {
        inputs.insert(
            DagNodeKey::EligibilityCriterion {
                criterion_id: criterion.id.clone(),
            },
            fingerprint(&(role, criterion))?,
        );
    }
    for recorded in &input.recorded_decisions {
        inputs.insert(
            DagNodeKey::RecordedDecision {
                decision_id: recorded.decision.decision_id.clone(),
            },
            fingerprint(recorded)?,
        );
    }
    for study in &input.study_graph.studies {
        let reports: Vec<_> = input
            .study_graph
            .reports
            .iter()
            .filter(|report| study.report_ids.contains(&report.report_id))
            .collect();
        let links: Vec<_> = input
            .study_graph
            .links
            .iter()
            .filter(|link| {
                link.to_id == study.study_id
                    || link.from_id == study.study_id
                    || study.report_ids.contains(&link.from_id)
                    || study.report_ids.contains(&link.to_id)
            })
            .collect();
        inputs.insert(
            DagNodeKey::StudyLinkage {
                study_id: study.study_id.clone(),
            },
            fingerprint(&(study, reports, links))?,
        );
    }
    Ok(inputs)
}

fn canonical_revision(input: &ReviewRevision) -> ReviewRevision {
    let mut result = input.clone();
    result
        .observations
        .sort_by(|left, right| left.record_id.cmp(&right.record_id));
    result
        .eligibility
        .include
        .sort_by(|left, right| left.id.cmp(&right.id));
    result
        .eligibility
        .exclude
        .sort_by(|left, right| left.id.cmp(&right.id));
    result
        .recorded_decisions
        .sort_by(|left, right| left.decision.decision_id.cmp(&right.decision.decision_id));
    result
        .study_graph
        .reports
        .sort_by(|left, right| left.report_id.cmp(&right.report_id));
    result
        .study_graph
        .studies
        .sort_by(|left, right| left.study_id.cmp(&right.study_id));
    result
        .study_graph
        .links
        .sort_by(|left, right| left.link_id.cmp(&right.link_id));
    for report in &mut result.study_graph.reports {
        report.record_ids.sort();
    }
    for study in &mut result.study_graph.studies {
        study.report_ids.sort();
    }
    result
}

fn cluster_topology(
    records: &[BibliographicRecord],
    result: &DedupResult,
) -> Result<BTreeMap<String, ReviewCluster>, ReviewDagError> {
    let mut clusters = BTreeMap::new();
    let mut members = BTreeSet::new();
    let known: BTreeSet<&str> = records
        .iter()
        .map(|record| record.record_id.as_str())
        .collect();
    let mut representatives = BTreeSet::new();
    for cluster in &result.clusters {
        if cluster.cluster_id.trim().is_empty()
            || cluster.record_ids.len() < 2
            || !cluster
                .record_ids
                .contains(&cluster.representative_record_id)
        {
            return Err(ReviewDagError::Invariant(
                "invalid duplicate component".to_owned(),
            ));
        }
        for record_id in &cluster.record_ids {
            if !known.contains(record_id.as_str()) || !members.insert(record_id.clone()) {
                return Err(ReviewDagError::Invariant(
                    "invalid duplicate member partition".to_owned(),
                ));
            }
        }
        representatives.insert(cluster.representative_record_id.clone());
        if clusters
            .insert(
                cluster.cluster_id.clone(),
                ReviewCluster {
                    cluster_id: cluster.cluster_id.clone(),
                    record_ids: cluster.record_ids.clone(),
                    representative_record_id: cluster.representative_record_id.clone(),
                    content_sha256: String::new(),
                },
            )
            .is_some()
        {
            return Err(ReviewDagError::Invariant(
                "duplicate component identity".to_owned(),
            ));
        }
    }
    for record in records
        .iter()
        .filter(|record| !members.contains(&record.record_id))
    {
        let cluster_id = format!("record:{}", record.record_id);
        representatives.insert(record.record_id.clone());
        if clusters
            .insert(
                cluster_id.clone(),
                ReviewCluster {
                    cluster_id,
                    record_ids: vec![record.record_id.clone()],
                    representative_record_id: record.record_id.clone(),
                    content_sha256: String::new(),
                },
            )
            .is_some()
        {
            return Err(ReviewDagError::Invariant(
                "duplicate component identity".to_owned(),
            ));
        }
    }
    let retained: BTreeSet<String> = result.retained_record_ids.iter().cloned().collect();
    let proposed_duplicates = records
        .len()
        .checked_sub(clusters.len())
        .and_then(|count| u64::try_from(count).ok());
    if known.len() != records.len()
        || retained.len() != result.retained_record_ids.len()
        || retained != representatives
        || proposed_duplicates != Some(result.proposed_duplicate_count)
    {
        return Err(ReviewDagError::Invariant(
            "inconsistent duplicate partition summary".to_owned(),
        ));
    }
    Ok(clusters)
}

fn fingerprint<T: Serialize>(value: &T) -> Result<String, ReviewDagError> {
    let bytes = serde_json::to_vec(&canonical_json(serde_json::to_value(value)?))?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn canonical_json(value: Value) -> Value {
    match value {
        Value::Object(fields) => {
            let ordered: BTreeMap<_, _> = fields
                .into_iter()
                .map(|(key, value)| (key, canonical_json(value)))
                .collect();
            Value::Object(ordered.into_iter().collect())
        }
        Value::Array(values) => Value::Array(values.into_iter().map(canonical_json).collect()),
        value => value,
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Evaluation failure; the preceding cache and decision history remain unchanged.
#[derive(Debug, thiserror::Error)]
pub enum ReviewDagError {
    /// Invalid supplied contract.
    #[error(transparent)]
    Contract(#[from] searchright_contracts::ContractError),
    /// Existing deduplicator rejected input or policy.
    #[error(transparent)]
    Dedup(#[from] searchright_dedup::DedupError),
    /// Existing screening engine rejected evidence or policy.
    #[error(transparent)]
    Screening(#[from] searchright_screening::ScreeningError),
    /// Existing study engine rejected membership or evidence.
    #[error(transparent)]
    Study(#[from] searchright_study::StudyGraphError),
    /// Partial reporting arithmetic failed.
    #[error(transparent)]
    Prisma(#[from] searchright_prisma::PrismaError),
    /// Canonical serialization failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A revision violated an explicit input boundary.
    #[error("invalid incremental review input: {0}")]
    InvalidInput(String),
    /// Historical evidence was changed, duplicated or omitted.
    #[error("recorded human decision history changed at `{0}`")]
    ChangedDecisionHistory(String),
    /// An observed eligibility version was assigned different content.
    #[error("eligibility version `{0}` was rebound to different criteria")]
    ChangedEligibilityVersion(String),
    /// A demanded source record is absent.
    #[error("unknown demanded record `{0}`")]
    UnknownRecord(String),
    /// A demanded study is absent.
    #[error("unknown demanded study `{0}`")]
    UnknownStudy(String),
    /// A binding request referred to an absent criterion.
    #[error("unknown eligibility criterion `{0}`")]
    UnknownCriterion(String),
    /// Local revision counter overflowed.
    #[error("incremental review revision overflow")]
    RevisionOverflow,
    /// A dependency or count invariant failed closed.
    #[error("incremental review invariant failed: {0}")]
    Invariant(String),
}

#[cfg(test)]
mod tests {
    use searchright_dedup::DuplicateCluster;
    use serde_json::json;

    use super::*;

    // Benign structural fixtures, independent of the identifier-generation algorithm.
    fn partition_fixture() -> Result<(Vec<BibliographicRecord>, DedupResult), serde_json::Error> {
        let records = ["r1", "r2", "r3", "r4"]
            .into_iter()
            .map(|id| {
                serde_json::from_value(json!({
                    "schema_version": searchright_contracts::BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION,
                    "record_id": id, "source_receipt_id": "fixture-receipt", "native_id": id,
                    "kind": "journal_article", "title": format!("Synthetic record {id}")
                }))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result = DedupResult {
            clusters: vec![
                DuplicateCluster {
                    cluster_id: "component-one".to_owned(),
                    representative_record_id: "r1".to_owned(),
                    record_ids: vec!["r1".to_owned(), "r2".to_owned()],
                    evidence: Vec::new(),
                },
                DuplicateCluster {
                    cluster_id: "component-two".to_owned(),
                    representative_record_id: "r3".to_owned(),
                    record_ids: vec!["r3".to_owned(), "r4".to_owned()],
                    evidence: Vec::new(),
                },
            ],
            retained_record_ids: vec!["r1".to_owned(), "r3".to_owned()],
            comparisons: 0,
            proposed_duplicate_count: 2,
        };
        Ok((records, result))
    }

    #[test]
    fn duplicate_component_identity_is_rejected_before_snapshot_construction()
    -> Result<(), Box<dyn std::error::Error>> {
        let (records, mut result) = partition_fixture()?;
        let valid = cluster_topology(&records, &result)?;
        let retained_members: BTreeSet<_> = valid
            .values()
            .flat_map(|cluster| &cluster.record_ids)
            .collect();
        assert_eq!(retained_members.len(), records.len());
        result
            .clusters
            .last_mut()
            .ok_or("fixture component missing")?
            .cluster_id = "component-one".to_owned();
        assert!(cluster_topology(&records, &result).is_err());
        Ok(())
    }

    #[test]
    fn incomplete_or_inconsistent_partitions_are_rejected() -> Result<(), Box<dyn std::error::Error>>
    {
        let (records, result) = partition_fixture()?;
        let mut missing = result.clone();
        missing.clusters.pop();
        assert!(cluster_topology(&records, &missing).is_err());
        let mut unknown = result.clone();
        unknown
            .clusters
            .first_mut()
            .ok_or("fixture component missing")?
            .record_ids
            .push("unknown-record".to_owned());
        assert!(cluster_topology(&records, &unknown).is_err());
        let mut overlap = result.clone();
        overlap
            .clusters
            .last_mut()
            .ok_or("fixture component missing")?
            .record_ids = vec!["r1".to_owned(), "r3".to_owned()];
        assert!(cluster_topology(&records, &overlap).is_err());
        let mut representative = result.clone();
        representative
            .clusters
            .first_mut()
            .ok_or("fixture component missing")?
            .representative_record_id = "r4".to_owned();
        assert!(cluster_topology(&records, &representative).is_err());
        let mut count = result;
        count.proposed_duplicate_count = 3;
        assert!(cluster_topology(&records, &count).is_err());
        Ok(())
    }
}
