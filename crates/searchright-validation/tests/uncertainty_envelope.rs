//! Integration tests for Track 43.3 interpretation uncertainty envelopes.

use std::collections::BTreeSet;
use std::error::Error;

use searchright_validation::ValidationError;
use searchright_validation::uncertainty_envelope::{
    InterpretationUncertaintyEnvelope, PairwiseRecordSetDiff, ScenarioRetrievalObservation,
    compute_interpretation_envelope,
};

type TestResult = Result<(), Box<dyn Error>>;

fn string_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn observation(
    scenario_id: &str,
    mode_label: &str,
    snapshot_epoch: &str,
    records: &[&str],
    is_historical_snapshot: bool,
) -> ScenarioRetrievalObservation {
    ScenarioRetrievalObservation {
        scenario_id: scenario_id.to_owned(),
        mode_label: mode_label.to_owned(),
        snapshot_epoch: snapshot_epoch.to_owned(),
        retrieved_record_ids: string_set(records),
        is_historical_snapshot,
    }
}

#[test]
fn same_epoch_multiverse_envelope_computes_exact_bounds_and_retention() -> TestResult {
    let observations = vec![
        observation(
            "s1-broad",
            "broad-sensitivity",
            "2026-12-01",
            &["rec-1", "rec-2", "rec-3"],
            false,
        ),
        observation(
            "s2-precise",
            "high-precision",
            "2026-12-01",
            &["rec-2", "rec-3", "rec-4", "rec-5"],
            false,
        ),
        observation(
            "s3-balanced",
            "balanced-mesh",
            "2026-12-01",
            &["rec-1", "rec-2", "rec-3", "rec-4"],
            false,
        ),
    ];
    let known_seeds = string_set(&["rec-1", "rec-2", "rec-seed-missing"]);

    let envelope =
        compute_interpretation_envelope("env-same-epoch", &observations, &known_seeds, false)?;

    assert_eq!(envelope.report_id, "env-same-epoch");
    assert_eq!(envelope.scenario_count, 3);
    assert_eq!(envelope.min_retrieved_count, 3);
    assert_eq!(envelope.max_retrieved_count, 4);
    assert_eq!(envelope.core_intersection_count, 2);
    assert_eq!(envelope.multiverse_union_count, 5);
    assert_eq!(envelope.known_seed_count, 3);
    assert_eq!(envelope.min_seed_retention_bps, Some(3_333));
    assert_eq!(envelope.max_seed_retention_bps, Some(6_666));
    assert!(envelope.index_drift_separated);
    assert!(!envelope.historical_drift_identifiable);
    assert!(!envelope.is_frequentist_confidence_interval);
    assert!(
        envelope
            .claim_boundary
            .contains("frequentist confidence intervals")
    );
    assert!(envelope.claim_boundary.contains("historical snapshots"));

    assert_eq!(
        envelope.pairwise_diffs,
        vec![
            PairwiseRecordSetDiff {
                left_scenario_id: "s1-broad".to_owned(),
                right_scenario_id: "s2-precise".to_owned(),
                shared_count: 2,
                left_only_count: 1,
                right_only_count: 2,
                union_count: 5,
                jaccard_bps: 4_000,
                same_snapshot_epoch: true,
                index_drift_confounded: false,
            },
            PairwiseRecordSetDiff {
                left_scenario_id: "s1-broad".to_owned(),
                right_scenario_id: "s3-balanced".to_owned(),
                shared_count: 3,
                left_only_count: 0,
                right_only_count: 1,
                union_count: 4,
                jaccard_bps: 7_500,
                same_snapshot_epoch: true,
                index_drift_confounded: false,
            },
            PairwiseRecordSetDiff {
                left_scenario_id: "s2-precise".to_owned(),
                right_scenario_id: "s3-balanced".to_owned(),
                shared_count: 3,
                left_only_count: 1,
                right_only_count: 1,
                union_count: 5,
                jaccard_bps: 6_000,
                same_snapshot_epoch: true,
                index_drift_confounded: false,
            },
        ]
    );

    let encoded = noyalib::to_string(&envelope)?;
    let decoded: InterpretationUncertaintyEnvelope = noyalib::from_str(&encoded)?;
    assert_eq!(decoded, envelope);
    Ok(())
}

