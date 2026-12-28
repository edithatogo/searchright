//! Metamorphic and fail-closed tests for narrow dependency-axis invalidation.

use std::collections::{BTreeMap, BTreeSet};

use searchright_contracts::ContractError;
use searchright_living::LivingError;
use searchright_living::invalidation::{
    DependencyAxis, InvalidationPlan, LivingDependencyState, plan_narrow_invalidation,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn baseline_state() -> LivingDependencyState {
    let mut strategy_digests = BTreeMap::new();
    strategy_digests.insert("src-pubmed".to_owned(), "strat-pubmed-v1".to_owned());
    strategy_digests.insert("src-openalex".to_owned(), "strat-openalex-v1".to_owned());
    strategy_digests.insert("src-cochrane".to_owned(), "strat-cochrane-v1".to_owned());

    let mut vocabulary_digests = BTreeMap::new();
    vocabulary_digests.insert("vocab-mesh".to_owned(), "mesh-2026-v1".to_owned());
    vocabulary_digests.insert("vocab-emtree".to_owned(), "emtree-2026-v1".to_owned());

    let mut metadata_digests = BTreeMap::new();
    let mut identity_digests = BTreeMap::new();
    let mut screening_content_digests = BTreeMap::new();
    for record_id in ["rec-1", "rec-2", "rec-3", "rec-4", "rec-5", "rec-6"] {
        metadata_digests.insert(record_id.to_owned(), format!("meta-{record_id}-v1"));
        identity_digests.insert(record_id.to_owned(), format!("ident-{record_id}-v1"));
        screening_content_digests.insert(record_id.to_owned(), format!("screen-{record_id}-v1"));
    }

    let mut record_to_source = BTreeMap::new();
    record_to_source.insert("rec-1".to_owned(), "src-pubmed".to_owned());
    record_to_source.insert("rec-2".to_owned(), "src-pubmed".to_owned());
    record_to_source.insert("rec-3".to_owned(), "src-openalex".to_owned());
    record_to_source.insert("rec-4".to_owned(), "src-openalex".to_owned());
    record_to_source.insert("rec-5".to_owned(), "src-cochrane".to_owned());
    record_to_source.insert("rec-6".to_owned(), "src-cochrane".to_owned());

    let mut record_to_vocabs = BTreeMap::new();
    record_to_vocabs.insert("rec-1".to_owned(), set(&["vocab-mesh"]));
    record_to_vocabs.insert("rec-2".to_owned(), set(&["vocab-emtree"]));
    record_to_vocabs.insert("rec-3".to_owned(), set(&["vocab-emtree"]));
    record_to_vocabs.insert("rec-4".to_owned(), set(&["vocab-mesh"]));
    record_to_vocabs.insert("rec-5".to_owned(), BTreeSet::new());
    record_to_vocabs.insert("rec-6".to_owned(), BTreeSet::new());

    let mut record_to_cluster = BTreeMap::new();
    record_to_cluster.insert("rec-1".to_owned(), "cluster-1".to_owned());
    record_to_cluster.insert("rec-2".to_owned(), "cluster-1".to_owned());
    record_to_cluster.insert("rec-3".to_owned(), "cluster-2".to_owned());
    record_to_cluster.insert("rec-4".to_owned(), "cluster-3".to_owned());
    record_to_cluster.insert("rec-5".to_owned(), "cluster-3".to_owned());
    record_to_cluster.insert("rec-6".to_owned(), "cluster-4".to_owned());

    LivingDependencyState {
        strategy_digests,
        metadata_digests,
        vocabulary_digests,
        identity_digests,
        screening_content_digests,
        record_to_source,
        record_to_vocabs,
        record_to_cluster,
    }
}

fn union_sets(
    plans: &[&InvalidationPlan],
    pick: fn(&InvalidationPlan) -> &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for plan in plans {
        out.extend(pick(plan).iter().cloned());
    }
    out
}

fn intersect_sets(
    plans: &[&InvalidationPlan],
    pick: fn(&InvalidationPlan) -> &BTreeSet<String>,
) -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let first = plans
        .first()
        .ok_or("at least one plan is required for intersection")?;
    let mut out = pick(first).clone();
    for plan in plans.iter().skip(1) {
        let candidate = pick(plan);
        out.retain(|item| candidate.contains(item));
    }
    Ok(out)
}

