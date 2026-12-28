//! Deterministic seeded property tests for living-review wave replay, DAG equivalence, and narrow invalidation.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use searchright_contracts::{
    AgentAuthority, BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord, ContractError,
    DecisionValue, EligibilityCriterion, EligibilitySet, EvidenceLink, EvidenceRelationship,
    ExclusionReason, RecordIdentifiers, RecordKind, RecordedCriterionDecision, Report,
    ReviewDemand, ReviewRevision, ReviewerKind, SCREENING_POLICY_SCHEMA_VERSION,
    STUDY_GRAPH_SCHEMA_VERSION, ScreeningDecision, ScreeningPolicy, ScreeningRound, ScreeningStage,
    Study, StudyGraph,
};
use searchright_dedup::DedupConfig;
use searchright_living::invalidation::{
    DependencyAxis, LivingDependencyState, plan_narrow_invalidation,
};
use searchright_living::observations::{
    RecordLifecycleState, SourceObservationEnvelope, TemporalObservationKind, TemporalWaveLedger,
};
use searchright_living::replay::{
    ReplayWaveInput, canonical_wave_sort, replay_waves_from_scratch,
    verify_incremental_matches_full_replay,
};
use searchright_living::{IncrementalReviewDag, LivingError, criterion_fingerprint};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const EXPECTED_ORDERING_RULE: &str = "Waves applied in strictly ascending wave_index; intra-wave envelopes sorted by (record_id, observation_id).";

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> TestResult<usize> {
        if bound == 0 {
            return Err("SplitMix64::next_usize requires non-zero bound".into());
        }
        let bound_u64 = u64::try_from(bound)?;
        Ok(usize::try_from(self.next_u64() % bound_u64)?)
    }

    const fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }

    fn shuffle<T>(&mut self, items: &mut [T]) -> TestResult {
        for idx in (1..items.len()).rev() {
            let swap_idx = self.next_usize(idx + 1)?;
            items.swap(idx, swap_idx);
        }
        Ok(())
    }
}

fn sample_record(
    record_id: &str,
    title: &str,
    abstract_text: &str,
    year: Option<i32>,
    source_receipt_id: &str,
    doi_suffix: &str,
) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: record_id.to_owned(),
        source_receipt_id: source_receipt_id.to_owned(),
        native_id: format!("native-{record_id}"),
        kind: RecordKind::JournalArticle,
        identifiers: RecordIdentifiers {
            doi: Some(format!("10.1000/{doi_suffix}")),
            ..RecordIdentifiers::default()
        },
        title: title.to_owned(),
        abstract_text: Some(abstract_text.to_owned()),
        authors: vec![format!("Author {record_id}")],
        container_title: Some("Journal of Living Evidence".to_owned()),
        publication_year: year,
        publication_date: year.map(|yr| format!("{yr}-06-15")),
        languages: vec!["eng".to_owned()],
        subjects: vec!["Systematic Review".to_owned()],
        urls: vec![format!("https://example.org/records/{record_id}")],
        provider_metadata: serde_json::json!({"synthetic": true}),
    }
}

fn make_envelope(
    observation_id: &str,
    record_id: &str,
    published_year: Option<u16>,
    indexed_through_before: Option<u16>,
    record: Option<BibliographicRecord>,
    prior_observation_id: Option<String>,
    correction_note: Option<String>,
    is_explicit_withdrawal: bool,
    is_authoritative_correction: bool,
    is_live_observation: bool,
) -> SourceObservationEnvelope {
    SourceObservationEnvelope {
        observation_id: observation_id.to_owned(),
        record_id: record_id.to_owned(),
        provider_id: "pubmed".to_owned(),
        run_id: "run-proptest".to_owned(),
        attempt_id: "attempt-1".to_owned(),
        observed_at: "2026-12-28T00:00:00Z".to_owned(),
        published_year,
        indexed_through_before,
        record,
        prior_observation_id,
        correction_note,
        is_explicit_withdrawal,
        is_authoritative_correction,
        is_live_observation,
    }
}

struct SimulatedRecordState {
    latest_observation_id: String,
    active: bool,
    title: String,
    year: u16,
}

