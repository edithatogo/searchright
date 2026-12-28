//! Integration tests for Track 43.1 evidence-location-aware PRESS/PRISMA-S strategy auditing.

use std::collections::BTreeSet;

use searchright_contracts::{FindingSeverity, PressElement};
use searchright_validation::ValidationError;
use searchright_validation::strategy_audit::{
    AuditItemStatus, EvidenceLocation, PrismaSChecklistItem, StrategyAuditObservation,
    StrategyAuditReport, evaluate_strategy_audit,
};

fn make_location(artifact_id: &str, section_path: &str, line: u16) -> EvidenceLocation {
    let offset = usize::from(line) * 10;
    EvidenceLocation {
        artifact_id: artifact_id.to_owned(),
        section_path: section_path.to_owned(),
        line_start: Some(u32::from(line)),
        line_end: Some(u32::from(line) + 4),
        byte_start: Some(offset),
        byte_end: Some(offset + 40),
        excerpt_digest: Some(format!("blake3:{}", "a".repeat(64))),
    }
}

fn make_observation(
    observation_id: &str,
    report_id: &str,
    press_element: Option<PressElement>,
    prisma_s_item: Option<PrismaSChecklistItem>,
    status: AuditItemStatus,
    locations: Vec<EvidenceLocation>,
) -> StrategyAuditObservation {
    let access_limitation_note = matches!(status, AuditItemStatus::Inaccessible)
        .then(|| "Supplemental appendix hosted behind institutional paywall".to_owned());
    StrategyAuditObservation {
        observation_id: observation_id.to_owned(),
        report_id: report_id.to_owned(),
        source_label: "Synthetic Biomedical Database".to_owned(),
        press_element,
        prisma_s_item,
        status,
        severity: FindingSeverity::Note,
        locations,
        rationale: "Grounded strategy audit observation.".to_owned(),
        access_limitation_note,
    }
}

fn assert_invariant_err(
    result: Result<StrategyAuditReport, ValidationError>,
) -> Result<(), Box<dyn std::error::Error>> {
    match result {
        Err(ValidationError::Invariant(_)) => Ok(()),
        Err(other) => Err(format!("expected ValidationError::Invariant, got {other}").into()),
        Ok(report) => Err(format!("expected validation failure, got report {report:?}").into()),
    }
}

#[test]
fn complete_present_audit_is_reconstructable_and_sorted() -> Result<(), Box<dyn std::error::Error>>
{
    let second_observation = make_observation(
        "obs-02",
        "audit-report-1",
        Some(PressElement::BooleanAndProximity),
        Some(PrismaSChecklistItem::FullSearchStrategies),
        AuditItemStatus::Present,
        vec![EvidenceLocation {
            artifact_id: "appendix-b".to_owned(),
            section_path: "Table S2".to_owned(),
            line_start: Some(12),
            line_end: Some(12),
            byte_start: Some(0),
            byte_end: Some(64),
            excerpt_digest: Some(format!("sha256:{}", "b".repeat(64))),
        }],
    );
    let first_observation = make_observation(
        "obs-01",
        "audit-report-1",
        Some(PressElement::TranslationOfQuestion),
        Some(PrismaSChecklistItem::DatabaseName),
        AuditItemStatus::Present,
        vec![EvidenceLocation {
            artifact_id: "manuscript-main".to_owned(),
            section_path: "Methods/Search".to_owned(),
            line_start: Some(1),
            line_end: None,
            byte_start: None,
            byte_end: None,
            excerpt_digest: Some("c".repeat(64)),
        }],
    );

    let report =
        evaluate_strategy_audit("audit-report-1", &[second_observation, first_observation])?;

    assert_eq!(report.report_id, "audit-report-1");
    assert_eq!(report.total_observations, 2);
    assert_eq!(report.present_count, 2);
    assert_eq!(report.missing_count, 0);
    assert_eq!(report.ambiguous_count, 0);
    assert_eq!(report.contradictory_count, 0);
    assert_eq!(report.inaccessible_count, 0);
    assert!(report.reconstructable_without_undocumented_assumptions);
    assert!(!report.poor_reporting_inferred_from_inaccessibility);
    assert_eq!(
        report.press_elements_assessed,
        BTreeSet::from([
            PressElement::TranslationOfQuestion,
            PressElement::BooleanAndProximity,
        ])
    );
    assert_eq!(
        report.prisma_s_items_assessed,
        BTreeSet::from([
            PrismaSChecklistItem::DatabaseName,
            PrismaSChecklistItem::FullSearchStrategies,
        ])
    );
    let sorted_ids: Vec<&str> = report
        .observations
        .iter()
        .map(|item| item.observation_id.as_str())
        .collect();
    assert_eq!(sorted_ids, vec!["obs-01", "obs-02"]);

    let serialized_yaml = noyalib::to_string(&report)?;
    let decoded_report: StrategyAuditReport = noyalib::from_str(&serialized_yaml)?;
    assert_eq!(decoded_report, report);

    Ok(())
}

