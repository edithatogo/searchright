//! Tests for declared-model semantic comparison and translation-review preservation.

use std::error::Error;

use evidence_search_contracts::{
    DateLimit, DeclaredSemanticsAssumptions, QueryExpr, SEARCH_STRATEGY_SCHEMA_VERSION,
    SearchDialect, SearchField, SearchLimit, SearchStrategy, SearchTerm, SemanticClassification,
    TranslationFidelity, UnknownClassificationReason, Validate,
};
use evidence_search_core::QueryEquivalenceBudget;
use searchright_validation::ValidationError;
use searchright_validation::semantic_comparison::{
    TranslationComparisonAssessment, TranslationComparisonRequest, classify_query_pair,
    classify_translation,
};

type TestResult = Result<(), Box<dyn Error>>;

fn term(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: false,
        },
    }
}

fn trunc_term(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: true,
        },
    }
}

fn exploded_mesh_term(text: &str) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode: true,
            phrase: false,
            truncation: false,
        },
    }
}

fn and(left: QueryExpr, right: QueryExpr) -> QueryExpr {
    QueryExpr::And {
        children: vec![left, right],
    }
}

fn or(left: QueryExpr, right: QueryExpr) -> QueryExpr {
    QueryExpr::Or {
        children: vec![left, right],
    }
}

fn prox(left: QueryExpr, right: QueryExpr, distance: u16, ordered: bool) -> QueryExpr {
    QueryExpr::Proximity {
        left: Box::new(left),
        right: Box::new(right),
        distance,
        ordered,
    }
}

fn strategy(
    strategy_id: &str,
    dialect: SearchDialect,
    query: QueryExpr,
    limits: SearchLimit,
) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: strategy_id.to_owned(),
        review_id: "review-39-2".to_owned(),
        source_id: "source-39-2".to_owned(),
        dialect,
        query,
        limits,
        translated_from: None,
        notes: Vec::new(),
    }
}

#[test]
fn classify_query_pair_covers_all_decidable_classifications() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();

    let title_alpha = term("alpha", SearchField::Title);
    let abstract_beta = term("beta", SearchField::Abstract);
    let title_abstract_alpha = term("alpha", SearchField::TitleAbstract);

    let equivalent = classify_query_pair(
        &and(title_alpha.clone(), abstract_beta.clone()),
        &and(abstract_beta.clone(), title_alpha.clone()),
        &assumptions,
        budget,
    );
    equivalent.validate()?;
    assert_eq!(
        equivalent.classification,
        SemanticClassification::Equivalent
    );
    assert!(equivalent.lost_witness.is_none());
    assert!(equivalent.added_witness.is_none());

    let broadened = classify_query_pair(&title_alpha, &title_abstract_alpha, &assumptions, budget);
    broadened.validate()?;
    assert_eq!(
        broadened.classification,
        SemanticClassification::BroadenedSuperset
    );
    assert!(broadened.lost_witness.is_none());
    assert!(broadened.added_witness.is_some());

    let narrowed = classify_query_pair(&title_abstract_alpha, &title_alpha, &assumptions, budget);
    narrowed.validate()?;
    assert_eq!(
        narrowed.classification,
        SemanticClassification::NarrowedSubset
    );
    assert!(narrowed.lost_witness.is_some());
    assert!(narrowed.added_witness.is_none());

    let incomparable = classify_query_pair(&title_alpha, &abstract_beta, &assumptions, budget);
    incomparable.validate()?;
    assert_eq!(
        incomparable.classification,
        SemanticClassification::Incomparable
    );
    assert!(incomparable.lost_witness.is_some());
    assert!(incomparable.added_witness.is_some());

    let ta_eq_union = classify_query_pair(
        &title_abstract_alpha,
        &or(title_alpha, term("alpha", SearchField::Abstract)),
        &assumptions,
        budget,
    );
    ta_eq_union.validate()?;
    assert_eq!(
        ta_eq_union.classification,
        SemanticClassification::Equivalent
    );

    Ok(())
}

#[test]
fn classify_query_pair_covers_unknown_reasons_and_validates_reports() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let default_budget = QueryEquivalenceBudget::default();
    let alpha = term("alpha", SearchField::Title);
    let beta = term("beta", SearchField::Title);

    let cases = [
        (
            UnknownClassificationReason::UnsupportedConstruct,
            classify_query_pair(
                &prox(alpha.clone(), beta, 2, true),
                &alpha,
                &assumptions,
                default_budget,
            ),
        ),
        (
            UnknownClassificationReason::UnmappedVocabularyExpansion,
            classify_query_pair(
                &exploded_mesh_term("Neoplasms"),
                &alpha,
                &assumptions,
                default_budget,
            ),
        ),
        (
            UnknownClassificationReason::UnmappedTruncationExpansion,
            classify_query_pair(
                &trunc_term("genom", SearchField::Title),
                &alpha,
                &assumptions,
                default_budget,
            ),
        ),
        (
            UnknownClassificationReason::BudgetExceeded,
            classify_query_pair(
                &alpha,
                &alpha,
                &assumptions,
                QueryEquivalenceBudget {
                    max_input_nodes: 1,
                    ..default_budget
                },
            ),
        ),
        (
            UnknownClassificationReason::InvalidInput,
            classify_query_pair(
                &alpha,
                &alpha,
                &assumptions,
                QueryEquivalenceBudget {
                    max_input_nodes: 0,
                    ..default_budget
                },
            ),
        ),
        (
            UnknownClassificationReason::UnmappedFieldScope,
            classify_query_pair(
                &term("Smith", SearchField::Author),
                &alpha,
                &assumptions,
                default_budget,
            ),
        ),
    ];

    for (expected_reason, report) in cases {
        report.validate()?;
        assert!(matches!(
            report.classification,
            SemanticClassification::Unknown { reason, .. } if reason == expected_reason
        ));
    }

    Ok(())
}