#[test]
fn seeded_multi_wave_incremental_matches_cold_full_replay_across_permutations() -> TestResult {
    let mut observed_kinds = BTreeSet::new();
    let mut saw_unchanged_reobservation = false;

    for seed_idx in 0_u64..128 {
        let mut rng = SplitMix64::new(0x51a7_0001_u64.wrapping_add(seed_idx.wrapping_mul(0x9e37)));
        let mut incremental = TemporalWaveLedger::new();
        let mut replay_waves = Vec::new();
        let mut sim: BTreeMap<String, SimulatedRecordState> = BTreeMap::new();
        let mut obs_seq = 0_u64;
        let mut wave_index = 0_u32;

        let wave_count = 4 + rng.next_usize(4)?;
        let record_pool: Vec<String> = (0..10).map(|idx| format!("rec-{idx:02}")).collect();

        for _ in 0..wave_count {
            let step = 1 + u32::try_from(rng.next_usize(3)?)?;
            wave_index = wave_index.saturating_add(step);

            let mut candidate_ids = record_pool.clone();
            rng.shuffle(&mut candidate_ids)?;
            let batch_size = 3 + rng.next_usize(5)?;
            let mut wave_envelopes = Vec::with_capacity(batch_size);

            for record_id in candidate_ids.into_iter().take(batch_size) {
                obs_seq += 1;
                let observation_id = format!("obs-s{seed_idx:03}-w{wave_index:03}-{obs_seq:04}");
                let is_live = rng.next_bool();

                let envelope = match sim.get(&record_id) {
                    None => {
                        let is_delayed = rng.next_bool();
                        let (pub_year, covered_year) = if is_delayed {
                            let offset = u16::try_from(rng.next_usize(4)?)?;
                            (2025_u16.saturating_sub(offset), Some(2025_u16))
                        } else {
                            let covered = if rng.next_bool() {
                                Some(2025_u16)
                            } else {
                                None
                            };
                            (2026_u16, covered)
                        };
                        let title = format!("Title {record_id} init-{obs_seq}");
                        let rec = sample_record(
                            &record_id,
                            &title,
                            &format!("Abstract {title}"),
                            Some(i32::from(pub_year)),
                            &format!("receipt-{observation_id}"),
                            &format!("s{seed_idx}-{record_id}"),
                        );
                        sim.insert(
                            record_id.clone(),
                            SimulatedRecordState {
                                latest_observation_id: observation_id.clone(),
                                active: true,
                                title,
                                year: pub_year,
                            },
                        );
                        make_envelope(
                            &observation_id,
                            &record_id,
                            Some(pub_year),
                            covered_year,
                            Some(rec),
                            None,
                            None,
                            false,
                            false,
                            is_live,
                        )
                    }
                    Some(prev) => {
                        let prior_id = if rng.next_bool() {
                            Some(prev.latest_observation_id.clone())
                        } else {
                            None
                        };
                        let action = rng.next_usize(5)?;
                        match action {
                            0 => {
                                // Changed content or restoration from withdrawal.
                                let new_title = format!("Title {record_id} changed-{obs_seq}");
                                let rec = sample_record(
                                    &record_id,
                                    &new_title,
                                    &format!("Abstract {new_title}"),
                                    Some(i32::from(prev.year)),
                                    &format!("receipt-{observation_id}"),
                                    &format!("s{seed_idx}-{record_id}"),
                                );
                                let env = make_envelope(
                                    &observation_id,
                                    &record_id,
                                    Some(prev.year),
                                    None,
                                    Some(rec),
                                    prior_id,
                                    None,
                                    false,
                                    false,
                                    is_live,
                                );
                                if let Some(entry) = sim.get_mut(&record_id) {
                                    entry.latest_observation_id = observation_id;
                                    entry.active = true;
                                    entry.title = new_title;
                                }
                                env
                            }
                            1 => {
                                // Authoritative correction.
                                let corr_title = format!("Title {record_id} corrected-{obs_seq}");
                                let rec = sample_record(
                                    &record_id,
                                    &corr_title,
                                    &format!("Abstract {corr_title}"),
                                    Some(i32::from(prev.year)),
                                    &format!("receipt-{observation_id}"),
                                    &format!("s{seed_idx}-{record_id}"),
                                );
                                let env = make_envelope(
                                    &observation_id,
                                    &record_id,
                                    Some(prev.year),
                                    None,
                                    Some(rec),
                                    prior_id,
                                    Some(format!("Erratum notice {obs_seq}")),
                                    false,
                                    true,
                                    is_live,
                                );
                                if let Some(entry) = sim.get_mut(&record_id) {
                                    entry.latest_observation_id = observation_id;
                                    entry.active = true;
                                    entry.title = corr_title;
                                }
                                env
                            }
                            2 => {
                                // Explicit withdrawal tombstone.
                                let env = make_envelope(
                                    &observation_id,
                                    &record_id,
                                    None,
                                    None,
                                    None,
                                    prior_id,
                                    None,
                                    true,
                                    false,
                                    is_live,
                                );
                                if let Some(entry) = sim.get_mut(&record_id) {
                                    entry.latest_observation_id = observation_id;
                                    entry.active = false;
                                }
                                env
                            }
                            _ => {
                                // Unchanged active re-observation (or restore when withdrawn).
                                let receipt_id = format!("receipt-{record_id}");
                                let prev_title = prev.title.clone();
                                let prev_year = prev.year;
                                let was_active = prev.active;
                                let rec = sample_record(
                                    &record_id,
                                    &prev_title,
                                    &format!("Abstract {prev_title}"),
                                    Some(i32::from(prev_year)),
                                    &receipt_id,
                                    &format!("s{seed_idx}-{record_id}"),
                                );
                                // To test unchanged active re-observation accurately, ensure receipt matches initial if initial used observation_id.
                                // Instead, use deterministic stable receipt when active re-observed by matching first title; wait:
                                // since init used `receipt-{observation_id}`, changing receipt changes digest -> Changed.
                                // For genuine unchanged re-observation, use a stable receipt_id across init/unchanged!
                                let stable_rec = BibliographicRecord {
                                    source_receipt_id: format!("stable-receipt-{record_id}"),
                                    ..rec
                                };
                                let env = if was_active && prev_title.starts_with("Stable ") {
                                    saw_unchanged_reobservation = true;
                                    make_envelope(
                                        &observation_id,
                                        &record_id,
                                        Some(prev_year),
                                        None,
                                        Some(stable_rec),
                                        prior_id,
                                        None,
                                        false,
                                        false,
                                        is_live,
                                    )
                                } else {
                                    let stable_title = format!("Stable {record_id} v{seed_idx}");
                                    let next_rec = sample_record(
                                        &record_id,
                                        &stable_title,
                                        &format!("Abstract {stable_title}"),
                                        Some(i32::from(prev_year)),
                                        &format!("stable-receipt-{record_id}"),
                                        &format!("s{seed_idx}-{record_id}"),
                                    );
                                    if let Some(entry) = sim.get_mut(&record_id) {
                                        entry.title = stable_title;
                                    }
                                    make_envelope(
                                        &observation_id,
                                        &record_id,
                                        Some(prev_year),
                                        None,
                                        Some(next_rec),
                                        prior_id,
                                        None,
                                        false,
                                        false,
                                        is_live,
                                    )
                                };
                                if let Some(entry) = sim.get_mut(&record_id) {
                                    entry.latest_observation_id = observation_id;
                                    entry.active = true;
                                }
                                env
                            }
                        }
                    }
                };
                wave_envelopes.push(envelope);
            }

            let mut inc_batch = wave_envelopes.clone();
            rng.shuffle(&mut inc_batch)?;
            let receipt = incremental.apply_wave(wave_index, &inc_batch)?;
            for delta in &receipt.deltas {
                observed_kinds.insert(delta.kind);
            }

            let mut replay_batch = wave_envelopes;
            rng.shuffle(&mut replay_batch)?;
            replay_waves.push(ReplayWaveInput {
                wave_index,
                envelopes: replay_batch,
            });
        }

        // Permute the outer wave sequence before cold full replay.
        rng.shuffle(&mut replay_waves)?;
        let report = verify_incremental_matches_full_replay(&incremental, &replay_waves)?;
        assert!(report.equivalent);
        assert_eq!(report.waves_replayed, replay_waves.len());
        assert_eq!(report.incremental_digest, report.full_replay_digest);
        assert_eq!(report.ordering_rule, EXPECTED_ORDERING_RULE);

        // Verify simulated lifecycle matches tracked ledger records.
        assert_eq!(incremental.records().len(), sim.len());
        for (rec_id, expected_state) in &sim {
            let tracked = incremental
                .records()
                .get(rec_id)
                .ok_or("missing tracked record")?;
            assert_eq!(
                tracked.latest_observation_id,
                expected_state.latest_observation_id
            );
            if expected_state.active {
                assert_eq!(tracked.lifecycle, RecordLifecycleState::Active);
                assert!(tracked.latest_digest.is_some());
            } else {
                assert_eq!(tracked.lifecycle, RecordLifecycleState::Withdrawn);
                assert!(tracked.latest_digest.is_none());
            }
        }
    }

    assert!(observed_kinds.contains(&TemporalObservationKind::New));
    assert!(observed_kinds.contains(&TemporalObservationKind::Changed));
    assert!(observed_kinds.contains(&TemporalObservationKind::Withdrawn));
    assert!(observed_kinds.contains(&TemporalObservationKind::Corrected));
    assert!(observed_kinds.contains(&TemporalObservationKind::DelayedIndex));
    assert!(saw_unchanged_reobservation);

    Ok(())
}