#[test]
fn noop_identity_invariance_preserves_everything() -> TestResult {
    let state = baseline_state();
    let plan = plan_narrow_invalidation(&state, &state)?;

    assert!(plan.changed_axes.is_empty());
    assert!(plan.invalidated_acquisition_sources.is_empty());
    assert!(plan.invalidated_metadata_exports.is_empty());
    assert!(plan.invalidated_dedup_clusters.is_empty());
    assert!(plan.invalidated_screening_records.is_empty());
    assert!(!plan.requires_fresh_live_observation);
    assert_eq!(
        plan.preserved_clean_records,
        set(&["rec-1", "rec-2", "rec-3", "rec-4", "rec-5", "rec-6"])
    );
    assert_eq!(
        plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-2", "cluster-3", "cluster-4"])
    );

    let empty = LivingDependencyState::default();
    let empty_plan = plan_narrow_invalidation(&empty, &empty)?;
    assert!(empty_plan.changed_axes.is_empty());
    assert!(!empty_plan.requires_fresh_live_observation);
    assert!(empty_plan.preserved_clean_records.is_empty());
    assert!(empty_plan.preserved_clean_clusters.is_empty());

    Ok(())
}

#[test]
fn isolated_strategy_change_invalidates_only_acquisition_source() -> TestResult {
    let previous = baseline_state();
    let mut current = previous.clone();
    current
        .strategy_digests
        .insert("src-pubmed".to_owned(), "strat-pubmed-v2".to_owned());

    let plan = plan_narrow_invalidation(&previous, &current)?;

    assert_eq!(
        plan.changed_axes,
        BTreeSet::from([DependencyAxis::Strategy])
    );
    assert_eq!(plan.invalidated_acquisition_sources, set(&["src-pubmed"]));
    assert!(plan.invalidated_metadata_exports.is_empty());
    assert!(plan.invalidated_dedup_clusters.is_empty());
    assert!(plan.invalidated_screening_records.is_empty());
    assert!(plan.requires_fresh_live_observation);
    assert_eq!(
        plan.preserved_clean_records,
        set(&["rec-1", "rec-2", "rec-3", "rec-4", "rec-5", "rec-6"])
    );
    assert_eq!(
        plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-2", "cluster-3", "cluster-4"])
    );

    Ok(())
}

#[test]
fn isolated_metadata_change_invalidates_only_metadata_export() -> TestResult {
    let previous = baseline_state();
    let mut current = previous.clone();
    current
        .metadata_digests
        .insert("rec-3".to_owned(), "meta-rec-3-v2".to_owned());

    let plan = plan_narrow_invalidation(&previous, &current)?;

    assert_eq!(
        plan.changed_axes,
        BTreeSet::from([DependencyAxis::Metadata])
    );
    assert!(plan.invalidated_acquisition_sources.is_empty());
    assert_eq!(plan.invalidated_metadata_exports, set(&["rec-3"]));
    assert!(plan.invalidated_dedup_clusters.is_empty());
    assert!(plan.invalidated_screening_records.is_empty());
    assert!(!plan.requires_fresh_live_observation);
    assert_eq!(
        plan.preserved_clean_records,
        set(&["rec-1", "rec-2", "rec-4", "rec-5", "rec-6"])
    );
    assert_eq!(
        plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-2", "cluster-3", "cluster-4"])
    );

    Ok(())
}

#[test]
fn isolated_vocabulary_change_invalidates_only_bound_records_and_sources() -> TestResult {
    let previous = baseline_state();
    let mut current = previous.clone();
    current
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "mesh-2026-v2".to_owned());

    let plan = plan_narrow_invalidation(&previous, &current)?;

    assert_eq!(
        plan.changed_axes,
        BTreeSet::from([DependencyAxis::Vocabulary])
    );
    assert_eq!(
        plan.invalidated_acquisition_sources,
        set(&["src-pubmed", "src-openalex"])
    );
    assert_eq!(plan.invalidated_metadata_exports, set(&["rec-1", "rec-4"]));
    assert_eq!(plan.invalidated_screening_records, set(&["rec-1", "rec-4"]));
    assert!(plan.invalidated_dedup_clusters.is_empty());
    assert!(plan.requires_fresh_live_observation);
    assert_eq!(
        plan.preserved_clean_records,
        set(&["rec-2", "rec-3", "rec-5", "rec-6"])
    );
    assert_eq!(
        plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-2", "cluster-3", "cluster-4"])
    );

    // Removing a vocabulary still resolves prior record-to-source links.
    let mut removed_vocab = previous.clone();
    removed_vocab.vocabulary_digests.remove("vocab-emtree");
    let removed_plan = plan_narrow_invalidation(&previous, &removed_vocab)?;
    assert_eq!(
        removed_plan.invalidated_acquisition_sources,
        set(&["src-pubmed", "src-openalex"])
    );
    assert_eq!(
        removed_plan.invalidated_screening_records,
        set(&["rec-2", "rec-3"])
    );
    assert!(removed_plan.requires_fresh_live_observation);

    Ok(())
}

