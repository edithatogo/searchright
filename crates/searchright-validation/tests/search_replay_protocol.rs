//! Integration tests for Track 43.5 SEARCH-REPLAY protocol and sampling validation.

use std::error::Error;

use searchright_validation::ValidationError;
use searchright_validation::search_replay::{
    SamplingFrameEntry, SearchReplayPhase, SearchReplayProtocolContract,
    SearchReplayProtocolReport, SearchReplayStratum, validate_search_replay_protocol,
};

type TestResult = Result<(), Box<dyn Error>>;

const STRATA: [SearchReplayStratum; 3] = [
    SearchReplayStratum::Biomedical,
    SearchReplayStratum::SocialEnvironmental,
    SearchReplayStratum::BibliometricScientometric,
];

const fn stratum_slug(stratum: SearchReplayStratum) -> &'static str {
    match stratum {
        SearchReplayStratum::Biomedical => "bio",
        SearchReplayStratum::SocialEnvironmental => "socenv",
        SearchReplayStratum::BibliometricScientometric => "biblio",
    }
}

fn build_entries(phase: SearchReplayPhase, per_stratum: usize) -> Vec<SamplingFrameEntry> {
    let prefix = match phase {
        SearchReplayPhase::Pilot => "pilot",
        SearchReplayPhase::Confirmation => "conf",
    };
    let mut entries = Vec::with_capacity(per_stratum * STRATA.len());
    for stratum in STRATA {
        let slug = stratum_slug(stratum);
        for index in 0..per_stratum {
            entries.push(SamplingFrameEntry {
                report_id: format!("{prefix}-{slug}-{index:03}"),
                stratum,
                phase,
                rights_partition: "public-metadata-reference-only".to_owned(),
                supplement_accessible: !(phase == SearchReplayPhase::Pilot
                    && stratum == SearchReplayStratum::Biomedical
                    && index == 0),
                replaced_due_to_inaccessibility: false,
            });
        }
    }
    entries
}

fn draft_contract_with_exact_quotas() -> SearchReplayProtocolContract {
    SearchReplayProtocolContract {
        protocol_id: "R7".to_owned(),
        protocol_version: "0.1.0".to_owned(),
        is_registered: false,
        registration_identifier: None,
        owner_approved_before_confirmation: false,
        independent_human_assessors_assigned: false,
        blinded_dual_reconstruction: false,
        pilot_entries: build_entries(SearchReplayPhase::Pilot, 8),
        confirmation_entries: build_entries(SearchReplayPhase::Confirmation, 50),
        publication_status_draft: true,
        has_executed_results: false,
    }
}

fn ready_confirmatory_contract() -> SearchReplayProtocolContract {
    SearchReplayProtocolContract {
        is_registered: true,
        registration_identifier: Some("osf-r7-frozen-001".to_owned()),
        owner_approved_before_confirmation: true,
        independent_human_assessors_assigned: true,
        blinded_dual_reconstruction: true,
        ..draft_contract_with_exact_quotas()
    }
}

#[test]
fn valid_disjoint_draft_frame_reports_open_gates_and_roundtrips_yaml() -> TestResult {
    let contract = draft_contract_with_exact_quotas();
    let report = validate_search_replay_protocol(&contract)?;

    assert_eq!(report.protocol_id, "R7");
    assert_eq!(report.pilot_total, 24);
    assert_eq!(report.confirmation_total, 150);
    assert!(report.pilot_confirmation_disjoint);
    assert!(report.pilot_quota_exact_24);
    assert!(report.confirmation_quota_exact_150);
    assert!(!report.confirmatory_execution_ready);

    for stratum in STRATA {
        assert_eq!(report.pilot_stratum_counts.get(&stratum).copied(), Some(8));
        assert_eq!(
            report.confirmation_stratum_counts.get(&stratum).copied(),
            Some(50)
        );
    }

    assert_eq!(report.open_gates.len(), 4);
    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("is_registered:"))
    );
    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("owner_approved_before_confirmation:"))
    );
    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("independent_human_assessors_assigned:"))
    );
    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("blinded_dual_reconstruction:"))
    );

    let yaml = noyalib::to_string(&report)?;
    let decoded: SearchReplayProtocolReport = noyalib::from_str(&yaml)?;
    assert_eq!(decoded, report);

    Ok(())
}

