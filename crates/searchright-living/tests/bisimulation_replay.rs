//! Explicit synthetic human evidence; no sealed labels or live human decisions.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::{
    AgentAuthority, BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord,
    ClusterScreeningState, DagNodeKey, DecisionValue, EligibilityCriterion, EligibilitySet,
    EvidenceLink, EvidenceRelationship, ExclusionReason, IncrementalUpdateReceipt,
    RecordIdentifiers, RecordKind, RecordedCriterionDecision, Report, ReviewDagSnapshot,
    ReviewDemand, ReviewRevision, ReviewerKind, SCREENING_POLICY_SCHEMA_VERSION,
    STUDY_GRAPH_SCHEMA_VERSION, ScreeningDecision, ScreeningDisposition, ScreeningPolicy,
    ScreeningRound, ScreeningStage, Study, StudyGraph,
};
use searchright_dedup::{DedupConfig, Deduplicator};
use searchright_living::{IncrementalReviewDag, ReviewDagError, criterion_fingerprint};
use searchright_screening::{ScreeningBoard, ScreeningStatus, is_exclusion_decision};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn policy() -> ScreeningPolicy {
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

fn dag() -> TestResult<IncrementalReviewDag> {
    Ok(IncrementalReviewDag::new(DedupConfig::default(), policy())?)
}

fn record(id: &str, title: &str) -> BibliographicRecord {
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

fn criterion(id: &str, priority: u16) -> EligibilityCriterion {
    EligibilityCriterion {
        id: id.to_owned(),
        domain: "synthetic population".to_owned(),
        rule: format!("Recorded human assessment of {id}"),
        rationale: "Explicit synthetic protocol".to_owned(),
        stage: ScreeningStage::TitleAbstract,
        priority,
    }
}

fn full_demand(input: &ReviewRevision) -> ReviewDemand {
    ReviewDemand {
        study_ids: input
            .study_graph
            .studies
            .iter()
            .map(|study| study.study_id.clone())
            .collect(),
        screening_counts: true,
        ..ReviewDemand::default()
    }
}

fn fixture() -> TestResult<ReviewRevision> {
    let observations = vec![
        record("r1", "Alpha pediatric cohort"),
        record("r2", "Beta botanical assay"),
        record("r3", "Gamma geospatial survey"),
    ];
    let mut graph = StudyGraph {
        schema_version: STUDY_GRAPH_SCHEMA_VERSION.to_owned(),
        review_id: "review-fixture".to_owned(),
        reports: Vec::new(),
        studies: Vec::new(),
        links: Vec::new(),
    };
    for (study_id, record_ids) in [("study-A", vec!["r1", "r2"]), ("study-B", vec!["r3"])] {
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
                asserted_at: "2026-12-16T00:00:00Z".to_owned(),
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
    let mut input = ReviewRevision {
        review_id: "review-fixture".to_owned(),
        observations,
        eligibility: EligibilitySet {
            include: vec![criterion("C1", 1), criterion("C2", 2)],
            exclude: Vec::new(),
            version: "v1".to_owned(),
        },
        recorded_decisions: Vec::new(),
        study_graph: graph,
    };
    append_votes(&mut input, "r1", "C1", "exclude")?;
    for record_id in ["r2", "r3"] {
        for criterion_id in ["C1", "C2"] {
            append_votes(&mut input, record_id, criterion_id, "include")?;
        }
    }
    Ok(input)
}

// The outcome is explicitly supplied by a synthetic fixture, never by the DAG.
fn append_votes(
    input: &mut ReviewRevision,
    record_id: &str,
    criterion_id: &str,
    outcome: &str,
) -> TestResult {
    let (snapshot, _) = dag()?.evaluate(input, &ReviewDemand::default())?;
    let cluster = snapshot
        .clusters
        .iter()
        .find(|cluster| cluster.record_ids.iter().any(|id| id == record_id))
        .ok_or("fixture cluster missing")?;
    let suffix: String = cluster.content_sha256.chars().take(12).collect();
    for reviewer in ["human-one", "human-two"] {
        let decision = ScreeningDecision {
            decision_id: format!(
                "{record_id}-{criterion_id}-{reviewer}-{}-{suffix}",
                input.eligibility.version
            ),
            review_id: input.review_id.clone(),
            subject_id: cluster.cluster_id.clone(),
            round: ScreeningRound::TitleAbstract,
            reviewer_id: reviewer.to_owned(),
            reviewer_kind: ReviewerKind::Human,
            decision: serde_json::from_value(json!(outcome))?,
            exclusion_reason: if outcome == "exclude" {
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
            decided_at: "2026-12-16T00:00:00Z".to_owned(),
            rationale: "Explicit synthetic recorded human evidence".to_owned(),
            eligibility_version: input.eligibility.version.clone(),
            agent_provenance: None,
        };
        input.recorded_decisions.push(RecordedCriterionDecision {
            criterion_id: criterion_id.to_owned(),
            criterion_sha256: criterion_fingerprint(&input.eligibility, criterion_id)?,
            cluster_content_sha256: cluster.content_sha256.clone(),
            decision,
        });
    }
    Ok(())
}

fn state<'a>(
    snapshot: &'a ReviewDagSnapshot,
    record_id: &str,
) -> TestResult<&'a ClusterScreeningState> {
    let cluster = snapshot
        .clusters
        .iter()
        .find(|cluster| cluster.record_ids.iter().any(|id| id == record_id))
        .ok_or("snapshot cluster missing")?;
    Ok(snapshot
        .screening
        .iter()
        .find(|state| state.cluster_id == cluster.cluster_id)
        .ok_or("snapshot state missing")?)
}

// Eager independent oracle: run the real deduplicator and every ScreeningBoard
// from scratch; do not use a DAG memo or the criterion replay adapter.
fn assert_replay_equivalent(
    input: &ReviewRevision,
    actual: &ReviewDagSnapshot,
    receipt: &IncrementalUpdateReceipt,
) -> TestResult {
    let recomputed: BTreeSet<_> = receipt.recomputed_nodes.iter().collect();
    assert!(
        receipt
            .early_cutoff_nodes
            .iter()
            .all(|key| !recomputed.contains(key))
    );
    assert!(
        receipt
            .recomputed_unchanged_nodes
            .iter()
            .all(|key| recomputed.contains(key))
    );
    let (cold, cold_receipt) = dag()?.evaluate(input, &full_demand(input))?;
    assert_eq!(actual, &cold);
    assert_eq!(receipt.state_root_sha256, cold_receipt.state_root_sha256);
    let mut observations = input.observations.clone();
    observations.sort_by(|left, right| left.record_id.cmp(&right.record_id));
    let dedup = Deduplicator::new(DedupConfig::default())?.cluster(&observations)?;
    let mut expected_members = BTreeMap::new();
    let mut expected_representatives = BTreeMap::new();
    let mut duplicate_members = BTreeSet::new();
    for cluster in &dedup.clusters {
        duplicate_members.extend(cluster.record_ids.iter().cloned());
        expected_members.insert(cluster.cluster_id.clone(), cluster.record_ids.clone());
        expected_representatives.insert(
            cluster.cluster_id.clone(),
            cluster.representative_record_id.clone(),
        );
    }
    for observation in &observations {
        if !duplicate_members.contains(&observation.record_id) {
            expected_representatives.insert(
                format!("record:{}", observation.record_id),
                observation.record_id.clone(),
            );
            expected_members.insert(
                format!("record:{}", observation.record_id),
                vec![observation.record_id.clone()],
            );
        }
    }
    assert_eq!(
        actual
            .clusters
            .iter()
            .map(|cluster| (cluster.cluster_id.clone(), cluster.record_ids.clone()))
            .collect::<BTreeMap<_, _>>(),
        expected_members
    );
    assert_eq!(
        actual
            .clusters
            .iter()
            .map(|cluster| {
                (
                    cluster.cluster_id.clone(),
                    cluster.representative_record_id.clone(),
                )
            })
            .collect::<BTreeMap<_, _>>(),
        expected_representatives
    );
    let mut expected_states = Vec::new();
    let mut record_states = BTreeMap::new();
    let mut rules: Vec<_> = input
        .eligibility
        .include
        .iter()
        .chain(&input.eligibility.exclude)
        .filter(|rule| rule.stage != ScreeningStage::FullText)
        .collect();
    rules.sort_by(|left, right| (left.priority, &left.id).cmp(&(right.priority, &right.id)));
    for cluster in &actual.clusters {
        let mut member_hashes = Vec::new();
        for record_id in &cluster.record_ids {
            let observation = observations
                .iter()
                .find(|record| &record.record_id == record_id)
                .ok_or("oracle member missing")?;
            let mut value = serde_json::to_value(observation)?;
            value
                .as_object_mut()
                .ok_or("record not an object")?
                .remove("source_receipt_id");
            member_hashes.push((record_id, digest(&value)?));
        }
        assert_eq!(cluster.content_sha256, digest(&member_hashes)?);
        let mut exclusions = Vec::new();
        let mut pending = Vec::new();
        let mut included_evidence = Vec::new();
        for criterion in &rules {
            let criterion_hash = criterion_fingerprint(&input.eligibility, &criterion.id)?;
            let mut board = ScreeningBoard::new(policy())?;
            let mut evidence_ids = Vec::new();
            for recorded in &input.recorded_decisions {
                if recorded.decision.subject_id == cluster.cluster_id
                    && recorded.criterion_id == criterion.id
                    && recorded.criterion_sha256 == criterion_hash
                    && recorded.cluster_content_sha256 == cluster.content_sha256
                {
                    board.submit(recorded.decision.clone())?;
                    evidence_ids.push(recorded.decision.decision_id.clone());
                }
            }
            match board.status(&cluster.cluster_id, ScreeningRound::TitleAbstract) {
                ScreeningStatus::Consensus(value) if is_exclusion_decision(value) => {
                    exclusions.push((criterion.id.clone(), evidence_ids));
                }
                ScreeningStatus::Consensus(DecisionValue::Include) => {
                    included_evidence.extend(evidence_ids);
                }
                _ => pending.push(criterion.id.clone()),
            }
        }
        let mut expected = if let Some((criterion_id, ids)) = exclusions.first() {
            ClusterScreeningState {
                cluster_id: cluster.cluster_id.clone(),
                disposition: ScreeningDisposition::Excluded,
                pending_criterion_ids: Vec::new(),
                decisive_criterion_id: Some(criterion_id.clone()),
                decision_ids: ids.clone(),
            }
        } else {
            ClusterScreeningState {
                cluster_id: cluster.cluster_id.clone(),
                disposition: if pending.is_empty() {
                    ScreeningDisposition::Eligible
                } else {
                    ScreeningDisposition::Pending
                },
                pending_criterion_ids: pending,
                decisive_criterion_id: None,
                decision_ids: included_evidence,
            }
        };
        expected.decision_ids.sort();
        for record_id in &cluster.record_ids {
            record_states.insert(record_id.clone(), expected.disposition);
        }
        expected_states.push(expected);
    }
    assert_eq!(actual.screening, expected_states);
    let counts = searchright_prisma::living_screening_counts(
        u64::try_from(observations.len())?,
        dedup.proposed_duplicate_count,
        &expected_states,
    )?;
    assert_eq!(actual.screening_counts.as_ref(), Some(&counts));
    let mut studies = Vec::new();
    for study in &input.study_graph.studies {
        let reports: Vec<_> = input
            .study_graph
            .reports
            .iter()
            .filter(|report| study.report_ids.contains(&report.report_id))
            .cloned()
            .collect();
        studies.push(searchright_study::study_screening_frontier(
            study,
            &reports,
            &record_states,
        )?);
    }
    studies.sort_by(|left, right| left.study_id.cmp(&right.study_id));
    assert_eq!(actual.studies, studies);
    Ok(())
}

fn digest(value: &impl Serialize) -> TestResult<String> {
    let bytes = serde_json::to_vec(&ordered_json(serde_json::to_value(value)?))?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn ordered_json(value: Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, ordered_json(value)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.into_iter().map(ordered_json).collect()),
        value => value,
    }
}

#[test]
fn provenance_refresh_cuts_off_screening_but_updates_provenance() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    let (before, _) = engine.evaluate(&input, &demand)?;
    let key = DagNodeKey::DedupCluster {
        cluster_id: "record:r2".to_owned(),
    };
    let old_changed = engine
        .memos()
        .get(&key)
        .ok_or("memo missing")?
        .last_changed_revision;
    input
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r2")
        .ok_or("record missing")?
        .source_receipt_id = "receipt-r2-refreshed".to_owned();
    let (after, receipt) = engine.evaluate(&input, &demand)?;
    assert_ne!(before.provenance_sha256, after.provenance_sha256);
    assert_eq!(before.screening, after.screening);
    assert_eq!(before.studies, after.studies);
    assert_eq!(before.screening_counts, after.screening_counts);
    assert_eq!(receipt.recomputed_nodes, vec![key.clone()]);
    assert_eq!(receipt.recomputed_unchanged_nodes, vec![key.clone()]);
    assert_eq!(
        receipt.early_cutoff_nodes,
        vec![
            DagNodeKey::ScreeningCell {
                cluster_id: "record:r2".to_owned(),
                criterion_id: "C1".to_owned(),
            },
            DagNodeKey::ScreeningCell {
                cluster_id: "record:r2".to_owned(),
                criterion_id: "C2".to_owned(),
            },
            DagNodeKey::RecordDecision {
                cluster_id: "record:r2".to_owned(),
            },
            DagNodeKey::StudyGroup {
                study_id: "study-A".to_owned(),
            },
            DagNodeKey::PrismaCounter {
                counter_name: "screening_frontier".to_owned(),
            },
        ]
    );
    assert!(!receipt.full_dedup_pass);
    assert_eq!(receipt.dedup_pair_comparisons, 0);
    assert_eq!(
        receipt.dirty_input_keys,
        vec![DagNodeKey::SourceObservation {
            observation_id: "r2".to_owned()
        }]
    );
    let memo = engine.memos().get(&key).ok_or("memo missing")?;
    assert_eq!(memo.last_changed_revision, old_changed);
    assert_eq!(memo.last_verified_revision, receipt.revision);
    assert_replay_equivalent(&input, &after, &receipt)?;
    let (unchanged, clean_receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(after, unchanged);
    assert!(clean_receipt.recomputed_nodes.is_empty());
    assert!(clean_receipt.recomputed_unchanged_nodes.is_empty());
    assert!(clean_receipt.early_cutoff_nodes.is_empty());
    assert!(clean_receipt.reused_clean_nodes > 0);
    Ok(())
}

#[test]
fn cutoff_receipt_excludes_newly_demanded_and_undemanded_computations() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    engine.evaluate(
        &input,
        &ReviewDemand {
            record_ids: vec!["r3".to_owned()],
            ..ReviewDemand::default()
        },
    )?;
    input
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r2")
        .ok_or("record missing")?
        .source_receipt_id = "receipt-r2-refreshed".to_owned();
    let (snapshot, receipt) = engine.evaluate(
        &input,
        &ReviewDemand {
            record_ids: vec!["r2".to_owned()],
            ..ReviewDemand::default()
        },
    )?;
    assert_eq!(
        state(&snapshot, "r2")?.disposition,
        ScreeningDisposition::Eligible
    );
    assert_eq!(
        receipt.recomputed_nodes,
        vec![
            DagNodeKey::DedupCluster {
                cluster_id: "record:r2".to_owned(),
            },
            DagNodeKey::ScreeningCell {
                cluster_id: "record:r2".to_owned(),
                criterion_id: "C1".to_owned(),
            },
            DagNodeKey::ScreeningCell {
                cluster_id: "record:r2".to_owned(),
                criterion_id: "C2".to_owned(),
            },
            DagNodeKey::RecordDecision {
                cluster_id: "record:r2".to_owned(),
            },
        ]
    );
    assert_eq!(
        receipt.recomputed_unchanged_nodes,
        vec![DagNodeKey::DedupCluster {
            cluster_id: "record:r2".to_owned(),
        }]
    );
    assert!(receipt.early_cutoff_nodes.is_empty());
    Ok(())
}