#[test]
fn isolated_identity_and_cluster_merge_split_preserves_unrelated_clusters() -> TestResult {
    let previous = baseline_state();

    // Digest change inside cluster-1 invalidates cluster-1 and its peer rec-2.
    let mut digest_changed = previous.clone();
    digest_changed
        .identity_digests
        .insert("rec-1".to_owned(), "ident-rec-1-v2".to_owned());
    let digest_plan = plan_narrow_invalidation(&previous, &digest_changed)?;

    assert_eq!(
        digest_plan.changed_axes,
        BTreeSet::from([DependencyAxis::Identity])
    );
    assert!(digest_plan.invalidated_acquisition_sources.is_empty());
    assert_eq!(digest_plan.invalidated_dedup_clusters, set(&["cluster-1"]));
    assert_eq!(
        digest_plan.invalidated_metadata_exports,
        set(&["rec-1", "rec-2"])
    );
    assert_eq!(
        digest_plan.invalidated_screening_records,
        set(&["rec-1", "rec-2"])
    );
    assert!(!digest_plan.requires_fresh_live_observation);
    assert_eq!(
        digest_plan.preserved_clean_records,
        set(&["rec-3", "rec-4", "rec-5", "rec-6"])
    );
    assert_eq!(
        digest_plan.preserved_clean_clusters,
        set(&["cluster-2", "cluster-3", "cluster-4"])
    );

    // Cluster split/merge: rec-5 moves from cluster-3 (with rec-4) into cluster-2 (with rec-3).
    let mut moved = previous.clone();
    moved
        .record_to_cluster
        .insert("rec-5".to_owned(), "cluster-2".to_owned());
    let move_plan = plan_narrow_invalidation(&previous, &moved)?;

    assert_eq!(
        move_plan.changed_axes,
        BTreeSet::from([DependencyAxis::Identity])
    );
    assert!(move_plan.invalidated_acquisition_sources.is_empty());
    assert_eq!(
        move_plan.invalidated_dedup_clusters,
        set(&["cluster-2", "cluster-3"])
    );
    assert_eq!(
        move_plan.invalidated_metadata_exports,
        set(&["rec-3", "rec-4", "rec-5"])
    );
    assert_eq!(
        move_plan.invalidated_screening_records,
        set(&["rec-3", "rec-4", "rec-5"])
    );
    assert!(!move_plan.requires_fresh_live_observation);
    assert_eq!(
        move_plan.preserved_clean_records,
        set(&["rec-1", "rec-2", "rec-6"])
    );
    assert_eq!(
        move_plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-4"])
    );

    Ok(())
}

#[test]
fn screening_content_change_invalidates_screening_and_cluster_without_metadata_or_live_fetch()
-> TestResult {
    let previous = baseline_state();
    let mut current = previous.clone();
    current
        .screening_content_digests
        .insert("rec-4".to_owned(), "screen-rec-4-v2".to_owned());

    let plan = plan_narrow_invalidation(&previous, &current)?;

    assert!(plan.changed_axes.is_empty());
    assert!(plan.invalidated_acquisition_sources.is_empty());
    assert!(plan.invalidated_metadata_exports.is_empty());
    assert_eq!(plan.invalidated_dedup_clusters, set(&["cluster-3"]));
    assert_eq!(plan.invalidated_screening_records, set(&["rec-4"]));
    assert!(!plan.requires_fresh_live_observation);
    assert_eq!(
        plan.preserved_clean_records,
        set(&["rec-1", "rec-2", "rec-3", "rec-5", "rec-6"])
    );
    assert_eq!(
        plan.preserved_clean_clusters,
        set(&["cluster-1", "cluster-2", "cluster-4"])
    );

    Ok(())
}