#[test]
fn incomplete_quotas_prepopulate_zero_strata_and_record_quota_gates() -> TestResult {
    let mut contract = draft_contract_with_exact_quotas();
    contract.pilot_entries.clear();
    contract.confirmation_entries.truncate(10);

    let report = validate_search_replay_protocol(&contract)?;
    assert_eq!(report.pilot_total, 0);
    assert_eq!(report.confirmation_total, 10);
    assert!(!report.pilot_quota_exact_24);
    assert!(!report.confirmation_quota_exact_150);
    assert!(!report.confirmatory_execution_ready);

    for stratum in STRATA {
        assert_eq!(report.pilot_stratum_counts.get(&stratum).copied(), Some(0));
    }
    assert_eq!(
        report
            .confirmation_stratum_counts
            .get(&SearchReplayStratum::Biomedical)
            .copied(),
        Some(10)
    );
    assert_eq!(
        report
            .confirmation_stratum_counts
            .get(&SearchReplayStratum::SocialEnvironmental)
            .copied(),
        Some(0)
    );
    assert_eq!(
        report
            .confirmation_stratum_counts
            .get(&SearchReplayStratum::BibliometricScientometric)
            .copied(),
        Some(0)
    );

    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("pilot_quota_exact_24:"))
    );
    assert!(
        report
            .open_gates
            .iter()
            .any(|gate| gate.starts_with("confirmation_quota_exact_150:"))
    );

    Ok(())
}

#[test]
fn ready_confirmatory_contract_has_no_open_gates() -> TestResult {
    let contract = ready_confirmatory_contract();
    let report = validate_search_replay_protocol(&contract)?;

    assert_eq!(report.pilot_total, 24);
    assert_eq!(report.confirmation_total, 150);
    assert!(report.pilot_confirmation_disjoint);
    assert!(report.pilot_quota_exact_24);
    assert!(report.confirmation_quota_exact_150);
    assert!(report.confirmatory_execution_ready);
    assert!(report.open_gates.is_empty());

    Ok(())
}