#[test]
fn unchanged_upstream_does_not_hide_another_changed_dependency() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = ReviewDemand {
        record_ids: vec!["r2".to_owned()],
        ..ReviewDemand::default()
    };
    engine.evaluate(&input, &demand)?;
    input
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r2")
        .ok_or("record missing")?
        .source_receipt_id = "receipt-r2-refreshed".to_owned();
    input.eligibility.version = "v2".to_owned();
    input
        .eligibility
        .include
        .iter_mut()
        .find(|criterion| criterion.id == "C2")
        .ok_or("criterion missing")?
        .rule
        .push_str(" amended");
    let (snapshot, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(state(&snapshot, "r2")?.pending_criterion_ids, vec!["C2"]);
    assert_eq!(
        receipt.early_cutoff_nodes,
        vec![DagNodeKey::ScreeningCell {
            cluster_id: "record:r2".to_owned(),
            criterion_id: "C1".to_owned(),
        }]
    );
    assert!(
        receipt
            .recomputed_nodes
            .contains(&DagNodeKey::RecordDecision {
                cluster_id: "record:r2".to_owned(),
            })
    );
    assert_eq!(
        receipt.recomputed_unchanged_nodes,
        vec![DagNodeKey::DedupCluster {
            cluster_id: "record:r2".to_owned(),
        }]
    );
    Ok(())
}