#[test]
fn empty_observations_is_not_reconstructable() -> Result<(), Box<dyn std::error::Error>> {
    let report = evaluate_strategy_audit("audit-empty", &[])?;
    assert_eq!(report.total_observations, 0);
    assert!(!report.reconstructable_without_undocumented_assumptions);
    assert!(!report.poor_reporting_inferred_from_inaccessibility);
    assert!(report.observations.is_empty());
    Ok(())
}

#[test]
fn mixed_statuses_track_exact_counts_and_never_infer_poor_reporting_from_inaccessibility()
-> Result<(), Box<dyn std::error::Error>> {
    let obs_present = make_observation(
        "obs-present",
        "audit-mixed",
        Some(PressElement::SubjectHeadings),
        None,
        AuditItemStatus::Present,
        vec![make_location("appendix-a", "MeSH", 10)],
    );
    let obs_missing = make_observation(
        "obs-missing",
        "audit-mixed",
        None,
        Some(PrismaSChecklistItem::DatesOfSearches),
        AuditItemStatus::Missing,
        Vec::new(),
    );
    let obs_ambiguous = make_observation(
        "obs-ambiguous",
        "audit-mixed",
        Some(PressElement::LimitsAndFilters),
        Some(PrismaSChecklistItem::SearchFilters),
        AuditItemStatus::Ambiguous,
        vec![make_location("manuscript", "Methods", 25)],
    );
    let obs_contradictory = make_observation(
        "obs-contradictory",
        "audit-mixed",
        None,
        Some(PrismaSChecklistItem::TotalRecords),
        AuditItemStatus::Contradictory,
        vec![
            make_location("manuscript", "Results", 40),
            make_location("supplement-s1", "Flow", 8),
        ],
    );
    let obs_inaccessible = make_observation(
        "obs-inaccessible",
        "audit-mixed",
        None,
        Some(PrismaSChecklistItem::PeerReview),
        AuditItemStatus::Inaccessible,
        Vec::new(),
    );

    let report = evaluate_strategy_audit(
        "audit-mixed",
        &[
            obs_present,
            obs_missing,
            obs_ambiguous,
            obs_contradictory,
            obs_inaccessible,
        ],
    )?;

    assert_eq!(report.total_observations, 5);
    assert_eq!(report.present_count, 1);
    assert_eq!(report.missing_count, 1);
    assert_eq!(report.ambiguous_count, 1);
    assert_eq!(report.contradictory_count, 1);
    assert_eq!(report.inaccessible_count, 1);
    assert!(!report.reconstructable_without_undocumented_assumptions);
    assert!(!report.poor_reporting_inferred_from_inaccessibility);

    Ok(())
}

#[test]
fn rejects_contradictory_with_fewer_than_two_distinct_locations()
-> Result<(), Box<dyn std::error::Error>> {
    let single_loc = make_location("manuscript", "Methods", 15);
    let one_location_obs = make_observation(
        "obs-contra-1",
        "audit-contra",
        Some(PressElement::TextWords),
        None,
        AuditItemStatus::Contradictory,
        vec![single_loc.clone()],
    );
    assert_invariant_err(evaluate_strategy_audit("audit-contra", &[one_location_obs]))?;

    let duplicate_locations_obs = make_observation(
        "obs-contra-dup",
        "audit-contra",
        Some(PressElement::TextWords),
        None,
        AuditItemStatus::Contradictory,
        vec![single_loc.clone(), single_loc],
    );
    assert_invariant_err(evaluate_strategy_audit(
        "audit-contra",
        &[duplicate_locations_obs],
    ))
}

#[test]
fn rejects_present_and_ambiguous_with_zero_locations() -> Result<(), Box<dyn std::error::Error>> {
    let present_without_loc = make_observation(
        "obs-present-empty",
        "audit-loc",
        Some(PressElement::SpellingSyntaxAndLines),
        None,
        AuditItemStatus::Present,
        Vec::new(),
    );
    assert_invariant_err(evaluate_strategy_audit("audit-loc", &[present_without_loc]))?;

    let ambiguous_without_loc = make_observation(
        "obs-ambiguous-empty",
        "audit-loc",
        None,
        Some(PrismaSChecklistItem::Deduplication),
        AuditItemStatus::Ambiguous,
        Vec::new(),
    );
    assert_invariant_err(evaluate_strategy_audit(
        "audit-loc",
        &[ambiguous_without_loc],
    ))
}

#[test]
fn rejects_inaccessible_without_access_limitation_note() -> Result<(), Box<dyn std::error::Error>> {
    let mut without_note = make_observation(
        "obs-inacc-none",
        "audit-inacc",
        None,
        Some(PrismaSChecklistItem::MultiDatabasePlatform),
        AuditItemStatus::Inaccessible,
        Vec::new(),
    );
    without_note.access_limitation_note = None;
    assert_invariant_err(evaluate_strategy_audit("audit-inacc", &[without_note]))?;

    let mut blank_note = make_observation(
        "obs-inacc-blank",
        "audit-inacc",
        None,
        Some(PrismaSChecklistItem::MultiDatabasePlatform),
        AuditItemStatus::Inaccessible,
        Vec::new(),
    );
    blank_note.access_limitation_note = Some("   \t ".to_owned());
    assert_invariant_err(evaluate_strategy_audit("audit-inacc", &[blank_note]))
}

