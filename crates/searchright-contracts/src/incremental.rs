//! Candidate, derived incremental-review projections.
//!
//! These additive source types do not change frozen persisted contracts. They
//! confer no authority to amend a protocol, remove duplicates or exclude records.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{BibliographicRecord, EligibilitySet, RetrievalStatus, ScreeningDecision, StudyGraph};

/// Stable address of an input or demanded derived computation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DagNodeKey {
    /// Full source record, including its source-receipt reference.
    SourceObservation {
        /// Stable source observation identity.
        observation_id: String,
    },
    /// Candidate component or singleton with meaningful record content.
    DedupCluster {
        /// Candidate component identity.
        cluster_id: String,
    },
    /// One criterion, including its inclusion/exclusion role.
    EligibilityCriterion {
        /// Operational criterion identity.
        criterion_id: String,
    },
    /// Ordered applicable criterion identities and priorities.
    EligibilitySchedule,
    /// Policy under which human evidence is replayed.
    ScreeningPolicy,
    /// Immutable human evidence with explicit content bindings.
    RecordedDecision {
        /// Immutable human-evidence identity.
        decision_id: String,
    },
    /// Criterion outcome for a candidate screening unit.
    ScreeningCell {
        /// Candidate component identity.
        cluster_id: String,
        /// Operational criterion identity.
        criterion_id: String,
    },
    /// Derived screening readiness; never a new canonical decision.
    RecordDecision {
        /// Candidate component identity.
        cluster_id: String,
    },
    /// Supplied, evidence-bearing study/report membership.
    StudyLinkage {
        /// Existing study identity.
        study_id: String,
    },
    /// Screening frontier of already linked reports.
    StudyGroup {
        /// Existing study identity.
        study_id: String,
    },
    /// Partial reporting projection; not a complete PRISMA flow.
    PrismaCounter {
        /// Partial reporting projection name.
        counter_name: String,
    },
}

/// Content-addressed memo metadata; revision numbers are local to a DAG instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NodeMemoEntry {
    /// Computation address.
    pub node_key: DagNodeKey,
    /// Exact demanded upstream keys and meaningful output hashes.
    pub input_dependencies: Vec<(DagNodeKey, String)>,
    /// Hash of the computed value, excluding cache bookkeeping.
    pub output_sha256: String,
    /// Last revision in which dependencies were verified.
    pub last_verified_revision: u64,
    /// Last revision in which meaningful output changed.
    pub last_changed_revision: u64,
}

/// Evidence about actual evaluation work; not a wall-time savings metric.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct IncrementalUpdateReceipt {
    /// Monotonic local revision.
    pub revision: u64,
    /// Canonical fingerprint of all supplied inputs and configuration.
    pub input_sha256: String,
    /// New, changed or removed inputs, including provenance changes.
    pub dirty_input_keys: Vec<DagNodeKey>,
    /// Derived computation bodies executed; input hashing is counted separately.
    pub recomputed_nodes: Vec<DagNodeKey>,
    /// Recomputed nodes whose meaningful output did not change.
    pub recomputed_unchanged_nodes: Vec<DagNodeKey>,
    /// Demanded downstream computations skipped after an unchanged upstream output.
    ///
    /// These are verified memo hits, disjoint from `recomputed_nodes`. Unrelated
    /// clean memo hits are counted only in `reused_clean_nodes`.
    pub early_cutoff_nodes: Vec<DagNodeKey>,
    /// Distinct demanded derived nodes served from verified memos.
    pub reused_clean_nodes: usize,
    /// Observations fingerprinted during input preparation.
    pub observations_fingerprinted: usize,
    /// Whether the existing batch deduplicator ran.
    pub full_dedup_pass: bool,
    /// Actual pair comparisons; zero when the batch result was reusable.
    pub dedup_pair_comparisons: u64,
    /// Requested projection hash, including its separate provenance root.
    pub state_root_sha256: String,
}

/// Original human evidence bound to the complete criterion and cluster assessed.
///
/// Historical mismatches remain in the ledger and cannot supply current outcomes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RecordedCriterionDecision {
    /// Stable criterion identity.
    pub criterion_id: String,
    /// Criterion content and inclusion/exclusion-role fingerprint.
    pub criterion_sha256: String,
    /// Fingerprint of all assessed cluster members' meaningful content.
    pub cluster_content_sha256: String,
    /// Unmodified recorded human decision.
    pub decision: ScreeningDecision,
}