#[test]
fn criterion_amendment_only_requeues_dependent_units() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    engine.evaluate(&input, &demand)?;
    input.eligibility.version = "v2".to_owned();
    input
        .eligibility
        .include
        .iter_mut()
        .find(|rule| rule.id == "C2")
        .ok_or("criterion missing")?
        .rule = "Explicit amended restriction".to_owned();
    let (amended, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&amended, "r1")?.disposition,
        ScreeningDisposition::Excluded
    );
    assert_eq!(state(&amended, "r2")?.pending_criterion_ids, vec!["C2"]);
    assert_eq!(state(&amended, "r3")?.pending_criterion_ids, vec!["C2"]);
    let recomputed_cells: Vec<_> = receipt
        .recomputed_nodes
        .iter()
        .filter_map(|key| {
            if let DagNodeKey::ScreeningCell {
                cluster_id,
                criterion_id,
            } = key
            {
                Some((cluster_id.as_str(), criterion_id.as_str()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        recomputed_cells,
        vec![("record:r2", "C2"), ("record:r3", "C2")]
    );
    assert!(!receipt.full_dedup_pass);
    assert_replay_equivalent(&input, &amended, &receipt)?;
    append_votes(&mut input, "r2", "C2", "include")?;
    let (reviewed, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&reviewed, "r2")?.disposition,
        ScreeningDisposition::Eligible
    );
    assert_eq!(
        state(&reviewed, "r3")?.disposition,
        ScreeningDisposition::Pending
    );
    assert!(!receipt.recomputed_nodes.contains(&DagNodeKey::StudyGroup {
        study_id: "study-B".to_owned()
    }));
    assert_replay_equivalent(&input, &reviewed, &receipt)
}

#[test]
fn changed_content_invalidates_even_a_previously_decisive_exclusion() -> TestResult {
    let mut input = fixture()?;
    let original_history = input.recorded_decisions.clone();
    let mut engine = dag()?;
    let demand = full_demand(&input);
    engine.evaluate(&input, &demand)?;
    input
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r1")
        .ok_or("record missing")?
        .abstract_text = Some("New population evidence".to_owned());
    let (changed, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&changed, "r1")?.disposition,
        ScreeningDisposition::Pending
    );
    assert_eq!(
        state(&changed, "r1")?.pending_criterion_ids,
        vec!["C1", "C2"]
    );
    assert_eq!(input.recorded_decisions, original_history);
    assert!(receipt.full_dedup_pass);
    assert_eq!(receipt.dedup_pair_comparisons, 3);
    assert!(!receipt.recomputed_nodes.contains(&DagNodeKey::StudyGroup {
        study_id: "study-B".to_owned()
    }));
    assert_replay_equivalent(&input, &changed, &receipt)?;
    append_votes(&mut input, "r1", "C1", "exclude")?;
    let (reviewed, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&reviewed, "r1")?.disposition,
        ScreeningDisposition::Excluded
    );
    assert_replay_equivalent(&input, &reviewed, &receipt)
}