fn default_policy() -> ScreeningPolicy {
    ScreeningPolicy {
        schema_version: SCREENING_POLICY_SCHEMA_VERSION.to_owned(),
        title_abstract_reviewers: 2,
        full_text_reviewers: 2,
        agent_authority: AgentAuthority::AdvisoryOnly,
        minimum_agent_sensitivity: None,
        independent_blinding: true,
        adjudication_rule: "Independent dual human review".to_owned(),
    }
}

fn sample_criterion(id: &str, priority: u16, rule: &str) -> EligibilityCriterion {
    EligibilityCriterion {
        id: id.to_owned(),
        domain: "population".to_owned(),
        rule: rule.to_owned(),
        rationale: "Synthetic protocol criterion".to_owned(),
        stage: ScreeningStage::TitleAbstract,
        priority,
    }
}

fn full_demand(revision: &ReviewRevision) -> ReviewDemand {
    ReviewDemand {
        record_ids: revision
            .observations
            .iter()
            .map(|record| record.record_id.clone())
            .collect(),
        study_ids: revision
            .study_graph
            .studies
            .iter()
            .map(|study| study.study_id.clone())
            .collect(),
        screening_counts: true,
    }
}

fn add_record_to_graph(graph: &mut StudyGraph, record_id: &str, study_id: &str) -> TestResult {
    let report_id = format!("report-{record_id}");
    graph.reports.push(Report {
        report_id: report_id.clone(),
        record_ids: vec![record_id.to_owned()],
        title: format!("Report for {record_id}"),
        publication_year: Some(2026),
        doi: None,
        pmid: None,
        registry_ids: Vec::new(),
        retrieval_attempts: Vec::new(),
    });
    graph.links.push(EvidenceLink {
        link_id: format!("link-{record_id}"),
        from_id: report_id.clone(),
        to_id: study_id.to_owned(),
        relationship: EvidenceRelationship::ReportOfStudy,
        confidence: 1.0,
        evidence: vec!["Synthetic study linkage".to_owned()],
        asserted_by: "proptest-harness".to_owned(),
        asserted_at: "2026-12-28T00:00:00Z".to_owned(),
    });
    let Some(study) = graph
        .studies
        .iter_mut()
        .find(|study| study.study_id == study_id)
    else {
        return Err(format!("missing study `{study_id}`").into());
    };
    study.report_ids.push(report_id);
    Ok(())
}

