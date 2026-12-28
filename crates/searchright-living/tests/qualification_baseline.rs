//! Integration tests for Track 41.5 living-review baseline qualification against Salsa and DVC.

use std::error::Error;

use searchright_living::qualification::{
    LivingQualificationReport, LivingRuntimeDecision, LivingWorkloadSample, ToolQualificationEntry,
    measure_living_baseline,
};

type TestResult = Result<(), Box<dyn Error>>;

fn find_workload<'a>(
    report: &'a LivingQualificationReport,
    workload_id: &str,
) -> Result<&'a LivingWorkloadSample, Box<dyn Error>> {
    report
        .workloads
        .iter()
        .find(|workload| workload.workload_id == workload_id)
        .ok_or_else(|| format!("missing workload `{workload_id}`").into())
}

fn find_evaluation<'a>(
    report: &'a LivingQualificationReport,
    candidate: &str,
) -> Result<&'a ToolQualificationEntry, Box<dyn Error>> {
    report
        .evaluations
        .iter()
        .find(|entry| entry.candidate == candidate)
        .ok_or_else(|| format!("missing tool evaluation `{candidate}`").into())
}

#[test]
fn baseline_qualification_matches_cold_replay_and_verifies_cutoffs() -> TestResult {
    let report = measure_living_baseline()?;

    assert_eq!(report.decision, LivingRuntimeDecision::RetainBaseline);
    assert_eq!(report.workloads.len(), 4);
    assert!(
        report
            .workloads
            .iter()
            .all(|workload| workload.matches_cold_replay)
    );

    let initial = find_workload(&report, "initial_baseline_wave")?;
    assert_eq!(initial.reused_clean_nodes, 0);
    assert!(initial.recomputed_nodes > 0);
    assert!(initial.full_dedup_pass);

    let provenance_refresh = find_workload(&report, "provenance_receipt_refresh")?;
    assert!(provenance_refresh.early_cutoff_nodes > 0);
    assert!(!provenance_refresh.full_dedup_pass);
    assert!(provenance_refresh.reused_clean_nodes > 0);
    assert!(provenance_refresh.recomputed_unchanged_nodes > 0);

    let criterion_amendment = find_workload(&report, "single_criterion_amendment")?;
    assert!(criterion_amendment.reused_clean_nodes > 0);
    assert!(criterion_amendment.recomputed_nodes > 0);
    assert!(!criterion_amendment.full_dedup_pass);

    let record_addition = find_workload(&report, "localized_record_addition")?;
    assert!(record_addition.reused_clean_nodes > 0);
    assert!(record_addition.full_dedup_pass);

    Ok(())
}

#[test]
fn evaluations_revisit_triggers_boundary_and_json_roundtrip_hold() -> TestResult {
    let report = measure_living_baseline()?;

    let salsa = find_evaluation(&report, "salsa")?;
    assert_eq!(salsa.decision, LivingRuntimeDecision::RetainBaseline);
    assert!(!salsa.value_assessment.trim().is_empty());
    assert!(!salsa.maintenance_and_vet_assessment.trim().is_empty());
    assert!(!salsa.msrv_and_safety_assessment.trim().is_empty());
    assert!(!salsa.rollback_plan.trim().is_empty());

    let dvc = find_evaluation(&report, "dvc")?;
    assert_eq!(
        dvc.decision,
        LivingRuntimeDecision::AdoptOptionalExternalOrchestrator
    );
    assert!(!dvc.value_assessment.trim().is_empty());
    assert!(!dvc.maintenance_and_vet_assessment.trim().is_empty());
    assert!(!dvc.msrv_and_safety_assessment.trim().is_empty());
    assert!(!dvc.rollback_plan.trim().is_empty());

    assert!(!report.revisit_triggers.is_empty());
    assert!(
        report
            .revisit_triggers
            .iter()
            .all(|trigger| !trigger.trim().is_empty())
    );

    let boundary_lower = report.claim_boundary.to_ascii_lowercase();
    assert!(boundary_lower.contains("fresh live source observations"));
    assert!(boundary_lower.contains("never inferred from cache"));

    let encoded = serde_json::to_string(&report)?;
    let decoded: LivingQualificationReport = serde_json::from_str(&encoded)?;
    assert_eq!(decoded, report);

    Ok(())
}
