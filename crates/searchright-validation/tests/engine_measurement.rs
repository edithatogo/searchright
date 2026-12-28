//! Integration tests for Track 39.4 BDD baseline measurements and solver reuse evaluation.

use std::error::Error;

use searchright_validation::ValidationError;
use searchright_validation::engine_benchmark::{
    AdoptionDecision, EngineMeasurementReport, WorkloadMeasurement,
    evaluate_bdd_engine_measurements,
};

type TestResult = Result<(), Box<dyn Error>>;

fn sample_workloads() -> Vec<WorkloadMeasurement> {
    vec![
        WorkloadMeasurement {
            workload_id: "simple_4var".to_owned(),
            variables: 4,
            input_nodes: 7,
            bdd_nodes: 6,
            work_units: 18,
            classification_tag: "equivalent".to_owned(),
            within_budget: true,
        },
        WorkloadMeasurement {
            workload_id: "pico_16var".to_owned(),
            variables: 16,
            input_nodes: 35,
            bdd_nodes: 22,
            work_units: 140,
            classification_tag: "broadened_superset".to_owned(),
            within_budget: true,
        },
        WorkloadMeasurement {
            workload_id: "vocab_trunc_24var".to_owned(),
            variables: 24,
            input_nodes: 8,
            bdd_nodes: 28,
            work_units: 220,
            classification_tag: "broadened_superset".to_owned(),
            within_budget: true,
        },
        WorkloadMeasurement {
            workload_id: "proximity_32var".to_owned(),
            variables: 32,
            input_nodes: 31,
            bdd_nodes: 46,
            work_units: 410,
            classification_tag: "broadened_superset".to_owned(),
            within_budget: true,
        },
        WorkloadMeasurement {
            workload_id: "budget_stress_probe".to_owned(),
            variables: 0,
            input_nodes: 0,
            bdd_nodes: 0,
            work_units: 0,
            classification_tag: "unknown:budget_exceeded".to_owned(),
            within_budget: false,
        },
    ]
}

fn find_workload<'a>(
    report: &'a EngineMeasurementReport,
    workload_id: &str,
) -> Result<&'a WorkloadMeasurement, Box<dyn Error>> {
    report
        .workloads
        .iter()
        .find(|workload| workload.workload_id == workload_id)
        .ok_or_else(|| format!("missing workload `{workload_id}`").into())
}

#[test]
fn valid_workloads_produce_retain_baseline_report_and_solver_evaluations() -> TestResult {
    let report = evaluate_bdd_engine_measurements(sample_workloads())?;

    assert_eq!(report.decision, AdoptionDecision::RetainBaseline);
    assert_eq!(report.workloads.len(), 5);

    let simple = find_workload(&report, "simple_4var")?;
    assert!(simple.within_budget);
    assert_eq!(simple.variables, 4);
    assert_eq!(simple.classification_tag, "equivalent");

    let stress = find_workload(&report, "budget_stress_probe")?;
    assert!(!stress.within_budget);
    assert_eq!(stress.classification_tag, "unknown:budget_exceeded");
    assert_eq!(stress.bdd_nodes, 0);
    assert_eq!(stress.work_units, 0);

    let oxidd = report
        .evaluations
        .iter()
        .find(|eval| eval.candidate == "oxidd")
        .ok_or("missing oxidd solver evaluation")?;
    let smt = report
        .evaluations
        .iter()
        .find(|eval| eval.candidate == "smt_z3_or_sat")
        .ok_or("missing smt_z3_or_sat solver evaluation")?;

    for eval in [oxidd, smt] {
        assert_eq!(eval.decision, AdoptionDecision::RetainBaseline);
        assert!(!eval.memory_assessment.trim().is_empty());
        assert!(!eval.security_and_vet_assessment.trim().is_empty());
        assert!(!eval.msrv_assessment.trim().is_empty());
        assert!(!eval.licence_assessment.trim().is_empty());
        assert!(!eval.maintenance_assessment.trim().is_empty());
        assert!(!eval.parity_assessment.trim().is_empty());
    }

    assert!(!report.revisit_triggers.is_empty());
    assert!(!report.claim_boundary.trim().is_empty());

    Ok(())
}

#[test]
fn engine_measurement_report_roundtrips_yaml() -> TestResult {
    let report = evaluate_bdd_engine_measurements(sample_workloads())?;
    let yaml = noyalib::to_string(&report)?;
    assert!(yaml.contains("retain_baseline"));
    let decoded: EngineMeasurementReport = noyalib::from_str(&yaml)?;
    assert_eq!(decoded, report);
    Ok(())
}

#[test]
fn invalid_workloads_fail_closed_with_invariant_error() -> TestResult {
    // Empty workload list
    assert!(matches!(
        evaluate_bdd_engine_measurements(Vec::new()),
        Err(ValidationError::Invariant(_))
    ));

    // Blank workload_id
    let mut blank_id = sample_workloads();
    if let Some(first) = blank_id.first_mut() {
        first.workload_id = "   ".to_owned();
    }
    assert!(matches!(
        evaluate_bdd_engine_measurements(blank_id),
        Err(ValidationError::Invariant(_))
    ));

    // Duplicate workload_id
    let mut duplicate_id = sample_workloads();
    if let Some(second) = duplicate_id.get_mut(1) {
        second.workload_id = "simple_4var".to_owned();
    }
    assert!(matches!(
        evaluate_bdd_engine_measurements(duplicate_id),
        Err(ValidationError::Invariant(_))
    ));

    // In-budget workload with bdd_nodes < 2
    let mut low_bdd_nodes = sample_workloads();
    if let Some(first) = low_bdd_nodes.first_mut() {
        first.bdd_nodes = 1;
    }
    assert!(matches!(
        evaluate_bdd_engine_measurements(low_bdd_nodes),
        Err(ValidationError::Invariant(_))
    ));

    // In-budget workload with work_units == 0
    let mut zero_work = sample_workloads();
    if let Some(first) = zero_work.first_mut() {
        first.work_units = 0;
    }
    assert!(matches!(
        evaluate_bdd_engine_measurements(zero_work),
        Err(ValidationError::Invariant(_))
    ));

    // Out-of-budget workload with blank classification_tag
    let mut blank_out_of_budget_tag = sample_workloads();
    if let Some(last) = blank_out_of_budget_tag.last_mut() {
        last.classification_tag = "   ".to_owned();
    }
    assert!(matches!(
        evaluate_bdd_engine_measurements(blank_out_of_budget_tag),
        Err(ValidationError::Invariant(_))
    ));

    Ok(())
}
