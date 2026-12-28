//! Track 41.5 qualification of the pure-Rust living-review DAG against Salsa and DVC.

use searchright_contracts::{
    AgentAuthority, BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord, DecisionValue,
    EligibilityCriterion, EligibilitySet, EvidenceLink, EvidenceRelationship, ExclusionReason,
    RecordIdentifiers, RecordKind, RecordedCriterionDecision, Report, ReviewDemand, ReviewRevision,
    ReviewerKind, SCREENING_POLICY_SCHEMA_VERSION, STUDY_GRAPH_SCHEMA_VERSION, ScreeningDecision,
    ScreeningPolicy, ScreeningRound, ScreeningStage, Study, StudyGraph,
};
use searchright_dedup::DedupConfig;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{IncrementalReviewDag, ReviewDagError, criterion_fingerprint};

const QUALIFICATION_CLAIM_BOUNDARY: &str = "Track 41.5 qualification measures deterministic memo-graph counts (`reused_clean_nodes`, `recomputed_nodes`, `recomputed_unchanged_nodes`, `early_cutoff_nodes`, `full_dedup_pass`) and cold-replay parity over synthetic fixtures; it does not report wall-clock latency or peak RSS, and fresh live source observations are never inferred from cache or optional external DVC artifacts.";

/// Architectural adoption decision for living-review incremental computation and orchestration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LivingRuntimeDecision {
    /// Retain the self-contained pure-Rust `IncrementalReviewDag` baseline.
    RetainBaseline,
    /// Adopt an external tool strictly as an optional external file-stage orchestrator.
    AdoptOptionalExternalOrchestrator,
}

/// Deterministic memo-accounting sample for one transition against cold replay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingWorkloadSample {
    /// Stable identifier for the evaluated living-review transition.
    pub workload_id: String,
    /// Distinct demanded derived nodes served from verified memos.
    pub reused_clean_nodes: usize,
    /// Derived computation bodies executed during the transition.
    pub recomputed_nodes: usize,
    /// Recomputed nodes whose meaningful output digest stayed unchanged.
    pub recomputed_unchanged_nodes: usize,
    /// Demanded downstream computations skipped via early cutoff.
    pub early_cutoff_nodes: usize,
    /// Whether the batch `Deduplicator` pass ran for this transition.
    pub full_dedup_pass: bool,
    /// Whether incremental evaluation matched a fresh cold `IncrementalReviewDag` replay.
    pub matches_cold_replay: bool,
}

/// Multi-criterion qualification record for an external incremental or pipeline candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolQualificationEntry {
    /// Candidate tool or crate name (such as `salsa` or `dvc`).
    pub candidate: String,
    /// Qualification decision for this candidate.
    pub decision: LivingRuntimeDecision,
    /// Assessment of incremental value relative to the pure-Rust baseline.
    pub value_assessment: String,
    /// Assessment of maintenance burden, lockfile stability, and `cargo-vet` posture.
    pub maintenance_and_vet_assessment: String,
    /// Assessment of MSRV compatibility and `#![forbid(unsafe_code)]` safety boundaries.
    pub msrv_and_safety_assessment: String,
    /// Bounded rollback plan if adoption or optional usage is reversed.
    pub rollback_plan: String,
}

/// Complete Track 41.5 qualification report over the living-review baseline and tool candidates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingQualificationReport {
    /// Overall Rust runtime architecture decision for `searchright-living`.
    pub decision: LivingRuntimeDecision,
    /// Deterministic transition samples measured live on `IncrementalReviewDag`.
    pub workloads: Vec<LivingWorkloadSample>,
    /// Structured qualification entries for `salsa` and `dvc`.
    pub evaluations: Vec<ToolQualificationEntry>,
    /// Quantitative conditions that would reopen the qualification decision.
    pub revisit_triggers: Vec<String>,
    /// Explicit claim boundary governing cache usage and live observation semantics.
    pub claim_boundary: String,
}