#[test]
fn unrequested_cells_are_not_evaluated_and_later_demand_uses_current_rules() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = ReviewDemand {
        record_ids: vec!["r2".to_owned()],
        ..ReviewDemand::default()
    };
    let (first, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(first.screening.len(), 1);
    assert!(receipt.recomputed_nodes.iter().all(|key| {
        !matches!(key, DagNodeKey::ScreeningCell { cluster_id, .. } if cluster_id != "record:r2")
    }));
    input.eligibility.version = "v2".to_owned();
    input
        .eligibility
        .include
        .iter_mut()
        .find(|rule| rule.id == "C2")
        .ok_or("criterion missing")?
        .rule
        .push_str(" amended");
    engine.evaluate(&input, &demand)?;
    let later = ReviewDemand {
        record_ids: vec!["r3".to_owned()],
        ..ReviewDemand::default()
    };
    let (result, _) = engine.evaluate(&input, &later)?;
    assert_eq!(state(&result, "r3")?.pending_criterion_ids, vec!["C2"]);
    Ok(())
}

#[test]
fn additions_merges_splits_and_missing_records_match_full_replay() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    engine.evaluate(&input, &demand)?;
    let mut duplicate = input
        .observations
        .iter()
        .find(|record| record.record_id == "r2")
        .ok_or("record missing")?
        .clone();
    duplicate.record_id = "r2-mirror".to_owned();
    duplicate.native_id = "provider-mirror".to_owned();
    duplicate.source_receipt_id = "receipt-mirror".to_owned();
    input.observations.push(duplicate);
    input
        .observations
        .push(record("r4", "Delta underwater acoustics"));
    let (merged, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&merged, "r2")?.disposition,
        ScreeningDisposition::Pending
    );
    assert_eq!(
        state(&merged, "r4")?.disposition,
        ScreeningDisposition::Pending
    );
    assert!(receipt.full_dedup_pass);
    assert_eq!(receipt.dedup_pair_comparisons, 10);
    assert_replay_equivalent(&input, &merged, &receipt)?;
    for criterion_id in ["C1", "C2"] {
        append_votes(&mut input, "r2", criterion_id, "include")?;
    }
    let (reviewed, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&reviewed, "r2")?.disposition,
        ScreeningDisposition::Eligible
    );
    assert_replay_equivalent(&input, &reviewed, &receipt)?;
    let mirror = input
        .observations
        .iter_mut()
        .find(|record| record.record_id == "r2-mirror")
        .ok_or("mirror missing")?;
    mirror.identifiers.doi = Some("10.1000/corrected-mirror".to_owned());
    mirror.title = "Unrelated mineral lattice report".to_owned();
    mirror.authors = vec!["Different author".to_owned()];
    input.observations.retain(|record| record.record_id != "r3");
    let (split, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&split, "r2-mirror")?.disposition,
        ScreeningDisposition::Pending
    );
    let study = split
        .studies
        .iter()
        .find(|study| study.study_id == "study-B")
        .ok_or("study missing")?;
    assert!(
        study
            .reports
            .iter()
            .all(|report| report.screening == ScreeningDisposition::Pending)
    );
    assert_replay_equivalent(&input, &split, &receipt)
}

