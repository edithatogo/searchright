//! Integration coverage tests for `searchright-prisma`.

#![forbid(unsafe_code)]

use std::error::Error;

use searchright_contracts::{
    CompiledStrategy, DateLimit, ExclusionCount, FindingSeverity, PressElement, PressFinding,
    PressReview, PressReviewDecision, PrismaFlow, PrismaSItem, PrismaSItemStatus, SearchDialect,
    SearchLimit, SearchRun, SearchStrategy, SourceReceipt,
};
use searchright_prisma::{
    PressEvidenceState, PrismaError, evidence_from_run, mermaid_flow, press_evidence_state,
    prisma_s_ledger, render_strategy_appendix_markdown, validate_flow,
};

fn valid_flow() -> PrismaFlow {
    PrismaFlow {
        schema_version: "org.searchright.prisma-flow.v1".to_owned(),
        review_id: "rev-cov".to_owned(),
        records_databases: 50,
        records_registers: 10,
        records_other: 0,
        duplicates_removed: 10,
        automation_removed: 0,
        other_removed: 0,
        records_screened: 50,
        records_excluded: 30,
        reports_sought: 20,
        reports_not_retrieved: 2,
        reports_assessed: 18,
        full_text_exclusions: vec![ExclusionCount {
            reason_id: "wrong-pop".to_owned(),
            label: "Wrong population".to_owned(),
            count: 13,
        }],
        studies_included: 4,
        reports_included: 5,
    }
}

#[test]
fn validate_flow_rejects_version_empty_counts_and_duplicate_reasons() {
    let mut bad_version = valid_flow();
    bad_version.schema_version = "wrong.v0".to_owned();
    assert!(matches!(
        validate_flow(&bad_version),
        Err(PrismaError::SchemaVersion { .. })
    ));

    let mut empty_review = valid_flow();
    empty_review.review_id = "  ".to_owned();
    assert_eq!(
        validate_flow(&empty_review),
        Err(PrismaError::EmptyField { field: "review_id" })
    );

    let mut bad_sought = valid_flow();
    bad_sought.reports_sought = 19;
    assert_eq!(
        validate_flow(&bad_sought),
        Err(PrismaError::CountMismatch {
            field: "reports_sought",
            expected: 20,
            actual: 19,
        })
    );

    let mut bad_assessed = valid_flow();
    bad_assessed.reports_assessed = 17;
    assert_eq!(
        validate_flow(&bad_assessed),
        Err(PrismaError::CountMismatch {
            field: "reports_assessed",
            expected: 18,
            actual: 17,
        })
    );

    let mut dup_reason = valid_flow();
    dup_reason.full_text_exclusions = vec![
        ExclusionCount {
            reason_id: "dup".to_owned(),
            label: "Reason A".to_owned(),
            count: 6,
        },
        ExclusionCount {
            reason_id: "dup".to_owned(),
            label: "Reason B".to_owned(),
            count: 7,
        },
    ];
    assert_eq!(
        validate_flow(&dup_reason),
        Err(PrismaError::DuplicateExclusionReason("dup".to_owned()))
    );
}

#[test]
fn mermaid_flow_without_exclusions_and_press_critical_finding() -> Result<(), Box<dyn Error>> {
    let mut flow = valid_flow();
    flow.full_text_exclusions.clear();
    flow.reports_assessed = 5;
    flow.reports_not_retrieved = 15;
    let diagram = mermaid_flow(&flow)?;
    assert!(diagram.contains("No full-text exclusions"));

    let elements = [
        PressElement::TranslationOfQuestion,
        PressElement::BooleanAndProximity,
        PressElement::SubjectHeadings,
        PressElement::TextWords,
        PressElement::SpellingSyntaxAndLines,
        PressElement::LimitsAndFilters,
    ];
    let critical_review = PressReview {
        press_review_id: "press-crit".to_owned(),
        strategy_id: "strat-1".to_owned(),
        strategy_version: "1".to_owned(),
        reviewer_id: "rev-1".to_owned(),
        reviewed_at: "2026-08-12T00:00:00Z".to_owned(),
        findings: elements
            .iter()
            .enumerate()
            .map(|(idx, element)| PressFinding {
                finding_id: format!("f-{idx}"),
                element: *element,
                severity: FindingSeverity::Critical,
                message: "Critical issue".to_owned(),
                recommendation: "Resolve".to_owned(),
                resolved: idx != 0,
            })
            .collect(),
        decision: PressReviewDecision::Approved,
    };
    assert_eq!(
        press_evidence_state(&[critical_review]),
        PressEvidenceState::UnresolvedMaterialFindings
    );
    Ok(())
}

