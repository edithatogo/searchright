//! Tests for declared-model semantic comparison and translation-review preservation.

use std::error::Error;

use searchright_contracts::{
    COMPILED_STRATEGY_SCHEMA_VERSION, CompiledStrategy, DeclaredModelComparisonReport,
    DeclaredSemanticsAssumptions, QueryEquivalenceModel, RealizableDocumentWitness, SearchDialect,
    SemanticClassification, StrategyWarning, TranslationFidelity, UnknownClassificationReason,
    Validate,
};
use searchright_validation::semantic_comparison::{
    TranslationComparisonAssessment, assess_translation_comparison,
};
use searchright_validation::{ValidationError, assess_translation_comparison as root_assess};

type TestResult = Result<(), Box<dyn Error>>;

const CLAIM_BOUNDARY: &str =
    "Declared model proof only; not proof of live database retrieval equivalence.";

fn compiled_strategy(
    strategy_id: &str,
    dialect: SearchDialect,
    fidelity: TranslationFidelity,
    review_required: bool,
    warnings: Vec<StrategyWarning>,
    loss_codes: Vec<String>,
) -> CompiledStrategy {
    CompiledStrategy {
        schema_version: COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: strategy_id.to_owned(),
        dialect,
        query: "asthma[Title]".to_owned(),
        warnings,
        fidelity,
        review_required,
        loss_codes,
        compilation_hash: "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            .to_owned(),
        compiler_version: "0.1.0-alpha.1".to_owned(),
    }
}

fn comparison_report(
    classification: SemanticClassification,
    lost_witness: Option<RealizableDocumentWitness>,
    added_witness: Option<RealizableDocumentWitness>,
) -> DeclaredModelComparisonReport {
    DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: DeclaredSemanticsAssumptions::default(),
        classification,
        proof: None,
        lost_witness,
        added_witness,
        usage: None,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    }
}

fn witness(matched_source: bool, matched_target: bool) -> RealizableDocumentWitness {
    RealizableDocumentWitness {
        title_tokens: vec!["asthma".to_owned()],
        abstract_tokens: Vec::new(),
        keyword_tokens: Vec::new(),
        subject_headings: Vec::new(),
        matched_source,
        matched_target,
        realizability_verified: true,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    }
}

#[test]
fn clean_exact_translation_preserves_review_and_roundtrips_yaml() -> TestResult {
    let compiled = compiled_strategy(
        "s-clean",
        SearchDialect::PubMed,
        TranslationFidelity::Exact,
        false,
        Vec::new(),
        Vec::new(),
    );
    let report = comparison_report(SemanticClassification::Equivalent, None, None);

    let assessment = root_assess(&compiled, &report)?;
    assert_eq!(assessment.compiled, compiled);
    assert_eq!(assessment.report, report);
    assert!(assessment.compiler_review_preserved);
    assert!(!assessment.live_equivalence_proven);

    let yaml = noyalib::to_string(&assessment)?;
    let decoded: TranslationComparisonAssessment = noyalib::from_str(&yaml)?;
    assert_eq!(decoded, assessment);
    Ok(())
}

#[test]
fn degraded_translation_preserves_compiler_review_when_model_is_equivalent() -> TestResult {
    let warning = StrategyWarning {
        code: "translation.field.degraded".to_owned(),
        message: "Crossref degrades field-qualified Title term to general query.".to_owned(),
        review_required: true,
    };
    let compiled = compiled_strategy(
        "target-crossref",
        SearchDialect::Crossref,
        TranslationFidelity::Degraded,
        true,
        vec![warning],
        vec!["translation.field.degraded".to_owned()],
    );
    let report = comparison_report(SemanticClassification::Equivalent, None, None);

    let assessment = assess_translation_comparison(&compiled, &report)?;
    assessment.report.validate()?;
    assert!(assessment.compiled.review_required);
    assert_eq!(assessment.compiled.fidelity, TranslationFidelity::Degraded);
    assert_eq!(
        assessment.compiled.loss_codes,
        vec!["translation.field.degraded".to_owned()]
    );
    assert!(assessment.compiler_review_preserved);
    assert!(!assessment.live_equivalence_proven);
    Ok(())
}

#[test]
fn unknown_unmodelled_restriction_report_is_assessed_without_claiming_live_equivalence()
-> TestResult {
    let compiled = compiled_strategy(
        "s-restricted",
        SearchDialect::PubMed,
        TranslationFidelity::SourceEquivalent,
        false,
        vec![StrategyWarning {
            code: "translation.advisory.note".to_owned(),
            message: "Advisory note without review hold.".to_owned(),
            review_required: false,
        }],
        Vec::new(),
    );
    let report = comparison_report(
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmodelledRestriction,
            detail: "Strategy carries publication-date limits outside the declared model."
                .to_owned(),
        },
        None,
        None,
    );

    let assessment = assess_translation_comparison(&compiled, &report)?;
    assert!(matches!(
        assessment.report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmodelledRestriction,
            ..
        }
    ));
    assert!(assessment.compiler_review_preserved);
    assert!(!assessment.live_equivalence_proven);
    Ok(())
}

#[test]
fn mismatched_compiler_review_flag_sets_compiler_review_preserved_false() -> TestResult {
    let report = comparison_report(
        SemanticClassification::BroadenedSuperset,
        None,
        Some(witness(false, true)),
    );

    let missing_flag = compiled_strategy(
        "s-missing-flag",
        SearchDialect::Crossref,
        TranslationFidelity::Degraded,
        false,
        vec![StrategyWarning {
            code: "translation.field.degraded".to_owned(),
            message: "Review required warning.".to_owned(),
            review_required: true,
        }],
        vec!["translation.field.degraded".to_owned()],
    );
    let missing_assessment = assess_translation_comparison(&missing_flag, &report)?;
    assert!(!missing_assessment.compiler_review_preserved);
    assert!(!missing_assessment.live_equivalence_proven);

    let spurious_flag = compiled_strategy(
        "s-spurious-flag",
        SearchDialect::PubMed,
        TranslationFidelity::Exact,
        true,
        Vec::new(),
        Vec::new(),
    );
    let spurious_assessment = assess_translation_comparison(&spurious_flag, &report)?;
    assert!(!spurious_assessment.compiler_review_preserved);
    assert!(!spurious_assessment.live_equivalence_proven);
    Ok(())
}

#[test]
fn invalid_comparison_report_fails_closed_with_contract_error() -> TestResult {
    let compiled = compiled_strategy(
        "s-clean",
        SearchDialect::PubMed,
        TranslationFidelity::Exact,
        false,
        Vec::new(),
        Vec::new(),
    );

    let mut blank_boundary = comparison_report(SemanticClassification::Equivalent, None, None);
    blank_boundary.claim_boundary = "   ".to_owned();
    let Err(err) = assess_translation_comparison(&compiled, &blank_boundary) else {
        return Err("blank claim_boundary must fail contract validation".into());
    };
    assert!(matches!(err, ValidationError::Contract(_)));

    let inconsistent_witness = comparison_report(
        SemanticClassification::Equivalent,
        Some(witness(true, false)),
        None,
    );
    let Err(err) = assess_translation_comparison(&compiled, &inconsistent_witness) else {
        return Err("equivalent report with attached lost_witness must fail validation".into());
    };
    assert!(matches!(err, ValidationError::Contract(_)));

    Ok(())
}