#[test]
fn priority_only_amendment_reorders_pending_criteria_even_after_cell_cutoff() -> TestResult {
    let mut input = fixture()?;
    input.recorded_decisions.clear();
    let mut engine = dag()?;
    let demand = full_demand(&input);
    let (before, _) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&before, "r2")?.pending_criterion_ids,
        vec!["C1", "C2"]
    );
    input.eligibility.version = "v2".to_owned();
    for criterion in &mut input.eligibility.include {
        criterion.priority = 3 - criterion.priority;
    }
    let (after, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(state(&after, "r2")?.pending_criterion_ids, vec!["C2", "C1"]);
    assert!(
        receipt
            .dirty_input_keys
            .contains(&DagNodeKey::EligibilitySchedule)
    );
    assert!(
        receipt
            .recomputed_unchanged_nodes
            .iter()
            .any(|key| matches!(key, DagNodeKey::ScreeningCell { .. }))
    );
    assert_replay_equivalent(&input, &after, &receipt)
}

#[test]
fn input_order_does_not_change_hashes_or_trigger_recomputation() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    let (before, before_receipt) = engine.evaluate(&input, &demand)?;
    input.observations.reverse();
    input.eligibility.include.reverse();
    input.recorded_decisions.reverse();
    input.study_graph.studies.reverse();
    input.study_graph.reports.reverse();
    input.study_graph.links.reverse();
    for study in &mut input.study_graph.studies {
        study.report_ids.reverse();
    }
    let (after, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(before, after);
    assert_eq!(before_receipt.input_sha256, receipt.input_sha256);
    assert_eq!(before_receipt.state_root_sha256, receipt.state_root_sha256);
    assert!(receipt.dirty_input_keys.is_empty());
    assert!(receipt.recomputed_nodes.is_empty());
    assert!(!receipt.full_dedup_pass);
    assert_replay_equivalent(&input, &after, &receipt)
}