#[test]
fn seeded_incremental_review_dag_matches_cold_replay() -> TestResult {
    let policy = default_policy();

    for seed_idx in 0_u64..64 {
        let mut rng = SplitMix64::new(0xd49a_0001_u64.wrapping_add(seed_idx.wrapping_mul(0x7f4a)));
        let mut inc_dag = IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?;
        let review_id = format!("review-seed-{seed_idx}");

        let mut graph = StudyGraph {
            schema_version: STUDY_GRAPH_SCHEMA_VERSION.to_owned(),
            review_id: review_id.clone(),
            reports: Vec::new(),
            studies: vec![
                Study {
                    study_id: "study-0".to_owned(),
                    report_ids: Vec::new(),
                    label: "Study Zero".to_owned(),
                    study_design: None,
                    registration_ids: Vec::new(),
                    notes: Vec::new(),
                },
                Study {
                    study_id: "study-1".to_owned(),
                    report_ids: Vec::new(),
                    label: "Study One".to_owned(),
                    study_design: None,
                    registration_ids: Vec::new(),
                    notes: Vec::new(),
                },
            ],
            links: Vec::new(),
        };

        let mut observations = Vec::new();
        for rec_num in 0_usize..3 {
            let rec_id = format!("rec-{rec_num}");
            let study_id = if rec_num < 2 { "study-0" } else { "study-1" };
            observations.push(sample_record(
                &rec_id,
                &format!("Cohort study {seed_idx}-{rec_num} alpha"),
                &format!("Synthetic abstract {seed_idx}-{rec_num}"),
                Some(2026),
                &format!("receipt-{rec_id}-0"),
                &format!("s{seed_idx}-{rec_id}"),
            ));
            add_record_to_graph(&mut graph, &rec_id, study_id)?;
        }

        let mut revision = ReviewRevision {
            review_id: review_id.clone(),
            observations,
            eligibility: EligibilitySet {
                include: vec![
                    sample_criterion("C1", 1, "Initial C1 inclusion rule"),
                    sample_criterion("C2", 2, "Initial C2 inclusion rule"),
                ],
                exclude: Vec::new(),
                version: "v0".to_owned(),
            },
            recorded_decisions: Vec::new(),
            study_graph: graph,
        };

        let demand = full_demand(&revision);
        let (init_inc, init_inc_receipt) = inc_dag.evaluate(&revision, &demand)?;
        let (init_cold, init_cold_receipt) =
            IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?
                .evaluate(&revision, &demand)?;
        assert_eq!(init_inc, init_cold);
        assert_eq!(
            init_inc_receipt.state_root_sha256,
            init_cold_receipt.state_root_sha256
        );

        let mut next_record_num = 3_usize;
        let mut vote_seq = 0_u64;

        for step in 1_u32..=6 {
            let mutation = rng.next_usize(5)?;
            match mutation {
                0 => {
                    // Add a new record and link it to a study.
                    let rec_id = format!("rec-{next_record_num}");
                    next_record_num += 1;
                    let study_id = if rng.next_bool() {
                        "study-0"
                    } else {
                        "study-1"
                    };
                    revision.observations.push(sample_record(
                        &rec_id,
                        &format!("Added study {seed_idx}-{rec_id} beta"),
                        &format!("Added abstract {seed_idx}-{rec_id}"),
                        Some(2026),
                        &format!("receipt-{rec_id}-s{step}"),
                        &format!("s{seed_idx}-{rec_id}"),
                    ));
                    add_record_to_graph(&mut revision.study_graph, &rec_id, study_id)?;
                }
                1 => {
                    // Edit record content on an existing observation.
                    let idx = rng.next_usize(revision.observations.len())?;
                    let Some(target) = revision.observations.get_mut(idx) else {
                        return Err("observation index out of range".into());
                    };
                    target.title =
                        format!("Edited title s{seed_idx} step{step} {}", target.record_id);
                    target.abstract_text = Some(format!("Edited abstract s{seed_idx} step{step}"));
                }
                2 => {
                    // Refresh only `source_receipt_id` (exercises early-cutoff paths).
                    let idx = rng.next_usize(revision.observations.len())?;
                    let Some(target) = revision.observations.get_mut(idx) else {
                        return Err("observation index out of range".into());
                    };
                    target.source_receipt_id = format!("receipt-refresh-s{seed_idx}-step{step}");
                }
                3 => {
                    // Edit a criterion and bump eligibility version.
                    revision.eligibility.version = format!("v{step}");
                    let crit_idx = rng.next_usize(revision.eligibility.include.len())?;
                    let Some(criterion) = revision.eligibility.include.get_mut(crit_idx) else {
                        return Err("criterion index out of range".into());
                    };
                    criterion.rule = format!("Amended rule s{seed_idx} v{step} {}", criterion.id);
                }
                _ => {
                    // Record a human vote bound to current cluster and criterion digests.
                    let (probe_snap, _) =
                        IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?
                            .evaluate(&revision, &ReviewDemand::default())?;
                    if !probe_snap.clusters.is_empty() && !revision.eligibility.include.is_empty() {
                        let c_idx = rng.next_usize(probe_snap.clusters.len())?;
                        let crit_idx = rng.next_usize(revision.eligibility.include.len())?;
                        let Some(cluster) = probe_snap.clusters.get(c_idx) else {
                            return Err("cluster index out of range".into());
                        };
                        let Some(criterion) = revision.eligibility.include.get(crit_idx) else {
                            return Err("criterion index out of range".into());
                        };
                        let crit_sha = criterion_fingerprint(&revision.eligibility, &criterion.id)?;
                        let existing_for_cell = revision
                            .recorded_decisions
                            .iter()
                            .filter(|dec| {
                                dec.decision.subject_id == cluster.cluster_id
                                    && dec.criterion_id == criterion.id
                                    && dec.criterion_sha256 == crit_sha
                                    && dec.cluster_content_sha256 == cluster.content_sha256
                            })
                            .count();
                        if existing_for_cell < 2 {
                            vote_seq += 1;
                            let reviewer = if existing_for_cell == 0 {
                                "human-one"
                            } else {
                                "human-two"
                            };
                            let exclude = rng.next_bool();
                            let (decision_value, exclusion_reason) = if exclude {
                                (
                                    serde_json::from_value(serde_json::Value::String(
                                        "exclude".to_owned(),
                                    ))?,
                                    Some(ExclusionReason {
                                        reason_id: format!("reason-{}", criterion.id),
                                        criterion_id: criterion.id.clone(),
                                        label: "Synthetic exclusion".to_owned(),
                                        evidence: None,
                                    }),
                                )
                            } else {
                                (DecisionValue::Include, None)
                            };
                            revision.recorded_decisions.push(RecordedCriterionDecision {
                                criterion_id: criterion.id.clone(),
                                criterion_sha256: crit_sha,
                                cluster_content_sha256: cluster.content_sha256.clone(),
                                decision: ScreeningDecision {
                                    decision_id: format!("dec-s{seed_idx}-step{step}-{vote_seq}"),
                                    review_id: review_id.clone(),
                                    subject_id: cluster.cluster_id.clone(),
                                    round: ScreeningRound::TitleAbstract,
                                    reviewer_id: reviewer.to_owned(),
                                    reviewer_kind: ReviewerKind::Human,
                                    decision: decision_value,
                                    exclusion_reason,
                                    confidence: None,
                                    decided_at: "2026-12-28T00:00:00Z".to_owned(),
                                    rationale: "Seeded synthetic human vote".to_owned(),
                                    eligibility_version: revision.eligibility.version.clone(),
                                    agent_provenance: None,
                                },
                            });
                        }
                    }
                }
            }

            let step_demand = full_demand(&revision);
            let (inc_snap, inc_receipt) = inc_dag.evaluate(&revision, &step_demand)?;

            let mut cold_input = revision.clone();
            if rng.next_bool() {
                rng.shuffle(&mut cold_input.observations)?;
                rng.shuffle(&mut cold_input.recorded_decisions)?;
                rng.shuffle(&mut cold_input.study_graph.reports)?;
                rng.shuffle(&mut cold_input.study_graph.studies)?;
                rng.shuffle(&mut cold_input.study_graph.links)?;
            }

            let (cold_snap, cold_receipt) =
                IncrementalReviewDag::new(DedupConfig::default(), policy.clone())?
                    .evaluate(&cold_input, &step_demand)?;

            assert_eq!(inc_snap, cold_snap);
            assert_eq!(
                inc_receipt.state_root_sha256,
                cold_receipt.state_root_sha256
            );
        }
    }

    Ok(())
}