#[test]
fn metamorphic_union_of_all_four_axes_matches_combined_plan() -> TestResult {
    let base = baseline_state();

    let mut strat_state = base.clone();
    strat_state
        .strategy_digests
        .insert("src-cochrane".to_owned(), "strat-cochrane-v2".to_owned());

    let mut meta_state = base.clone();
    meta_state
        .metadata_digests
        .insert("rec-2".to_owned(), "meta-rec-2-v2".to_owned());

    let mut vocab_state = base.clone();
    vocab_state
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "mesh-2026-v2".to_owned());

    let mut ident_state = base.clone();
    ident_state
        .record_to_cluster
        .insert("rec-5".to_owned(), "cluster-2".to_owned());

    let mut combined_state = base.clone();
    combined_state
        .strategy_digests
        .insert("src-cochrane".to_owned(), "strat-cochrane-v2".to_owned());
    combined_state
        .metadata_digests
        .insert("rec-2".to_owned(), "meta-rec-2-v2".to_owned());
    combined_state
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "mesh-2026-v2".to_owned());
    combined_state
        .record_to_cluster
        .insert("rec-5".to_owned(), "cluster-2".to_owned());

    let p_strat = plan_narrow_invalidation(&base, &strat_state)?;
    let p_meta = plan_narrow_invalidation(&base, &meta_state)?;
    let p_vocab = plan_narrow_invalidation(&base, &vocab_state)?;
    let p_ident = plan_narrow_invalidation(&base, &ident_state)?;
    let p_combined = plan_narrow_invalidation(&base, &combined_state)?;

    let single_plans = [&p_strat, &p_meta, &p_vocab, &p_ident];

    let mut expected_axes = BTreeSet::new();
    for plan in &single_plans {
        expected_axes.extend(plan.changed_axes.iter().copied());
    }
    assert_eq!(p_combined.changed_axes, expected_axes);

    assert_eq!(
        p_combined.invalidated_acquisition_sources,
        union_sets(&single_plans, |p| &p.invalidated_acquisition_sources)
    );
    assert_eq!(
        p_combined.invalidated_metadata_exports,
        union_sets(&single_plans, |p| &p.invalidated_metadata_exports)
    );
    assert_eq!(
        p_combined.invalidated_dedup_clusters,
        union_sets(&single_plans, |p| &p.invalidated_dedup_clusters)
    );
    assert_eq!(
        p_combined.invalidated_screening_records,
        union_sets(&single_plans, |p| &p.invalidated_screening_records)
    );
    assert_eq!(
        p_combined.requires_fresh_live_observation,
        single_plans
            .iter()
            .any(|plan| plan.requires_fresh_live_observation)
    );
    assert_eq!(
        p_combined.preserved_clean_records,
        intersect_sets(&single_plans, |p| &p.preserved_clean_records)?
    );
    assert_eq!(
        p_combined.preserved_clean_clusters,
        intersect_sets(&single_plans, |p| &p.preserved_clean_clusters)?
    );
    assert!(p_combined.preserved_clean_records.contains("rec-6"));
    assert!(p_combined.preserved_clean_clusters.contains("cluster-4"));

    Ok(())
}