/// Complete supplied inputs for one derived revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewRevision {
    /// Review identity, fixed for the lifetime of a DAG instance.
    pub review_id: String,
    /// Current observations retaining source-receipt references.
    pub observations: Vec<BibliographicRecord>,
    /// Explicitly supplied rules; the DAG never edits them.
    pub eligibility: EligibilitySet,
    /// Append-only human evidence, including stale historical entries.
    pub recorded_decisions: Vec<RecordedCriterionDecision>,
    /// Existing report/study linkage, never inferred by the DAG.
    pub study_graph: StudyGraph,
}

/// Demand roots; undemanded screening cells and studies are not evaluated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewDemand {
    /// Query the clusters containing these record identities.
    pub record_ids: Vec<String>,
    /// Query the frontier of these existing study groups.
    pub study_ids: Vec<String>,
    /// Query every current cluster and partial screening counts.
    pub screening_counts: bool,
}

/// Existing deduplicator's candidate component; no source record is deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewCluster {
    /// Existing duplicate-cluster key or namespaced singleton identity.
    pub cluster_id: String,
    /// Sorted source-record identities.
    pub record_ids: Vec<String>,
    /// Representative selected by the existing deduplicator.
    pub representative_record_id: String,
    /// All member content, excluding only source-receipt references.
    pub content_sha256: String,
}

/// Consensus projection of recorded human evidence for one criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CriterionOutcome {
    /// Too few independent human decisions.
    Pending,
    /// Human disagreement awaiting adjudication.
    Conflict,
    /// Recorded human uncertainty.
    Unclear,
    /// Required humans agree the criterion permits progression.
    Satisfied,
    /// Required humans agree on exclusion under the criterion.
    NotSatisfied,
}

/// Cell outcome and the exact current human evidence used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CriterionScreeningState {
    /// Replayed outcome.
    pub outcome: CriterionOutcome,
    /// Sorted identities of the matching human evidence.
    pub decision_ids: Vec<String>,
}

/// Derived title/abstract readiness; never final study inclusion authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScreeningDisposition {
    /// Current human evidence or adjudication is required.
    Pending,
    /// All applicable criteria have current agreeing progression evidence.
    Eligible,
    /// An applicable criterion has current agreeing exclusion evidence.
    Excluded,
}

/// Readiness of one candidate screening unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClusterScreeningState {
    /// Assessed cluster.
    pub cluster_id: String,
    /// Derived readiness.
    pub disposition: ScreeningDisposition,
    /// Criteria requiring review; empty for a valid decisive exclusion.
    pub pending_criterion_ids: Vec<String>,
    /// Current human-backed criterion supporting exclusion, if any.
    pub decisive_criterion_id: Option<String>,
    /// Exact human evidence supporting this projection.
    pub decision_ids: Vec<String>,
}

/// Current position of an already linked report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportScreeningFrontier {
    /// Existing report identity.
    pub report_id: String,
    /// Conservative readiness across all linked source records.
    pub screening: ScreeningDisposition,
    /// Latest recorded retrieval status; no retrieval is performed.
    pub retrieval: RetrievalStatus,
}

/// Projection of existing study membership; no relationships are inferred.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudyScreeningFrontier {
    /// Existing study identity.
    pub study_id: String,
    /// Sorted report frontiers.
    pub reports: Vec<ReportScreeningFrontier>,
}

/// Partial counters, intentionally distinct from a completed PRISMA flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LivingScreeningCounts {
    /// Retained source observations.
    pub observations: u64,
    /// Potential duplicate records; these have not been removed.
    pub proposed_duplicate_records: u64,
    /// Candidate clusters and singletons considered as screening units.
    pub screening_units: u64,
    /// Units requiring current evidence or adjudication.
    pub pending_units: u64,
    /// Units with current human progression evidence for every criterion.
    pub eligible_units: u64,
    /// Units with current human exclusion evidence.
    pub excluded_units: u64,
}

/// Requested derived state, separate from canonical decisions and immutable runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReviewDagSnapshot {
    /// Review identity.
    pub review_id: String,
    /// Full observation hash, retained even after semantic early cutoff.
    pub provenance_sha256: String,
    /// Full eligibility-contract hash, including declared version.
    pub eligibility_sha256: String,
    /// Current candidate topology retaining every source identity.
    pub clusters: Vec<ReviewCluster>,
    /// Demanded outcomes, sorted by cluster identity.
    pub screening: Vec<ClusterScreeningState>,
    /// Demanded study frontiers, sorted by identity.
    pub studies: Vec<StudyScreeningFrontier>,
    /// Present only when partial reporting counts were demanded.
    pub screening_counts: Option<LivingScreeningCounts>,
}