#[test]
fn rejects_invalid_line_byte_ranges_and_malformed_excerpt_digest()
-> Result<(), Box<dyn std::error::Error>> {
    let base_loc = make_location("appendix-1", "Strategy", 10);

    let mut zero_line_start = base_loc.clone();
    zero_line_start.line_start = Some(0);
    assert_invariant_err(evaluate_strategy_audit(
        "audit-ranges",
        &[make_observation(
            "obs-zero-line",
            "audit-ranges",
            Some(PressElement::TextWords),
            None,
            AuditItemStatus::Present,
            vec![zero_line_start],
        )],
    ))?;

    let mut inverted_lines = base_loc.clone();
    inverted_lines.line_start = Some(20);
    inverted_lines.line_end = Some(19);
    assert_invariant_err(evaluate_strategy_audit(
        "audit-ranges",
        &[make_observation(
            "obs-inv-line",
            "audit-ranges",
            Some(PressElement::TextWords),
            None,
            AuditItemStatus::Present,
            vec![inverted_lines],
        )],
    ))?;

    let mut equal_bytes = base_loc.clone();
    equal_bytes.byte_start = Some(50);
    equal_bytes.byte_end = Some(50);
    assert_invariant_err(evaluate_strategy_audit(
        "audit-ranges",
        &[make_observation(
            "obs-eq-bytes",
            "audit-ranges",
            Some(PressElement::TextWords),
            None,
            AuditItemStatus::Present,
            vec![equal_bytes],
        )],
    ))?;

    let mut inverted_bytes = base_loc.clone();
    inverted_bytes.byte_start = Some(80);
    inverted_bytes.byte_end = Some(70);
    assert_invariant_err(evaluate_strategy_audit(
        "audit-ranges",
        &[make_observation(
            "obs-inv-bytes",
            "audit-ranges",
            Some(PressElement::TextWords),
            None,
            AuditItemStatus::Present,
            vec![inverted_bytes],
        )],
    ))?;

    for bad_digest in [
        format!("blake3:{}", "A".repeat(64)),
        format!("sha256:{}", "a".repeat(63)),
        format!("md5:{}", "a".repeat(64)),
        "z".repeat(64),
        "   ".to_owned(),
    ] {
        let mut malformed_digest = base_loc.clone();
        malformed_digest.excerpt_digest = Some(bad_digest);
        assert_invariant_err(evaluate_strategy_audit(
            "audit-ranges",
            &[make_observation(
                "obs-bad-digest",
                "audit-ranges",
                Some(PressElement::TextWords),
                None,
                AuditItemStatus::Present,
                vec![malformed_digest],
            )],
        ))?;
    }

    Ok(())
}

#[test]
fn rejects_duplicate_id_cross_report_mismatch_and_unlinked_observation()
-> Result<(), Box<dyn std::error::Error>> {
    let first_obs = make_observation(
        "obs-dup",
        "audit-ident",
        Some(PressElement::SubjectHeadings),
        None,
        AuditItemStatus::Present,
        vec![make_location("appendix-1", "Line 1", 1)],
    );
    let duplicate_obs = make_observation(
        "obs-dup",
        "audit-ident",
        None,
        Some(PrismaSChecklistItem::StudyRegistries),
        AuditItemStatus::Missing,
        Vec::new(),
    );
    assert_invariant_err(evaluate_strategy_audit(
        "audit-ident",
        &[first_obs, duplicate_obs],
    ))?;

    let mismatched_obs = make_observation(
        "obs-other-report",
        "different-report",
        None,
        Some(PrismaSChecklistItem::Updates),
        AuditItemStatus::Missing,
        Vec::new(),
    );
    assert_invariant_err(evaluate_strategy_audit("audit-ident", &[mismatched_obs]))?;

    let unlinked_obs = make_observation(
        "obs-unlinked",
        "audit-ident",
        None,
        None,
        AuditItemStatus::Missing,
        Vec::new(),
    );
    assert_invariant_err(evaluate_strategy_audit("audit-ident", &[unlinked_obs]))?;

    assert_invariant_err(evaluate_strategy_audit("  ", &[]))?;
    assert_invariant_err(evaluate_strategy_audit("audit\nident", &[]))?;

    Ok(())
}

#[test]
fn serde_rejects_unknown_fields_and_uses_snake_case_enums() -> Result<(), Box<dyn std::error::Error>>
{
    let unknown_field_yaml = "\
artifact_id: appendix-1
section_path: Methods
unexpected_field: forbidden
";
    let decoded_loc: Result<EvidenceLocation, _> = noyalib::from_str(unknown_field_yaml);
    assert!(decoded_loc.is_err());

    let item_yaml = noyalib::to_string(&PrismaSChecklistItem::MultiDatabasePlatform)?;
    assert_eq!(item_yaml.trim(), "multi_database_platform");

    let status_yaml = noyalib::to_string(&AuditItemStatus::Inaccessible)?;
    assert_eq!(status_yaml.trim(), "inaccessible");

    Ok(())
}