#[test]
fn rejects_pilot_into_confirmation_overlap() -> TestResult {
    let mut contract = ready_confirmatory_contract();
    let shared_id = contract
        .pilot_entries
        .first()
        .map(|entry| entry.report_id.clone())
        .ok_or("expected non-empty pilot entries")?;
    let conf_first = contract
        .confirmation_entries
        .first_mut()
        .ok_or("expected non-empty confirmation entries")?;
    conf_first.report_id = shared_id;

    let err = validate_search_replay_protocol(&contract)
        .err()
        .ok_or("pilot report entering confirmation must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    Ok(())
}

#[test]
fn rejects_replacement_due_to_inaccessibility() -> TestResult {
    let mut pilot_replaced = ready_confirmatory_contract();
    let pilot_first = pilot_replaced
        .pilot_entries
        .first_mut()
        .ok_or("expected non-empty pilot entries")?;
    pilot_first.replaced_due_to_inaccessibility = true;

    let err = validate_search_replay_protocol(&pilot_replaced)
        .err()
        .ok_or("replaced pilot entry must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    let mut conf_replaced = ready_confirmatory_contract();
    let conf_first = conf_replaced
        .confirmation_entries
        .first_mut()
        .ok_or("expected non-empty confirmation entries")?;
    conf_first.replaced_due_to_inaccessibility = true;

    let err = validate_search_replay_protocol(&conf_replaced)
        .err()
        .ok_or("replaced confirmation entry must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    Ok(())
}

#[test]
fn rejects_wrong_phase_tags() -> TestResult {
    let mut wrong_pilot_phase = ready_confirmatory_contract();
    let pilot_first = wrong_pilot_phase
        .pilot_entries
        .first_mut()
        .ok_or("expected non-empty pilot entries")?;
    pilot_first.phase = SearchReplayPhase::Confirmation;

    let err = validate_search_replay_protocol(&wrong_pilot_phase)
        .err()
        .ok_or("confirmation phase tag inside pilot_entries must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    let mut wrong_conf_phase = ready_confirmatory_contract();
    let conf_first = wrong_conf_phase
        .confirmation_entries
        .first_mut()
        .ok_or("expected non-empty confirmation entries")?;
    conf_first.phase = SearchReplayPhase::Pilot;

    let err = validate_search_replay_protocol(&wrong_conf_phase)
        .err()
        .ok_or("pilot phase tag inside confirmation_entries must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    Ok(())
}

#[test]
fn rejects_duplicate_report_ids_within_phase() -> TestResult {
    let mut dup_pilot = ready_confirmatory_contract();
    let first_pilot_id = dup_pilot
        .pilot_entries
        .first()
        .map(|entry| entry.report_id.clone())
        .ok_or("expected non-empty pilot entries")?;
    let second_pilot = dup_pilot
        .pilot_entries
        .get_mut(1)
        .ok_or("expected second pilot entry")?;
    second_pilot.report_id = first_pilot_id;

    let err = validate_search_replay_protocol(&dup_pilot)
        .err()
        .ok_or("duplicate pilot report_id must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    let mut dup_conf = ready_confirmatory_contract();
    let first_conf_id = dup_conf
        .confirmation_entries
        .first()
        .map(|entry| entry.report_id.clone())
        .ok_or("expected non-empty confirmation entries")?;
    let second_conf = dup_conf
        .confirmation_entries
        .get_mut(1)
        .ok_or("expected second confirmation entry")?;
    second_conf.report_id = first_conf_id;

    let err = validate_search_replay_protocol(&dup_conf)
        .err()
        .ok_or("duplicate confirmation report_id must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    Ok(())
}

#[test]
fn rejects_registered_protocol_without_non_blank_identifier() -> TestResult {
    let mut missing_id = ready_confirmatory_contract();
    missing_id.registration_identifier = None;

    let err = validate_search_replay_protocol(&missing_id)
        .err()
        .ok_or("registered protocol without identifier must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    let mut blank_id = ready_confirmatory_contract();
    blank_id.registration_identifier = Some("   ".to_owned());

    let err = validate_search_replay_protocol(&blank_id)
        .err()
        .ok_or("registered protocol with blank identifier must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    Ok(())
}

#[test]
fn rejects_non_draft_publication_without_executed_results() -> TestResult {
    let mut contract = draft_contract_with_exact_quotas();
    contract.publication_status_draft = false;
    contract.has_executed_results = false;

    let err = validate_search_replay_protocol(&contract)
        .err()
        .ok_or("non-draft publication without executed results must fail")?;
    assert!(matches!(err, ValidationError::Invariant(_)));

    contract.has_executed_results = true;
    let report = validate_search_replay_protocol(&contract)?;
    assert_eq!(report.protocol_id, "R7");

    Ok(())
}

#[test]
fn rejects_blank_or_control_character_fields() -> TestResult {
    let mut blank_protocol = draft_contract_with_exact_quotas();
    blank_protocol.protocol_id = "  ".to_owned();
    assert!(matches!(
        validate_search_replay_protocol(&blank_protocol),
        Err(ValidationError::Invariant(_))
    ));

    let mut control_version = draft_contract_with_exact_quotas();
    control_version.protocol_version = "0.1.0\n".to_owned();
    assert!(matches!(
        validate_search_replay_protocol(&control_version),
        Err(ValidationError::Invariant(_))
    ));

    let mut blank_rights = draft_contract_with_exact_quotas();
    let entry = blank_rights
        .pilot_entries
        .first_mut()
        .ok_or("expected non-empty pilot entries")?;
    entry.rights_partition = "\t".to_owned();
    assert!(matches!(
        validate_search_replay_protocol(&blank_rights),
        Err(ValidationError::Invariant(_))
    ));

    let mut control_report_id = draft_contract_with_exact_quotas();
    let conf_entry = control_report_id
        .confirmation_entries
        .first_mut()
        .ok_or("expected non-empty confirmation entries")?;
    conf_entry.report_id = "conf\x001".to_owned();
    assert!(matches!(
        validate_search_replay_protocol(&control_report_id),
        Err(ValidationError::Invariant(_))
    ));

    Ok(())
}