#[test]
fn strategy_appendix_covers_limits_dialects_and_mismatches() -> Result<(), Box<dyn Error>> {
    let mut strategy: SearchStrategy = noyalib::from_str(include_str!(
        "../../../contracts/examples/search-strategy.yaml"
    ))?;
    let mut compiled: CompiledStrategy = noyalib::from_str(include_str!(
        "../../../contracts/examples/compiled-strategy.yaml"
    ))?;
    let mut receipt: SourceReceipt = noyalib::from_str(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    compiled.strategy_id.clone_from(&strategy.strategy_id);
    receipt.strategy_id.clone_from(&strategy.strategy_id);
    receipt.review_id.clone_from(&strategy.review_id);

    strategy.limits = SearchLimit {
        publication_date: Some(DateLimit {
            from_year: Some(2020),
            to_year: None,
        }),
        languages: vec!["en".to_owned()],
        publication_types: vec!["Journal Article".to_owned()],
        filters: vec!["rct-filter".to_owned()],
        rationale: vec!["Scope limits".to_owned()],
    };

    let dialects = [
        (SearchDialect::PubMed, "PubMed"),
        (SearchDialect::OvidMedline, "Ovid MEDLINE"),
        (SearchDialect::Embase, "Embase.com"),
        (SearchDialect::EuropePmc, "Europe PMC"),
        (SearchDialect::CinahlEbsco, "CINAHL via EBSCOhost"),
        (SearchDialect::PsycInfoOvid, "PsycINFO via Ovid"),
        (SearchDialect::Scopus, "Scopus"),
        (SearchDialect::WebOfScience, "Web of Science"),
        (SearchDialect::Crossref, "Crossref"),
        (SearchDialect::OpenAlex, "OpenAlex"),
        (SearchDialect::ClinicalTrialsGov, "ClinicalTrials.gov"),
        (SearchDialect::GenericBoolean, "generic Boolean"),
        (
            SearchDialect::Custom("CustomDialect".to_owned()),
            "CustomDialect",
        ),
    ];
    for (dialect, expected_label) in dialects {
        strategy.dialect = dialect.clone();
        compiled.dialect = dialect;
        let rendered = render_strategy_appendix_markdown(&strategy, &compiled, &receipt)?;
        assert!(rendered.contains(expected_label));
        assert!(rendered.contains("publication years 2020 to open"));
        assert!(rendered.contains("languages: en"));
        assert!(rendered.contains("publication types: Journal Article"));
        assert!(rendered.contains("filters: rct-filter"));
        assert!(rendered.contains("rationale: Scope limits"));
    }

    strategy.limits.publication_date = Some(DateLimit {
        from_year: None,
        to_year: Some(2025),
    });
    let rendered_open_start = render_strategy_appendix_markdown(&strategy, &compiled, &receipt)?;
    assert!(rendered_open_start.contains("publication years open to 2025"));

    let mut wrong_dialect = compiled.clone();
    wrong_dialect.dialect = SearchDialect::PubMed;
    assert_eq!(
        render_strategy_appendix_markdown(&strategy, &wrong_dialect, &receipt),
        Err(PrismaError::AppendixDialectMismatch)
    );

    let mut wrong_review = receipt.clone();
    wrong_review.review_id.push_str("-other");
    assert_eq!(
        render_strategy_appendix_markdown(&strategy, &compiled, &wrong_review),
        Err(PrismaError::AppendixReviewMismatch)
    );
    Ok(())
}

#[test]
fn evidence_from_run_and_optional_ledger_statuses() -> Result<(), Box<dyn Error>> {
    let receipt: SourceReceipt = noyalib::from_str(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    let run = SearchRun {
        schema_version: searchright_contracts::SEARCH_RUN_SCHEMA_VERSION.to_owned(),
        review_id: receipt.review_id.clone(),
        run_id: receipt.run_id.clone(),
        purpose: "initial".to_owned(),
        started_at: "2026-08-10T00:00:00Z".to_owned(),
        completed_at: Some("2026-08-10T00:05:00Z".to_owned()),
        receipts: vec![receipt.clone()],
        supersedes_run_id: None,
    };

    let mut evidence = evidence_from_run(&run);
    assert_eq!(evidence.database_names, vec![receipt.source_label]);
    assert_eq!(
        evidence.search_date_evidence,
        vec![format!("{}:{}", receipt.receipt_id, receipt.executed_at)]
    );
    assert_eq!(
        evidence.total_record_evidence,
        vec![format!(
            "{}:{}",
            receipt.receipt_id, receipt.records_retrieved
        )]
    );

    evidence.multi_database_note = Some("not applicable".to_owned());
    evidence.online_resources_note = Some("none".to_owned());
    evidence.citation_search_note = Some("Forward and backward snowballing".to_owned());
    evidence.contacts_note = Some("   ".to_owned());

    let ledger = prisma_s_ledger(&evidence);
    let status_of = |item: PrismaSItem| {
        ledger
            .iter()
            .find(|entry| entry.item == item)
            .map(|entry| entry.status)
    };
    assert_eq!(
        status_of(PrismaSItem::MultiDatabaseSearching),
        Some(PrismaSItemStatus::NotApplicable)
    );
    assert_eq!(
        status_of(PrismaSItem::OnlineResourcesAndBrowsing),
        Some(PrismaSItemStatus::NotApplicable)
    );
    assert_eq!(
        status_of(PrismaSItem::CitationSearching),
        Some(PrismaSItemStatus::Complete)
    );
    assert_eq!(
        status_of(PrismaSItem::Contacts),
        Some(PrismaSItemStatus::Missing)
    );
    Ok(())
}