#[test]
fn mixed_epoch_non_historical_observations_flag_index_drift_confounded() -> TestResult {
    let observations = vec![
        observation("s1", "baseline", "2026-11-01", &["rec-1", "rec-2"], true),
        observation("s2", "rerun-live", "2026-12-01", &["rec-2", "rec-3"], false),
    ];
    let known_seeds = string_set(&["rec-1", "rec-2"]);

    let envelope = compute_interpretation_envelope(
        "env-mixed-non-historical",
        &observations,
        &known_seeds,
        false,
    )?;

    assert!(!envelope.index_drift_separated);
    assert!(!envelope.historical_drift_identifiable);
    assert!(!envelope.is_frequentist_confidence_interval);
    assert_eq!(envelope.pairwise_diffs.len(), 1);
    let diff = envelope
        .pairwise_diffs
        .first()
        .ok_or("expected one pairwise diff")?;
    assert!(!diff.same_snapshot_epoch);
    assert!(diff.index_drift_confounded);
    assert_eq!(diff.shared_count, 1);
    assert_eq!(diff.left_only_count, 1);
    assert_eq!(diff.right_only_count, 1);
    assert_eq!(diff.union_count, 3);
    assert_eq!(diff.jaccard_bps, 3_333);
    Ok(())
}

#[test]
fn mixed_epoch_historical_snapshots_enable_historical_drift_identification() -> TestResult {
    let observations = vec![
        observation(
            "s-t1",
            "snapshot-jan",
            "2026-01-15",
            &["rec-1", "rec-2"],
            true,
        ),
        observation(
            "s-t2",
            "snapshot-jun",
            "2026-06-15",
            &["rec-1", "rec-2", "rec-3"],
            true,
        ),
    ];
    let known_seeds = string_set(&["rec-1"]);

    let envelope = compute_interpretation_envelope(
        "env-historical-drift",
        &observations,
        &known_seeds,
        false,
    )?;

    assert!(!envelope.index_drift_separated);
    assert!(envelope.historical_drift_identifiable);
    assert_eq!(envelope.min_seed_retention_bps, Some(10_000));
    assert_eq!(envelope.max_seed_retention_bps, Some(10_000));
    let diff = envelope
        .pairwise_diffs
        .first()
        .ok_or("expected one pairwise diff")?;
    assert!(!diff.same_snapshot_epoch);
    assert!(diff.index_drift_confounded);
    assert_eq!(diff.jaccard_bps, 6_666);

    let same_epoch_historical = vec![
        observation("s-a", "variant-a", "2026-01-15", &["rec-1"], true),
        observation("s-b", "variant-b", "2026-01-15", &["rec-1", "rec-2"], true),
    ];
    let single_epoch_env = compute_interpretation_envelope(
        "env-single-epoch-historical",
        &same_epoch_historical,
        &known_seeds,
        false,
    )?;
    assert!(single_epoch_env.index_drift_separated);
    assert!(!single_epoch_env.historical_drift_identifiable);
    Ok(())
}

#[test]
fn envelope_output_is_invariant_to_input_observation_permutation() -> TestResult {
    let obs_alpha = observation(
        "alpha",
        "mode-alpha",
        "2026-12-01",
        &["rec-1", "rec-2"],
        false,
    );
    let obs_beta = observation(
        "beta",
        "mode-beta",
        "2026-12-01",
        &["rec-2", "rec-3", "rec-4"],
        false,
    );
    let obs_gamma = observation(
        "gamma",
        "mode-gamma",
        "2026-12-02",
        &["rec-1", "rec-4"],
        false,
    );
    let known_seeds = string_set(&["rec-1", "rec-3"]);

    let canonical_order = vec![obs_alpha.clone(), obs_beta.clone(), obs_gamma.clone()];
    let permuted_order = vec![obs_gamma, obs_alpha, obs_beta];

    let canonical_envelope =
        compute_interpretation_envelope("env-order", &canonical_order, &known_seeds, false)?;
    let permuted_envelope =
        compute_interpretation_envelope("env-order", &permuted_order, &known_seeds, false)?;

    assert_eq!(permuted_envelope, canonical_envelope);
    let first_diff = canonical_envelope
        .pairwise_diffs
        .first()
        .ok_or("expected first pairwise diff")?;
    assert_eq!(first_diff.left_scenario_id, "alpha");
    assert_eq!(first_diff.right_scenario_id, "beta");
    Ok(())
}