/// Execute the four deterministic living-review baseline transitions, verify cold-replay parity,
/// and return the Track 41.5 qualification report for `salsa` and `dvc`.
pub fn measure_living_baseline() -> Result<LivingQualificationReport, ReviewDagError> {
    let policy = baseline_policy();
    let mut incremental_dag = IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?;
    let mut revision = initial_revision(&policy)?;
    let mut workloads = Vec::with_capacity(4);

    // 1. Initial baseline wave: 4 synthetic records, 2 criteria, initial human decisions.
    let initial = evaluate_and_compare(
        "initial_baseline_wave",
        &mut incremental_dag,
        &revision,
        &policy,
    )?;
    if !initial.matches_cold_replay {
        return Err(ReviewDagError::Invariant(
            "initial_baseline_wave diverged from cold replay".to_owned(),
        ));
    }
    workloads.push(initial);

    // 2. Provenance receipt refresh: update only `source_receipt_id` on one record.
    let target_record = revision
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r2")
        .ok_or_else(|| {
            ReviewDagError::Invariant("qualification fixture missing record `r2`".to_owned())
        })?;
    "receipt-r2-refreshed".clone_into(&mut target_record.source_receipt_id);
    let provenance_refresh = evaluate_and_compare(
        "provenance_receipt_refresh",
        &mut incremental_dag,
        &revision,
        &policy,
    )?;
    if provenance_refresh.early_cutoff_nodes == 0
        || provenance_refresh.full_dedup_pass
        || !provenance_refresh.matches_cold_replay
    {
        return Err(ReviewDagError::Invariant(
            "provenance_receipt_refresh failed cutoff, dedup-skip, or cold-replay invariant"
                .to_owned(),
        ));
    }
    workloads.push(provenance_refresh);

    // 3. Single-criterion amendment: bump eligibility version and amend criterion `C2`.
    "v2".clone_into(&mut revision.eligibility.version);
    let target_criterion = revision
        .eligibility
        .include
        .iter_mut()
        .find(|criterion| criterion.id == "C2")
        .ok_or_else(|| {
            ReviewDagError::Invariant("qualification fixture missing criterion `C2`".to_owned())
        })?;
    "Explicit amended qualification restriction".clone_into(&mut target_criterion.rule);
    let criterion_amendment = evaluate_and_compare(
        "single_criterion_amendment",
        &mut incremental_dag,
        &revision,
        &policy,
    )?;
    if criterion_amendment.reused_clean_nodes == 0 || !criterion_amendment.matches_cold_replay {
        return Err(ReviewDagError::Invariant(
            "single_criterion_amendment failed clean-reuse or cold-replay invariant".to_owned(),
        ));
    }
    workloads.push(criterion_amendment);

    // 4. Localized record addition: append one new bibliographic record (`r5`).
    revision
        .observations
        .push(synthetic_record("r5", "Epsilon seismic array"));
    let record_addition = evaluate_and_compare(
        "localized_record_addition",
        &mut incremental_dag,
        &revision,
        &policy,
    )?;
    if !record_addition.matches_cold_replay {
        return Err(ReviewDagError::Invariant(
            "localized_record_addition diverged from cold replay".to_owned(),
        ));
    }
    workloads.push(record_addition);

    Ok(LivingQualificationReport {
        decision: LivingRuntimeDecision::RetainBaseline,
        workloads,
        evaluations: tool_evaluations(),
        revisit_triggers: qualification_revisit_triggers(),
        claim_boundary: QUALIFICATION_CLAIM_BOUNDARY.to_owned(),
    })
}

fn evaluate_and_compare(
    workload_id: &str,
    incremental_dag: &mut IncrementalReviewDag,
    revision: &ReviewRevision,
    policy: &ScreeningPolicy,
) -> Result<LivingWorkloadSample, ReviewDagError> {
    let demand = full_demand(revision);
    let (incremental_snapshot, receipt) = incremental_dag.evaluate(revision, &demand)?;
    let mut cold_dag = IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?;
    let (cold_snapshot, cold_receipt) = cold_dag.evaluate(revision, &demand)?;
    let matches_cold_replay = incremental_snapshot == cold_snapshot
        && receipt.state_root_sha256 == cold_receipt.state_root_sha256;

    Ok(LivingWorkloadSample {
        workload_id: workload_id.to_owned(),
        reused_clean_nodes: receipt.reused_clean_nodes,
        recomputed_nodes: receipt.recomputed_nodes.len(),
        recomputed_unchanged_nodes: receipt.recomputed_unchanged_nodes.len(),
        early_cutoff_nodes: receipt.early_cutoff_nodes.len(),
        full_dedup_pass: receipt.full_dedup_pass,
        matches_cold_replay,
    })
}