fn diff_key_set<V: PartialEq>(
    previous: &BTreeMap<String, V>,
    current: &BTreeMap<String, V>,
) -> BTreeSet<String> {
    let mut changed = BTreeSet::new();
    for (key, prev_val) in previous {
        if current.get(key) != Some(prev_val) {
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

#[test]
fn seeded_narrow_invalidation_soundness_covers_all_changed_records() -> TestResult {
    let sources = ["src-pubmed", "src-openalex", "src-cochrane"];
    let vocabs = ["vocab-mesh", "vocab-emtree", "vocab-icd"];
    let clusters = ["cluster-0", "cluster-1", "cluster-2", "cluster-3"];

    for seed_idx in 0_u64..128 {
        let mut rng = SplitMix64::new(0x91e5_0001_u64.wrapping_add(seed_idx.wrapping_mul(0x517c)));
        let mut previous = LivingDependencyState::default();

        for src in sources {
            previous
                .strategy_digests
                .insert(src.to_owned(), format!("strat-{src}-v1"));
        }
        for vocab in vocabs {
            previous
                .vocabulary_digests
                .insert(vocab.to_owned(), format!("vocab-{vocab}-v1"));
        }

        for rec_idx in 0_usize..8 {
            let rec_id = format!("rec-{rec_idx}");
            previous
                .metadata_digests
                .insert(rec_id.clone(), format!("meta-{rec_id}-v1"));
            previous
                .identity_digests
                .insert(rec_id.clone(), format!("ident-{rec_id}-v1"));
            previous
                .screening_content_digests
                .insert(rec_id.clone(), format!("screen-{rec_id}-v1"));

            let src_idx = rng.next_usize(sources.len())?;
            let Some(src) = sources.get(src_idx) else {
                return Err("source index out of range".into());
            };
            previous
                .record_to_source
                .insert(rec_id.clone(), (*src).to_owned());

            let cluster_idx = rng.next_usize(clusters.len())?;
            let Some(cluster) = clusters.get(cluster_idx) else {
                return Err("cluster index out of range".into());
            };
            previous
                .record_to_cluster
                .insert(rec_id.clone(), (*cluster).to_owned());

            let vocab_count = rng.next_usize(3)?;
            let mut bound = BTreeSet::new();
            for _ in 0..vocab_count {
                let v_idx = rng.next_usize(vocabs.len())?;
                if let Some(vocab) = vocabs.get(v_idx) {
                    bound.insert((*vocab).to_owned());
                }
            }
            previous.record_to_vocabs.insert(rec_id, bound);
        }

        let mut current = previous.clone();
        let mutation_count = 1 + rng.next_usize(5)?;
        for m_step in 0..mutation_count {
            match rng.next_usize(5)? {
                0 => {
                    // Mutate Strategy axis.
                    let idx = rng.next_usize(sources.len())?;
                    if let Some(src) = sources.get(idx) {
                        current.strategy_digests.insert(
                            (*src).to_owned(),
                            format!("strat-{src}-s{seed_idx}-m{m_step}"),
                        );
                    }
                }
                1 => {
                    // Mutate Metadata axis.
                    let rec_idx = rng.next_usize(8)?;
                    let rec_id = format!("rec-{rec_idx}");
                    current.metadata_digests.insert(
                        rec_id.clone(),
                        format!("meta-{rec_id}-s{seed_idx}-m{m_step}"),
                    );
                }
                2 => {
                    // Mutate Vocabulary axis.
                    let idx = rng.next_usize(vocabs.len())?;
                    if let Some(vocab) = vocabs.get(idx) {
                        current.vocabulary_digests.insert(
                            (*vocab).to_owned(),
                            format!("vocab-{vocab}-s{seed_idx}-m{m_step}"),
                        );
                    }
                }
                3 => {
                    // Mutate Identity axis (identity digest and/or cluster assignment).
                    let rec_idx = rng.next_usize(8)?;
                    let rec_id = format!("rec-{rec_idx}");
                    if rng.next_bool() {
                        current.identity_digests.insert(
                            rec_id.clone(),
                            format!("ident-{rec_id}-s{seed_idx}-m{m_step}"),
                        );
                    } else {
                        let new_cluster_idx = rng.next_usize(clusters.len())?;
                        if let Some(cluster) = clusters.get(new_cluster_idx) {
                            current
                                .record_to_cluster
                                .insert(rec_id, (*cluster).to_owned());
                        }
                    }
                }
                _ => {
                    // Mutate screening_content_digests.
                    let rec_idx = rng.next_usize(8)?;
                    let rec_id = format!("rec-{rec_idx}");
                    current.screening_content_digests.insert(
                        rec_id.clone(),
                        format!("screen-{rec_id}-s{seed_idx}-m{m_step}"),
                    );
                }
            }
        }

        let plan = plan_narrow_invalidation(&previous, &current)?;

        let changed_strategies =
            diff_key_set(&previous.strategy_digests, &current.strategy_digests);
        let changed_metadata = diff_key_set(&previous.metadata_digests, &current.metadata_digests);
        let changed_vocabs =
            diff_key_set(&previous.vocabulary_digests, &current.vocabulary_digests);
        let mut changed_identity_records =
            diff_key_set(&previous.identity_digests, &current.identity_digests);
        changed_identity_records.extend(diff_key_set(
            &previous.record_to_cluster,
            &current.record_to_cluster,
        ));
        let changed_screening = diff_key_set(
            &previous.screening_content_digests,
            &current.screening_content_digests,
        );

        assert_eq!(
            plan.changed_axes.contains(&DependencyAxis::Strategy),
            !changed_strategies.is_empty()
        );
        assert_eq!(
            plan.changed_axes.contains(&DependencyAxis::Metadata),
            !changed_metadata.is_empty()
        );
        assert_eq!(
            plan.changed_axes.contains(&DependencyAxis::Vocabulary),
            !changed_vocabs.is_empty()
        );
        assert_eq!(
            plan.changed_axes.contains(&DependencyAxis::Identity),
            !changed_identity_records.is_empty()
        );

        let mut expected_modified_records = BTreeSet::new();
        let mut expected_modified_clusters = BTreeSet::new();

        for src in &changed_strategies {
            assert!(plan.invalidated_acquisition_sources.contains(src));
        }
        for rec_id in &changed_metadata {
            expected_modified_records.insert(rec_id.clone());
            assert!(plan.invalidated_metadata_exports.contains(rec_id));
        }

        if !changed_vocabs.is_empty() {
            for (rec_id, bound) in previous
                .record_to_vocabs
                .iter()
                .chain(&current.record_to_vocabs)
            {
                if bound.iter().any(|vocab| changed_vocabs.contains(vocab)) {
                    expected_modified_records.insert(rec_id.clone());
                    assert!(plan.invalidated_metadata_exports.contains(rec_id));
                    assert!(plan.invalidated_screening_records.contains(rec_id));
                    if let Some(src) = previous.record_to_source.get(rec_id) {
                        assert!(plan.invalidated_acquisition_sources.contains(src));
                    }
                    if let Some(src) = current.record_to_source.get(rec_id) {
                        assert!(plan.invalidated_acquisition_sources.contains(src));
                    }
                }
            }
        }

        for rec_id in &changed_identity_records {
            expected_modified_records.insert(rec_id.clone());
            if let Some(cluster_id) = previous.record_to_cluster.get(rec_id) {
                expected_modified_clusters.insert(cluster_id.clone());
            }
            if let Some(cluster_id) = current.record_to_cluster.get(rec_id) {
                expected_modified_clusters.insert(cluster_id.clone());
            }
        }
        for (rec_id, cluster_id) in previous
            .record_to_cluster
            .iter()
            .chain(&current.record_to_cluster)
        {
            if expected_modified_clusters.contains(cluster_id) {
                expected_modified_records.insert(rec_id.clone());
                assert!(plan.invalidated_metadata_exports.contains(rec_id));
                assert!(plan.invalidated_screening_records.contains(rec_id));
            }
        }

        for rec_id in &changed_screening {
            expected_modified_records.insert(rec_id.clone());
            assert!(plan.invalidated_screening_records.contains(rec_id));
            if let Some(cluster_id) = previous.record_to_cluster.get(rec_id) {
                expected_modified_clusters.insert(cluster_id.clone());
            }
            if let Some(cluster_id) = current.record_to_cluster.get(rec_id) {
                expected_modified_clusters.insert(cluster_id.clone());
            }
        }

        for rec_id in &expected_modified_records {
            assert!(
                !plan.preserved_clean_records.contains(rec_id),
                "modified record `{rec_id}` must not be in preserved_clean_records"
            );
        }
        for cluster_id in &expected_modified_clusters {
            assert!(plan.invalidated_dedup_clusters.contains(cluster_id));
            assert!(
                !plan.preserved_clean_clusters.contains(cluster_id),
                "modified cluster `{cluster_id}` must not be in preserved_clean_clusters"
            );
        }

        assert!(
            plan.preserved_clean_records
                .is_disjoint(&plan.invalidated_screening_records)
        );
        assert!(
            plan.preserved_clean_records
                .is_disjoint(&plan.invalidated_metadata_exports)
        );
        assert!(
            plan.preserved_clean_clusters
                .is_disjoint(&plan.invalidated_dedup_clusters)
        );
        assert_eq!(
            plan.requires_fresh_live_observation,
            !plan.invalidated_acquisition_sources.is_empty()
        );
    }

    Ok(())
}

#[test]
fn verify_incremental_matches_full_replay_rejects_divergent_ledger_and_duplicate_wave() -> TestResult
{
    let env_a_2 = make_envelope(
        "obs-2",
        "rec-a",
        Some(2026),
        None,
        Some(sample_record(
            "rec-a",
            "Alpha",
            "Abstract alpha",
            Some(2026),
            "receipt-a",
            "a",
        )),
        None,
        None,
        false,
        false,
        true,
    );
    let env_a_1 = make_envelope(
        "obs-1",
        "rec-a",
        Some(2026),
        None,
        Some(sample_record(
            "rec-a",
            "Alpha",
            "Abstract alpha",
            Some(2026),
            "receipt-a",
            "a",
        )),
        None,
        None,
        false,
        false,
        true,
    );
    let env_b = make_envelope(
        "obs-3",
        "rec-b",
        Some(2026),
        None,
        Some(sample_record(
            "rec-b",
            "Beta",
            "Abstract beta",
            Some(2026),
            "receipt-b",
            "b",
        )),
        None,
        None,
        false,
        false,
        true,
    );

    // Canonical sort orders by (record_id, observation_id).
    let sorted = canonical_wave_sort(&[env_b.clone(), env_a_2, env_a_1.clone()]);
    let sorted_ids: Vec<&str> = sorted
        .iter()
        .map(|env| env.observation_id.as_str())
        .collect();
    assert_eq!(sorted_ids, vec!["obs-1", "obs-2", "obs-3"]);

    // 1. Reject duplicate wave_index in both cold replay and equivalence verification.
    let duplicate_waves = vec![
        ReplayWaveInput {
            wave_index: 1,
            envelopes: vec![env_a_1.clone()],
        },
        ReplayWaveInput {
            wave_index: 1,
            envelopes: vec![env_b.clone()],
        },
    ];
    assert!(matches!(
        replay_waves_from_scratch(&duplicate_waves),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    let mut ledger = TemporalWaveLedger::new();
    ledger.apply_wave(1, std::slice::from_ref(&env_a_1))?;
    assert!(matches!(
        verify_incremental_matches_full_replay(&ledger, &duplicate_waves),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // 2. Reject divergent corpus digest / record content.
    let divergent_waves = vec![ReplayWaveInput {
        wave_index: 1,
        envelopes: vec![make_envelope(
            "obs-1",
            "rec-a",
            Some(2026),
            None,
            Some(sample_record(
                "rec-a",
                "Alpha Mutated",
                "Abstract alpha",
                Some(2026),
                "receipt-a",
                "a",
            )),
            None,
            None,
            false,
            false,
            true,
        )],
    }];
    assert!(matches!(
        verify_incremental_matches_full_replay(&ledger, &divergent_waves),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // 3. Reject missing wave / extra wave in incremental ledger.
    let extra_wave_input = vec![
        ReplayWaveInput {
            wave_index: 1,
            envelopes: vec![env_a_1.clone()],
        },
        ReplayWaveInput {
            wave_index: 2,
            envelopes: vec![env_b],
        },
    ];
    assert!(matches!(
        verify_incremental_matches_full_replay(&ledger, &extra_wave_input),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    // 4. Reject extra unchanged active re-observation present in incremental ledger but absent from waves.
    let mut ledger_with_reobs = TemporalWaveLedger::new();
    ledger_with_reobs.apply_wave(1, std::slice::from_ref(&env_a_1))?;
    ledger_with_reobs.apply_wave(
        2,
        &[make_envelope(
            "obs-1b",
            "rec-a",
            Some(2026),
            None,
            Some(sample_record(
                "rec-a",
                "Alpha",
                "Abstract alpha",
                Some(2026),
                "receipt-a",
                "a",
            )),
            Some("obs-1".to_owned()),
            None,
            false,
            false,
            true,
        )],
    )?;
    let wave_one_only = vec![ReplayWaveInput {
        wave_index: 1,
        envelopes: vec![env_a_1],
    }];
    assert!(matches!(
        verify_incremental_matches_full_replay(&ledger_with_reobs, &wave_one_only),
        Err(LivingError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}