#[test]
fn metamorphic_union_holds_with_overlapping_targets() -> TestResult {
    let base = baseline_state();

    let mut strat_state = base.clone();
    strat_state
        .strategy_digests
        .insert("src-pubmed".to_owned(), "strat-pubmed-v2".to_owned());

    let mut meta_state = base.clone();
    meta_state
        .metadata_digests
        .insert("rec-1".to_owned(), "meta-rec-1-v2".to_owned());

    let mut vocab_state = base.clone();
    vocab_state
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "mesh-2026-v2".to_owned());

    let mut ident_state = base.clone();
    ident_state
        .identity_digests
        .insert("rec-1".to_owned(), "ident-rec-1-v2".to_owned());

    let mut combined_state = base.clone();
    combined_state
        .strategy_digests
        .insert("src-pubmed".to_owned(), "strat-pubmed-v2".to_owned());
    combined_state
        .metadata_digests
        .insert("rec-1".to_owned(), "meta-rec-1-v2".to_owned());
    combined_state
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "mesh-2026-v2".to_owned());
    combined_state
        .identity_digests
        .insert("rec-1".to_owned(), "ident-rec-1-v2".to_owned());

    let p_strat = plan_narrow_invalidation(&base, &strat_state)?;
    let p_meta = plan_narrow_invalidation(&base, &meta_state)?;
    let p_vocab = plan_narrow_invalidation(&base, &vocab_state)?;
    let p_ident = plan_narrow_invalidation(&base, &ident_state)?;
    let p_combined = plan_narrow_invalidation(&base, &combined_state)?;
    let single_plans = [&p_strat, &p_meta, &p_vocab, &p_ident];

    assert_eq!(
        p_combined.invalidated_acquisition_sources,
        union_sets(&single_plans, |p| &p.invalidated_acquisition_sources)
    );
    assert_eq!(
        p_combined.invalidated_metadata_exports,
        union_sets(&single_plans, |p| &p.invalidated_metadata_exports)
    );
    assert_eq!(
        p_combined.invalidated_dedup_clusters,
        union_sets(&single_plans, |p| &p.invalidated_dedup_clusters)
    );
    assert_eq!(
        p_combined.invalidated_screening_records,
        union_sets(&single_plans, |p| &p.invalidated_screening_records)
    );
    assert_eq!(
        p_combined.preserved_clean_records,
        intersect_sets(&single_plans, |p| &p.preserved_clean_records)?
    );
    assert_eq!(
        p_combined.preserved_clean_clusters,
        intersect_sets(&single_plans, |p| &p.preserved_clean_clusters)?
    );

    Ok(())
}

#[test]
fn fail_closed_rejects_blank_and_control_char_keys_and_values() -> TestResult {
    let valid = baseline_state();
    let mut bad_cases: Vec<LivingDependencyState> = Vec::new();

    let mut blank_strategy_key = valid.clone();
    blank_strategy_key
        .strategy_digests
        .insert("   ".to_owned(), "digest".to_owned());
    bad_cases.push(blank_strategy_key);

    let mut blank_strategy_val = valid.clone();
    blank_strategy_val
        .strategy_digests
        .insert("src-pubmed".to_owned(), String::new());
    bad_cases.push(blank_strategy_val);

    let mut ctrl_metadata_key = valid.clone();
    ctrl_metadata_key
        .metadata_digests
        .insert("rec\n1".to_owned(), "digest".to_owned());
    bad_cases.push(ctrl_metadata_key);

    let mut blank_vocab_val = valid.clone();
    blank_vocab_val
        .vocabulary_digests
        .insert("vocab-mesh".to_owned(), "\t".to_owned());
    bad_cases.push(blank_vocab_val);

    let mut ctrl_identity_val = valid.clone();
    ctrl_identity_val
        .identity_digests
        .insert("rec-1".to_owned(), "ident\0v1".to_owned());
    bad_cases.push(ctrl_identity_val);

    let mut blank_screening_val = valid.clone();
    blank_screening_val
        .screening_content_digests
        .insert("rec-1".to_owned(), " ".to_owned());
    bad_cases.push(blank_screening_val);

    let mut blank_source_ref = valid.clone();
    blank_source_ref
        .record_to_source
        .insert("rec-1".to_owned(), String::new());
    bad_cases.push(blank_source_ref);

    let mut blank_vocab_ref = valid.clone();
    blank_vocab_ref
        .record_to_vocabs
        .insert("rec-1".to_owned(), set(&["  "]));
    bad_cases.push(blank_vocab_ref);

    let mut ctrl_cluster_ref = valid.clone();
    ctrl_cluster_ref
        .record_to_cluster
        .insert("rec-1".to_owned(), "cluster\x1b1".to_owned());
    bad_cases.push(ctrl_cluster_ref);

    for invalid in &bad_cases {
        assert!(matches!(
            invalid.validate(),
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
        assert!(matches!(
            plan_narrow_invalidation(invalid, &valid),
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
        assert!(matches!(
            plan_narrow_invalidation(&valid, invalid),
            Err(LivingError::Contract(ContractError::Invariant(_)))
        ));
    }

    Ok(())
}