fn baseline_policy() -> ScreeningPolicy {
    ScreeningPolicy {
        schema_version: SCREENING_POLICY_SCHEMA_VERSION.to_owned(),
        title_abstract_reviewers: 2,
        full_text_reviewers: 2,
        agent_authority: AgentAuthority::AdvisoryOnly,
        minimum_agent_sensitivity: None,
        independent_blinding: true,
        adjudication_rule: "Independent human adjudication".to_owned(),
    }
}

fn synthetic_record(id: &str, title: &str) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: id.to_owned(),
        source_receipt_id: format!("receipt-{id}-1"),
        native_id: format!("native-{id}"),
        kind: RecordKind::JournalArticle,
        identifiers: RecordIdentifiers {
            doi: Some(format!("10.1000/{id}")),
            ..RecordIdentifiers::default()
        },
        title: title.to_owned(),
        abstract_text: Some(format!("Synthetic abstract for {id}")),
        authors: vec![format!("Author {id}")],
        container_title: None,
        publication_year: Some(2026),
        publication_date: None,
        languages: vec!["en".to_owned()],
        subjects: Vec::new(),
        urls: Vec::new(),
        provider_metadata: json!({"fixture": true, "provider": "synthetic"}),
    }
}

fn synthetic_criterion(id: &str, priority: u16) -> EligibilityCriterion {
    EligibilityCriterion {
        id: id.to_owned(),
        domain: "synthetic population".to_owned(),
        rule: format!("Recorded human assessment of {id}"),
        rationale: "Explicit synthetic qualification protocol".to_owned(),
        stage: ScreeningStage::TitleAbstract,
        priority,
    }
}

fn initial_revision(policy: &ScreeningPolicy) -> Result<ReviewRevision, ReviewDagError> {
    let observations = vec![
        synthetic_record("r1", "Alpha pediatric cohort"),
        synthetic_record("r2", "Beta botanical assay"),
        synthetic_record("r3", "Gamma geospatial survey"),
        synthetic_record("r4", "Delta underwater acoustics"),
    ];
    let mut graph = StudyGraph {
        schema_version: STUDY_GRAPH_SCHEMA_VERSION.to_owned(),
        review_id: "review-qualification".to_owned(),
        reports: Vec::new(),
        studies: Vec::new(),
        links: Vec::new(),
    };
    for (study_id, record_ids) in [("study-A", ["r1", "r2"]), ("study-B", ["r3", "r4"])] {
        let mut report_ids = Vec::new();
        for record_id in record_ids {
            let report_id = format!("report-{record_id}");
            report_ids.push(report_id.clone());
            graph.reports.push(Report {
                report_id: report_id.clone(),
                record_ids: vec![record_id.to_owned()],
                title: format!("Synthetic report {record_id}"),
                publication_year: Some(2026),
                doi: None,
                pmid: None,
                registry_ids: Vec::new(),
                retrieval_attempts: Vec::new(),
            });
            graph.links.push(EvidenceLink {
                link_id: format!("link-{record_id}"),
                from_id: report_id,
                to_id: study_id.to_owned(),
                relationship: EvidenceRelationship::ReportOfStudy,
                confidence: 1.0,
                evidence: vec!["Synthetic recorded linkage".to_owned()],
                asserted_by: "fixture-human".to_owned(),
                asserted_at: "2026-12-28T00:00:00Z".to_owned(),
            });
        }
        graph.studies.push(Study {
            study_id: study_id.to_owned(),
            report_ids,
            label: study_id.to_owned(),
            study_design: None,
            registration_ids: Vec::new(),
            notes: Vec::new(),
        });
    }
    let mut revision = ReviewRevision {
        review_id: "review-qualification".to_owned(),
        observations,
        eligibility: EligibilitySet {
            include: vec![synthetic_criterion("C1", 1), synthetic_criterion("C2", 2)],
            exclude: Vec::new(),
            version: "v1".to_owned(),
        },
        recorded_decisions: Vec::new(),
        study_graph: graph,
    };
    append_votes(&mut revision, policy, "r1", "C1", DecisionValue::Exclude)?;
    for record_id in ["r2", "r3", "r4"] {
        for criterion_id in ["C1", "C2"] {
            append_votes(
                &mut revision,
                policy,
                record_id,
                criterion_id,
                DecisionValue::Include,
            )?;
        }
    }
    Ok(revision)
}