#[test]
fn empty_known_seeds_and_empty_record_sets_follow_boundary_rules() -> TestResult {
    let observations = vec![
        observation("s-empty-a", "mode-a", "2026-12-01", &[], false),
        observation("s-empty-b", "mode-b", "2026-12-01", &[], false),
    ];
    let empty_seeds = BTreeSet::new();

    let envelope =
        compute_interpretation_envelope("env-empty-sets", &observations, &empty_seeds, false)?;

    assert_eq!(envelope.min_retrieved_count, 0);
    assert_eq!(envelope.max_retrieved_count, 0);
    assert_eq!(envelope.core_intersection_count, 0);
    assert_eq!(envelope.multiverse_union_count, 0);
    assert_eq!(envelope.known_seed_count, 0);
    assert_eq!(envelope.min_seed_retention_bps, None);
    assert_eq!(envelope.max_seed_retention_bps, None);

    let diff = envelope
        .pairwise_diffs
        .first()
        .ok_or("expected one pairwise diff")?;
    assert_eq!(diff.shared_count, 0);
    assert_eq!(diff.left_only_count, 0);
    assert_eq!(diff.right_only_count, 0);
    assert_eq!(diff.union_count, 0);
    assert_eq!(diff.jaccard_bps, 10_000);
    Ok(())
}

#[test]
fn fail_closed_rejections_cover_ci_claim_cardinality_duplicates_and_invalid_strings() -> TestResult
{
    let valid_pair = vec![
        observation("s1", "mode-1", "2026-12-01", &["rec-1"], false),
        observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
    ];
    let valid_seeds = string_set(&["rec-1"]);

    // Frequentist confidence interval misrepresentation
    let Err(ci_err) = compute_interpretation_envelope("env-ci", &valid_pair, &valid_seeds, true)
    else {
        return Err("claim_as_confidence_interval == true must fail closed".into());
    };
    assert!(matches!(
        ci_err,
        ValidationError::Invariant(ref msg)
            if msg == "an interpretation uncertainty envelope is not a frequentist confidence interval"
    ));

    // Less than 2 observations
    assert!(matches!(
        compute_interpretation_envelope("env-zero", &[], &valid_seeds, false),
        Err(ValidationError::Invariant(_))
    ));
    let single = vec![observation("s1", "mode-1", "2026-12-01", &["rec-1"], false)];
    assert!(matches!(
        compute_interpretation_envelope("env-one", &single, &valid_seeds, false),
        Err(ValidationError::Invariant(_))
    ));

    // Duplicate scenario_id
    let duplicate = vec![
        observation("dup", "mode-1", "2026-12-01", &["rec-1"], false),
        observation("dup", "mode-2", "2026-12-01", &["rec-2"], false),
    ];
    assert!(matches!(
        compute_interpretation_envelope("env-dup", &duplicate, &valid_seeds, false),
        Err(ValidationError::Invariant(_))
    ));

    // Blank and control-char report_id
    for invalid_report in ["", "   ", "rep\n1"] {
        assert!(matches!(
            compute_interpretation_envelope(invalid_report, &valid_pair, &valid_seeds, false),
            Err(ValidationError::Invariant(_))
        ));
    }

    // Blank and control-char scenario_id, mode_label, snapshot_epoch, record IDs, and seed IDs
    let invalid_scenarios = vec![
        vec![
            observation("   ", "mode-1", "2026-12-01", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1\t", "mode-1", "2026-12-01", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "", "2026-12-01", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "mode\x001", "2026-12-01", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "mode-1", "  ", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "mode-1", "2026\r12", &["rec-1"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "mode-1", "2026-12-01", &["  "], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
        vec![
            observation("s1", "mode-1", "2026-12-01", &["rec\x07"], false),
            observation("s2", "mode-2", "2026-12-01", &["rec-2"], false),
        ],
    ];
    for bad_observations in invalid_scenarios {
        assert!(matches!(
            compute_interpretation_envelope("env-bad-obs", &bad_observations, &valid_seeds, false),
            Err(ValidationError::Invariant(_))
        ));
    }

    for bad_seed in ["", "   ", "seed\n1"] {
        let bad_seed_set = string_set(&[bad_seed]);
        assert!(matches!(
            compute_interpretation_envelope("env-bad-seed", &valid_pair, &bad_seed_set, false),
            Err(ValidationError::Invariant(_))
        ));
    }

    // Serde deny_unknown_fields check
    let unknown_field_yaml = "\
scenario_id: s1
mode_label: m1
snapshot_epoch: e1
retrieved_record_ids: []
is_historical_snapshot: false
extra_field: unexpected
";
    assert!(noyalib::from_str::<ScenarioRetrievalObservation>(unknown_field_yaml).is_err());

    Ok(())
}
