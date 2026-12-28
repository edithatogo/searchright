//! Integration tests for Track 39.5 synthetic retention benchmark evaluation.

use std::collections::BTreeSet;
use std::error::Error;

use evidence_search_contracts::{
    DeclaredSemanticsAssumptions, QueryExpr, SEARCH_STRATEGY_SCHEMA_VERSION, SearchDialect,
    SearchField, SearchLimit, SearchStrategy, SearchTerm, SemanticClassification,
    UnknownClassificationReason,
};
use evidence_search_core::QueryEquivalenceBudget;
use searchright_validation::ValidationError;
use searchright_validation::retention_benchmark::{
    RetentionBenchmarkCase, RetentionBenchmarkSummary, RetentionCaseOutcome,
    RetentionCorpusDocument, evaluate_retention_benchmark,
};

fn strategy(id: &str, dialect: SearchDialect, query: QueryExpr) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: id.to_owned(),
        review_id: "review-retention".to_owned(),
        source_id: "synthetic-source".to_owned(),
        dialect,
        query,
        limits: SearchLimit::default(),
        translated_from: None,
        notes: Vec::new(),
    }
}

fn text_term(text: &str, field: SearchField) -> QueryExpr {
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

fn doc(doc_id: &str, title_tokens: &[&str], abstract_tokens: &[&str]) -> RetentionCorpusDocument {
    RetentionCorpusDocument {
        doc_id: doc_id.to_owned(),
        title_tokens: title_tokens
            .iter()
            .map(|token| (*token).to_owned())
            .collect(),
        abstract_tokens: abstract_tokens
            .iter()
            .map(|token| (*token).to_owned())
            .collect(),
        keyword_tokens: Vec::new(),
        subject_headings: Vec::new(),
    }
}

fn id_set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn assert_approx(actual: f64, expected: f64) -> Result<(), Box<dyn Error>> {
    if (actual - expected).abs() >= 1e-12 {
        return Err(format!("expected {expected}, got {actual}").into());
    }
    Ok(())
}

fn assert_invariant_err(
    result: Result<RetentionBenchmarkSummary, ValidationError>,
) -> Result<(), Box<dyn Error>> {
    match result {
        Err(ValidationError::Invariant(_)) => Ok(()),
        Err(other) => Err(format!("expected ValidationError::Invariant, got {other}").into()),
        Ok(summary) => Err(format!("expected error, got summary {summary:?}").into()),
    }
}

#[test]
fn empty_cases_require_external_experts_and_prove_no_live_retrieval() -> Result<(), Box<dyn Error>>
{
    let summary = evaluate_retention_benchmark(&[], QueryEquivalenceBudget::default())?;
    assert!(summary.case_outcomes.is_empty());
    assert!(summary.mean_source_retention_rate.is_none());
    assert!(summary.mean_target_retention_rate.is_none());
    assert_eq!(summary.silent_semantic_failures, 0);
    assert_eq!(summary.unknown_classifications, 0);
    assert!(summary.external_expert_strategies_required);
    assert!(!summary.live_retrieval_proven);
    assert!(!summary.claim_boundary.trim().is_empty());
    Ok(())
}

#[test]
fn synthetic_suite_covers_all_five_semantic_classifications() -> Result<(), Box<dyn Error>> {
    let equivalent_case = RetentionBenchmarkCase {
        case_id: "case-equivalent".to_owned(),
        source: strategy(
            "src-eq",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::TitleAbstract),
        ),
        target: strategy(
            "tgt-eq",
            SearchDialect::Embase,
            QueryExpr::Or {
                children: vec![
                    text_term("sepsis", SearchField::Title),
                    text_term("sepsis", SearchField::Abstract),
                ],
            },
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![
            doc("doc-1", &["sepsis"], &[]),
            doc("doc-2", &[], &["sepsis"]),
            doc("doc-3", &["asthma"], &["control"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let broadened_case = RetentionBenchmarkCase {
        case_id: "case-broadened".to_owned(),
        source: strategy(
            "src-broad",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
        ),
        target: strategy(
            "tgt-broad",
            SearchDialect::Embase,
            text_term("sepsis", SearchField::TitleAbstract),
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![
            doc("doc-1", &["sepsis"], &[]),
            doc("doc-2", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let narrowed_case = RetentionBenchmarkCase {
        case_id: "case-narrowed".to_owned(),
        source: strategy(
            "src-narrow",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::TitleAbstract),
        ),
        target: strategy(
            "tgt-narrow",
            SearchDialect::OvidMedline,
            text_term("sepsis", SearchField::Title),
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![
            doc("doc-3", &[], &["sepsis"]),
            doc("doc-2", &["sepsis"], &[]),
            doc("doc-1", &[], &["sepsis"]),
            doc("doc-nonrel", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2", "doc-3"]),
        is_synthetic: true,
    };

    let incomparable_case = RetentionBenchmarkCase {
        case_id: "case-incomparable".to_owned(),
        source: strategy(
            "src-inc",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
        ),
        target: strategy(
            "tgt-inc",
            SearchDialect::Embase,
            text_term("sepsis", SearchField::Abstract),
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![
            doc("doc-1", &["sepsis"], &[]),
            doc("doc-2", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let unknown_truncation_case = RetentionBenchmarkCase {
        case_id: "case-unknown-trunc".to_owned(),
        source: strategy(
            "src-unk-trunc",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
        ),
        target: strategy(
            "tgt-unk-trunc",
            SearchDialect::Embase,
            QueryExpr::Term {
                term: SearchTerm {
                    text: "sep".to_owned(),
                    fields: vec![SearchField::Title],
                    vocabulary: None,
                    explode: false,
                    phrase: false,
                    truncation: true,
                },
            },
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![doc("doc-1", &["sepsis"], &[])],
        known_relevant_ids: id_set(&["doc-1"]),
        is_synthetic: true,
    };

    let unknown_vocab_case = RetentionBenchmarkCase {
        case_id: "case-unknown-vocab".to_owned(),
        source: strategy(
            "src-unk-vocab",
            SearchDialect::PubMed,
            QueryExpr::Term {
                term: SearchTerm {
                    text: "Sepsis".to_owned(),
                    fields: vec![SearchField::SubjectHeading],
                    vocabulary: Some("MeSH".to_owned()),
                    explode: false,
                    phrase: false,
                    truncation: false,
                },
            },
        ),
        target: strategy(
            "tgt-unk-vocab",
            SearchDialect::Embase,
            QueryExpr::Term {
                term: SearchTerm {
                    text: "Sepsis".to_owned(),
                    fields: vec![SearchField::SubjectHeading],
                    vocabulary: Some("MeSH".to_owned()),
                    explode: true,
                    phrase: false,
                    truncation: false,
                },
            },
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![RetentionCorpusDocument {
            doc_id: "doc-1".to_owned(),
            title_tokens: Vec::new(),
            abstract_tokens: Vec::new(),
            keyword_tokens: Vec::new(),
            subject_headings: vec!["MeSH:Sepsis".to_owned()],
        }],
        known_relevant_ids: id_set(&["doc-1"]),
        is_synthetic: true,
    };

    let cases = vec![
        equivalent_case,
        broadened_case,
        narrowed_case,
        incomparable_case,
        unknown_truncation_case,
        unknown_vocab_case,
    ];
    let summary = evaluate_retention_benchmark(&cases, QueryEquivalenceBudget::default())?;

    let [eq, broad, narrow, inc, unk_trunc, unk_vocab]: &[RetentionCaseOutcome; 6] = summary
        .case_outcomes
        .as_slice()
        .try_into()
        .map_err(|_| "expected exactly 6 case outcomes")?;

    assert_eq!(eq.classification, SemanticClassification::Equivalent);
    assert_eq!(eq.source_retrieved_relevant, 2);
    assert_eq!(eq.target_retrieved_relevant, 2);
    assert_eq!(eq.known_relevant_total, 2);
    assert_approx(eq.source_retention_rate, 1.0)?;
    assert_approx(eq.target_retention_rate, 1.0)?;
    assert!(eq.missed_known_studies.is_empty());
    assert!(!eq.silent_semantic_failure);

    assert_eq!(
        broad.classification,
        SemanticClassification::BroadenedSuperset
    );
    assert_eq!(broad.source_retrieved_relevant, 1);
    assert_eq!(broad.target_retrieved_relevant, 2);
    assert_approx(broad.source_retention_rate, 0.5)?;
    assert_approx(broad.target_retention_rate, 1.0)?;
    assert!(broad.missed_known_studies.is_empty());
    assert!(!broad.silent_semantic_failure);

    assert_eq!(
        narrow.classification,
        SemanticClassification::NarrowedSubset
    );
    assert_eq!(narrow.source_retrieved_relevant, 3);
    assert_eq!(narrow.target_retrieved_relevant, 1);
    assert_approx(narrow.source_retention_rate, 1.0)?;
    assert_approx(narrow.target_retention_rate, 1.0 / 3.0)?;
    assert_eq!(
        narrow.missed_known_studies,
        vec!["doc-1".to_owned(), "doc-3".to_owned()]
    );
    assert!(!narrow.silent_semantic_failure);

    assert_eq!(inc.classification, SemanticClassification::Incomparable);
    assert_eq!(inc.source_retrieved_relevant, 1);
    assert_eq!(inc.target_retrieved_relevant, 1);
    assert_approx(inc.source_retention_rate, 0.5)?;
    assert_approx(inc.target_retention_rate, 0.5)?;
    assert_eq!(inc.missed_known_studies, vec!["doc-1".to_owned()]);
    assert!(!inc.silent_semantic_failure);

    assert!(matches!(
        unk_trunc.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedTruncationExpansion,
            ..
        }
    ));
    assert_eq!(unk_trunc.source_retrieved_relevant, 0);
    assert_eq!(unk_trunc.target_retrieved_relevant, 0);
    assert_approx(unk_trunc.source_retention_rate, 0.0)?;
    assert_approx(unk_trunc.target_retention_rate, 0.0)?;
    assert!(unk_trunc.missed_known_studies.is_empty());
    assert!(!unk_trunc.silent_semantic_failure);

    assert!(matches!(
        unk_vocab.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedVocabularyExpansion,
            ..
        }
    ));
    assert!(!unk_vocab.silent_semantic_failure);

    assert_eq!(summary.silent_semantic_failures, 0);
    assert_eq!(summary.unknown_classifications, 2);
    assert!(summary.external_expert_strategies_required);
    assert!(!summary.live_retrieval_proven);

    let Some(mean_source) = summary.mean_source_retention_rate else {
        return Err("expected mean_source_retention_rate".into());
    };
    let Some(mean_target) = summary.mean_target_retention_rate else {
        return Err("expected mean_target_retention_rate".into());
    };
    assert_approx(mean_source, (1.0 + 0.5 + 1.0 + 0.5 + 0.0 + 0.0) / 6.0)?;
    assert_approx(
        mean_target,
        (1.0 + 1.0 + (1.0 / 3.0) + 0.5 + 0.0 + 0.0) / 6.0,
    )?;

    let encoded = serde_json::to_string(&summary)?;
    let decoded: RetentionBenchmarkSummary = serde_json::from_str(&encoded)?;
    assert_eq!(decoded, summary);

    Ok(())
}

#[test]
fn non_synthetic_cases_still_never_claim_live_retrieval_proven() -> Result<(), Box<dyn Error>> {
    let case = RetentionBenchmarkCase {
        case_id: "case-corpus".to_owned(),
        source: strategy(
            "src-c",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
        ),
        target: strategy(
            "tgt-c",
            SearchDialect::OvidMedline,
            text_term("sepsis", SearchField::Title),
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![doc("doc-1", &["sepsis"], &[])],
        known_relevant_ids: id_set(&["doc-1"]),
        is_synthetic: false,
    };

    let summary = evaluate_retention_benchmark(&[case], QueryEquivalenceBudget::default())?;
    assert!(!summary.external_expert_strategies_required);
    assert!(!summary.live_retrieval_proven);
    Ok(())
}

#[test]
fn fail_closed_on_invalid_benchmark_inputs() -> Result<(), Box<dyn Error>> {
    let base_case = RetentionBenchmarkCase {
        case_id: "case-valid".to_owned(),
        source: strategy(
            "src",
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
        ),
        target: strategy(
            "tgt",
            SearchDialect::Embase,
            text_term("sepsis", SearchField::Title),
        ),
        assumptions: DeclaredSemanticsAssumptions::default(),
        corpus: vec![doc("doc-1", &["sepsis"], &[])],
        known_relevant_ids: id_set(&["doc-1"]),
        is_synthetic: true,
    };

    let mut blank_case_id = base_case.clone();
    blank_case_id.case_id = "   ".to_owned();
    assert_invariant_err(evaluate_retention_benchmark(
        &[blank_case_id],
        QueryEquivalenceBudget::default(),
    ))?;

    let duplicate_case_id = base_case.clone();
    assert_invariant_err(evaluate_retention_benchmark(
        &[base_case.clone(), duplicate_case_id],
        QueryEquivalenceBudget::default(),
    ))?;

    let mut empty_relevant = base_case.clone();
    empty_relevant.known_relevant_ids.clear();
    assert_invariant_err(evaluate_retention_benchmark(
        &[empty_relevant],
        QueryEquivalenceBudget::default(),
    ))?;

    let mut duplicate_doc = base_case.clone();
    duplicate_doc.corpus.push(doc("doc-1", &["sepsis"], &[]));
    assert_invariant_err(evaluate_retention_benchmark(
        &[duplicate_doc],
        QueryEquivalenceBudget::default(),
    ))?;

    let mut blank_doc_id = base_case.clone();
    blank_doc_id.corpus.push(doc(" ", &["sepsis"], &[]));
    assert_invariant_err(evaluate_retention_benchmark(
        &[blank_doc_id],
        QueryEquivalenceBudget::default(),
    ))?;

    let mut unknown_relevant = base_case.clone();
    unknown_relevant
        .known_relevant_ids
        .insert("doc-missing".to_owned());
    assert_invariant_err(evaluate_retention_benchmark(
        &[unknown_relevant],
        QueryEquivalenceBudget::default(),
    ))?;

    let mut blank_token = base_case;
    blank_token.corpus = vec![doc("doc-1", &[" "], &[])];
    assert_invariant_err(evaluate_retention_benchmark(
        &[blank_token],
        QueryEquivalenceBudget::default(),
    ))?;

    Ok(())
}