fn append_votes(
    revision: &mut ReviewRevision,
    policy: &ScreeningPolicy,
    record_id: &str,
    criterion_id: &str,
    outcome: DecisionValue,
) -> Result<(), ReviewDagError> {
    let mut seed_dag = IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?;
    let (snapshot, _) = seed_dag.evaluate(revision, &ReviewDemand::default())?;
    let cluster = snapshot
        .clusters
        .iter()
        .find(|cluster| cluster.record_ids.iter().any(|id| id == record_id))
        .ok_or_else(|| {
            ReviewDagError::Invariant(format!("qualification cluster missing for `{record_id}`"))
        })?;
    let suffix: String = cluster.content_sha256.chars().take(12).collect();
    let criterion_sha256 = criterion_fingerprint(&revision.eligibility, criterion_id)?;
    for reviewer in ["human-one", "human-two"] {
        let decision = ScreeningDecision {
            decision_id: format!(
                "{record_id}-{criterion_id}-{reviewer}-{}-{suffix}",
                revision.eligibility.version
            ),
            review_id: revision.review_id.clone(),
            subject_id: cluster.cluster_id.clone(),
            round: ScreeningRound::TitleAbstract,
            reviewer_id: reviewer.to_owned(),
            reviewer_kind: ReviewerKind::Human,
            decision: outcome,
            exclusion_reason: if outcome == DecisionValue::Exclude {
                Some(ExclusionReason {
                    reason_id: format!("reason-{criterion_id}"),
                    criterion_id: criterion_id.to_owned(),
                    label: "Synthetic human exclusion reason".to_owned(),
                    evidence: None,
                })
            } else {
                None
            },
            confidence: None,
            decided_at: "2026-12-28T00:00:00Z".to_owned(),
            rationale: "Explicit synthetic recorded human evidence".to_owned(),
            eligibility_version: revision.eligibility.version.clone(),
            agent_provenance: None,
        };
        revision.recorded_decisions.push(RecordedCriterionDecision {
            criterion_id: criterion_id.to_owned(),
            criterion_sha256: criterion_sha256.clone(),
            cluster_content_sha256: cluster.content_sha256.clone(),
            decision,
        });
    }
    Ok(())
}

fn full_demand(input: &ReviewRevision) -> ReviewDemand {
    ReviewDemand {
        record_ids: Vec::new(),
        study_ids: input
            .study_graph
            .studies
            .iter()
            .map(|study| study.study_id.clone())
            .collect(),
        screening_counts: true,
    }
}