#[test]
fn failed_updates_preserve_cache_and_human_history() -> TestResult {
    let input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    let (before, _) = engine.evaluate(&input, &demand)?;
    let revision = engine.revision();
    let memos = engine.memos().clone();
    let mut rewritten = input.clone();
    rewritten
        .recorded_decisions
        .first_mut()
        .ok_or("decision missing")?
        .decision
        .rationale
        .push_str(" edited");
    assert!(matches!(
        engine.evaluate(&rewritten, &demand),
        Err(ReviewDagError::ChangedDecisionHistory(_))
    ));
    let mut omitted = input.clone();
    omitted.recorded_decisions.pop();
    assert!(matches!(
        engine.evaluate(&omitted, &demand),
        Err(ReviewDagError::ChangedDecisionHistory(_))
    ));
    let mut changed_version = input.clone();
    changed_version
        .eligibility
        .include
        .first_mut()
        .ok_or("criterion missing")?
        .rule
        .push_str(" silently changed");
    assert!(matches!(
        engine.evaluate(&changed_version, &demand),
        Err(ReviewDagError::ChangedEligibilityVersion(_))
    ));
    let unknown = ReviewDemand {
        record_ids: vec!["missing".to_owned()],
        ..ReviewDemand::default()
    };
    assert!(matches!(
        engine.evaluate(&input, &unknown),
        Err(ReviewDagError::UnknownRecord(_))
    ));
    let mut duplicate = input.clone();
    duplicate
        .observations
        .push(input.observations.first().ok_or("record missing")?.clone());
    assert!(engine.evaluate(&duplicate, &demand).is_err());
    assert_eq!(engine.revision(), revision);
    assert_eq!(engine.memos(), &memos);
    let (after, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(before, after);
    assert!(receipt.recomputed_nodes.is_empty());
    Ok(())
}

#[test]
fn conflicts_missing_independence_and_agent_evidence_cannot_exclude() -> TestResult {
    let mut input = fixture()?;
    input.recorded_decisions.retain(|recorded| {
        !(recorded.decision.subject_id == "record:r1"
            && recorded.decision.reviewer_id == "human-two")
    });
    let disputed = input
        .recorded_decisions
        .iter_mut()
        .find(|recorded| {
            recorded.decision.subject_id == "record:r2"
                && recorded.criterion_id == "C2"
                && recorded.decision.reviewer_id == "human-two"
        })
        .ok_or("decision missing")?;
    disputed.decision.decision = serde_json::from_value(json!("exclude"))?;
    disputed.decision.exclusion_reason = Some(ExclusionReason {
        reason_id: "reason-C2".to_owned(),
        criterion_id: "C2".to_owned(),
        label: "Explicit recorded disagreement".to_owned(),
        evidence: None,
    });
    let (snapshot, receipt) = dag()?.evaluate(&input, &full_demand(&input))?;
    assert_eq!(
        state(&snapshot, "r1")?.disposition,
        ScreeningDisposition::Pending
    );
    assert_eq!(
        state(&snapshot, "r2")?.disposition,
        ScreeningDisposition::Pending
    );
    assert_replay_equivalent(&input, &snapshot, &receipt)?;
    let agent = input
        .recorded_decisions
        .first_mut()
        .ok_or("decision missing")?;
    agent.decision.reviewer_kind = ReviewerKind::Agent;
    agent.decision.agent_provenance = Some("synthetic-agent".to_owned());
    assert!(dag()?.evaluate(&input, &full_demand(&input)).is_err());
    Ok(())
}

#[test]
fn moving_a_criterion_between_roles_invalidates_old_bindings() -> TestResult {
    let mut input = fixture()?;
    let mut engine = dag()?;
    let demand = full_demand(&input);
    engine.evaluate(&input, &demand)?;
    input.eligibility.version = "v2".to_owned();
    let moved = input
        .eligibility
        .include
        .iter()
        .find(|rule| rule.id == "C1")
        .ok_or("criterion missing")?
        .clone();
    input.eligibility.include.retain(|rule| rule.id != "C1");
    input.eligibility.exclude.push(moved);
    let (snapshot, receipt) = engine.evaluate(&input, &demand)?;
    assert_eq!(
        state(&snapshot, "r1")?.disposition,
        ScreeningDisposition::Pending
    );
    assert_eq!(state(&snapshot, "r2")?.pending_criterion_ids, vec!["C1"]);
    assert_replay_equivalent(&input, &snapshot, &receipt)
}

#[test]
fn replay_adapter_rejects_cross_review_or_mixed_content_evidence() -> TestResult {
    let input = fixture()?;
    let records: Vec<_> = input
        .recorded_decisions
        .iter()
        .filter(|recorded| {
            recorded.decision.subject_id == "record:r1" && recorded.criterion_id == "C1"
        })
        .cloned()
        .collect();
    let mut cross_review = records.clone();
    cross_review
        .last_mut()
        .ok_or("decision missing")?
        .decision
        .review_id = "different-review".to_owned();
    assert!(
        searchright_screening::replay_criterion_decisions(
            &policy(),
            "record:r1",
            "C1",
            &cross_review,
        )
        .is_err()
    );
    let mut mixed_content = records;
    mixed_content
        .last_mut()
        .ok_or("decision missing")?
        .cluster_content_sha256 = "0".repeat(64);
    assert!(
        searchright_screening::replay_criterion_decisions(
            &policy(),
            "record:r1",
            "C1",
            &mixed_content,
        )
        .is_err()
    );
    Ok(())
}
