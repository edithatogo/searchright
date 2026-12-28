//! Integration tests for Track 39.4 BDD baseline measurements and solver reuse evaluation.

use std::error::Error;

use evidence_search_core::QueryEquivalenceBudget;
use searchright_validation::engine_benchmark::{
    AdoptionDecision, EngineMeasurementReport, WorkloadMeasurement, measure_bdd_engine_baseline,
};

type TestResult = Result<(), Box<dyn Error>>;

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
fn baseline_measurement_reports_five_workloads_and_retains_baseline() -> TestResult {
    let report = measure_bdd_engine_baseline(QueryEquivalenceBudget::default())?;

    assert_eq!(report.decision, AdoptionDecision::RetainBaseline);
    assert_eq!(report.workloads.len(), 5);

    let ids: Vec<&str> = report
        .workloads
        .iter()
        .map(|workload| workload.workload_id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "simple_4var",
            "pico_16var",
            "vocab_trunc_24var",
            "proximity_32var",
            "budget_stress_probe",
        ]
    );

    let expected_normal = [
        ("simple_4var", 4_usize, "equivalent"),
        ("pico_16var", 16_usize, "broadened_superset"),
        ("vocab_trunc_24var", 24_usize, "broadened_superset"),
        ("proximity_32var", 32_usize, "broadened_superset"),
    ];

    for (workload_id, expected_vars, expected_tag) in expected_normal {
        let measurement = find_workload(&report, workload_id)?;
        assert!(
            measurement.within_budget,
            "workload `{workload_id}` should complete within default budget"
        );
        assert_eq!(measurement.variables, expected_vars);
        assert_eq!(measurement.classification_tag, expected_tag);
        assert!(measurement.input_nodes >= 2);
        assert!(measurement.bdd_nodes >= 2);
        assert!(measurement.work_units > 0);
    }

    let stress = find_workload(&report, "budget_stress_probe")?;
    assert!(!stress.within_budget);
    assert_eq!(stress.classification_tag, "unknown:budget_exceeded");
    assert_eq!(stress.variables, 0);
    assert_eq!(stress.input_nodes, 0);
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
fn tighter_variable_budget_marks_larger_workloads_budget_exceeded() -> TestResult {
    let tight = QueryEquivalenceBudget {
        max_variables: 20,
        ..QueryEquivalenceBudget::default()
    };
    let report = measure_bdd_engine_baseline(tight)?;

    assert!(find_workload(&report, "simple_4var")?.within_budget);
    assert!(find_workload(&report, "pico_16var")?.within_budget);

    for exceeded_id in [
        "vocab_trunc_24var",
        "proximity_32var",
        "budget_stress_probe",
    ] {
        let measurement = find_workload(&report, exceeded_id)?;
        assert!(!measurement.within_budget);
        assert_eq!(measurement.classification_tag, "unknown:budget_exceeded");
    }

    Ok(())
}

#[test]
fn engine_measurement_report_roundtrips_json() -> TestResult {
    let report = measure_bdd_engine_baseline(QueryEquivalenceBudget::default())?;
    let json = serde_json::to_string(&report)?;
    assert!(json.contains("\"retain_baseline\""));
    let decoded: EngineMeasurementReport = serde_json::from_str(&json)?;
    assert_eq!(decoded, report);
    Ok(())
}

#[test]
fn invalid_budget_fails_closed() {
    let zero_vars = QueryEquivalenceBudget {
        max_variables: 0,
        ..QueryEquivalenceBudget::default()
    };
    assert!(measure_bdd_engine_baseline(zero_vars).is_err());

    let one_bdd_node = QueryEquivalenceBudget {
        max_bdd_nodes: 1,
        ..QueryEquivalenceBudget::default()
    };
    assert!(measure_bdd_engine_baseline(one_bdd_node).is_err());
}