fn tool_evaluations() -> Vec<ToolQualificationEntry> {
    vec![
        ToolQualificationEntry {
            candidate: "salsa".to_owned(),
            decision: LivingRuntimeDecision::RetainBaseline,
            value_assessment: "The existing ~1k LOC self-contained `IncrementalReviewDag` in `searchright-living` already delivers demand-driven evaluation, early cutoff on provenance-only refreshes, selective criterion-amendment invalidation, exact `IncrementalUpdateReceipt` work accounting, and transactional copy-on-write rollback with full cold-replay parity. Adopting `salsa` does not eliminate the batch `Deduplicator` pass on changed corpora without incremental pair-blocking."
                .to_owned(),
            maintenance_and_vet_assessment: "`Cargo.lock` and all `Cargo.toml` manifests are frozen under `cargo-vet` governance (`SR-20261226-232`). Adding `salsa` introduces proc-macro crates (`salsa-macros`), `dashmap`/concurrent slab dependencies, and rapid upstream API/GC churn (`salsa` 0.x/2022 revisions), expanding the unreviewed `cargo-vet` `safe-to-deploy` graph without solving an unmet runtime need."
                .to_owned(),
            msrv_and_safety_assessment: "Workspace crates pin `rust-version = \"1.97.1\"` (`edition = \"2024\"`) while neutral shared contracts pin `1.88` and enforce `#![forbid(unsafe_code)]`. `salsa` and its concurrent memo tables rely on internal `unsafe` synchronization and proc-macro expansion that complicate auditing and MSRV stability relative to zero-macro, `#![forbid(unsafe_code)]` Rust."
                .to_owned(),
            rollback_plan: "No rollback required because `salsa` is not added to `Cargo.toml` or `Cargo.lock`. If a future Track 41 extension ever trialed `salsa` behind an isolated workspace feature, reverting would delete the adapter module while keeping `IncrementalReviewDag`, `ReviewRevision`, `ReviewDemand`, and `IncrementalUpdateReceipt` intact."
                .to_owned(),
        },
        ToolQualificationEntry {
            candidate: "dvc".to_owned(),
            decision: LivingRuntimeDecision::AdoptOptionalExternalOrchestrator,
            value_assessment: "Useful strictly as an optional external file-stage orchestrator (for example, reproducing offline corpus-export or benchmark pipelines via external `dvc.yaml` stages) without coupling Rust crates or runtime review workflows to Python/CLI tooling. Cached DVC stage artifacts can only re-run deterministic downstream transforms on already-captured snapshots; fresh live source observations are never inferred from cache."
                .to_owned(),
            maintenance_and_vet_assessment: "`dvc` is never added as a Rust crate dependency, leaving `Cargo.toml` and `Cargo.lock` untouched under `SR-20261226-232`. Any optional external `dvc.yaml` pipeline remains non-authoritative relative to Searchright's CLI, `LivingUpdateRun` lineage, and `IncrementalReviewDag` receipts."
                .to_owned(),
            msrv_and_safety_assessment: "Zero impact on Rust MSRV (`1.97.1` workspace / `1.88` neutral contracts) or `#![forbid(unsafe_code)]` because `dvc` runs purely out-of-process as an optional external orchestrator and never enters Rust compilation, `searchright-living`, or `evidence-search-core`."
                .to_owned(),
            rollback_plan: "Because Searchright's Rust crates and canonical contracts do not depend on `dvc`, rollback consists solely of removing optional external `dvc.yaml` / `.dvc` metadata files and running `searchright` CLI / `cargo test --locked -p searchright-living` directly."
                .to_owned(),
        },
    ]
}

fn qualification_revisit_triggers() -> Vec<String> {
    vec![
        "Living-review corpora exceed 50,000 retained observations or 1,000 concurrent screening clusters in production measurements and incremental `Deduplicator` blocking plus `IncrementalReviewDag` transactional cloning breaches interactive latency or peak RSS SLOs.".to_owned(),
        "Real multi-wave living-review workloads exhibit > 35% derived-node recomputation across localized single-record or single-criterion updates despite incremental deduplication blocking.".to_owned(),
        "A pure-Rust incremental query engine (or future `salsa` release) passes `cargo-vet` `safe-to-deploy` review, preserves `#![forbid(unsafe_code)]` at the `searchright-living` boundary, compiles cleanly under workspace MSRV `1.97.1`, and preserves deterministic `IncrementalUpdateReceipt` cutoff accounting and atomic rollback.".to_owned(),
        "External corpus-pipeline governance requires mandatory cross-team file-stage orchestration beyond optional local `dvc` stages without compromising the rule that fresh live source observations are never inferred from cache.".to_owned(),
    ]
}