#[test]
fn classify_translation_reports_unmodelled_restriction_for_strategy_limits() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();
    let clean = strategy(
        "s-clean",
        SearchDialect::PubMed,
        term("alpha", SearchField::Title),
        SearchLimit::default(),
    );

    let restricted_limits = [
        SearchLimit {
            publication_date: Some(DateLimit {
                from_year: Some(2020),
                to_year: Some(2025),
            }),
            rationale: vec!["Restrict to recent studies.".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            languages: vec!["English".to_owned()],
            rationale: vec!["Language limit documented in protocol.".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            publication_types: vec!["Randomized Controlled Trial".to_owned()],
            rationale: vec!["Study design restriction.".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            filters: vec!["cochrane-rct-2024".to_owned()],
            rationale: vec!["Validated filter applied.".to_owned()],
            ..SearchLimit::default()
        },
    ];

    for limits in restricted_limits {
        let restricted = strategy(
            "s-restricted",
            SearchDialect::PubMed,
            term("alpha", SearchField::Title),
            limits,
        );
        let request = TranslationComparisonRequest {
            source: clean.clone(),
            target: restricted,
            target_dialect: SearchDialect::PubMed,
            assumptions: assumptions.clone(),
            budget,
        };
        let assessment = classify_translation(&request)?;
        assessment.report.validate()?;
        assert!(matches!(
            assessment.report.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::UnmodelledRestriction,
                ..
            }
        ));
        assert!(assessment.compiler_review_preserved);
        assert!(!assessment.live_equivalence_proven);
    }

    Ok(())
}

#[test]
fn crossref_title_field_loss_preserves_compiler_review_when_model_is_equivalent() -> TestResult {
    let query = term("asthma", SearchField::Title);
    let request = TranslationComparisonRequest {
        source: strategy(
            "source-pubmed",
            SearchDialect::PubMed,
            query.clone(),
            SearchLimit::default(),
        ),
        target: strategy(
            "target-crossref",
            SearchDialect::Crossref,
            query,
            SearchLimit::default(),
        ),
        target_dialect: SearchDialect::Crossref,
        assumptions: DeclaredSemanticsAssumptions::default(),
        budget: QueryEquivalenceBudget::default(),
    };

    let assessment = classify_translation(&request)?;
    assessment.report.validate()?;

    assert_eq!(
        assessment.report.classification,
        SemanticClassification::Equivalent
    );
    assert!(assessment.compiled.review_required);
    assert!(!assessment.compiled.loss_codes.is_empty());
    assert!(
        assessment
            .compiled
            .loss_codes
            .iter()
            .any(|code| code == "translation.field.degraded")
    );
    assert_eq!(assessment.compiled.fidelity, TranslationFidelity::Degraded);
    assert!(
        assessment
            .compiled
            .warnings
            .iter()
            .any(|warning| warning.review_required)
    );
    assert!(assessment.compiler_review_preserved);
    assert!(!assessment.live_equivalence_proven);

    let serialized = serde_json::to_string(&assessment)?;
    let round_tripped: TranslationComparisonAssessment = serde_json::from_str(&serialized)?;
    assert_eq!(round_tripped, assessment);

    Ok(())
}

#[test]
fn classify_translation_propagates_compile_errors_and_preserves_clean_reviews() -> TestResult {
    let clean_query = term("asthma", SearchField::TitleAbstract);
    let clean_request = TranslationComparisonRequest {
        source: strategy(
            "s-source",
            SearchDialect::PubMed,
            clean_query.clone(),
            SearchLimit::default(),
        ),
        target: strategy(
            "s-target",
            SearchDialect::PubMed,
            clean_query,
            SearchLimit::default(),
        ),
        target_dialect: SearchDialect::PubMed,
        assumptions: DeclaredSemanticsAssumptions::default(),
        budget: QueryEquivalenceBudget::default(),
    };

    let clean_assessment = classify_translation(&clean_request)?;
    clean_assessment.report.validate()?;
    assert_eq!(
        clean_assessment.report.classification,
        SemanticClassification::Equivalent
    );
    assert!(!clean_assessment.compiled.review_required);
    assert!(clean_assessment.compiled.loss_codes.is_empty());
    assert_eq!(
        clean_assessment.compiled.fidelity,
        TranslationFidelity::Exact
    );
    assert!(clean_assessment.compiler_review_preserved);
    assert!(!clean_assessment.live_equivalence_proven);

    let invalid_target_request = TranslationComparisonRequest {
        target: strategy(
            "",
            SearchDialect::PubMed,
            term("asthma", SearchField::Title),
            SearchLimit::default(),
        ),
        ..clean_request
    };
    let Err(err) = classify_translation(&invalid_target_request) else {
        return Err("invalid target strategy should fail compilation".into());
    };
    assert!(matches!(err, ValidationError::Compile(_)));

    Ok(())
}
