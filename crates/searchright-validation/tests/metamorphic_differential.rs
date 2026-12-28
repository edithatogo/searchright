//! Metamorphic, differential, and tampered-witness tests for declared-model validation.

use std::collections::BTreeMap;
use std::error::Error;

use evidence_search_contracts::{
    DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, FieldSubsumption, QueryExpr,
    RealizableDocumentWitness, SEARCH_STRATEGY_SCHEMA_VERSION, SearchDialect, SearchField,
    SearchLimit, SearchStrategy, SearchTerm, SemanticClassification, SemanticRelation,
    TranslationFidelity, UnknownClassificationReason,
};
use evidence_search_core::{
    QueryCompiler, QueryEquivalenceBudget, analyze_declared_query_model, analyze_query_equivalence,
    evaluate_expr_on_witness, parse_native_semantic_strategy,
};
use proptest::prelude::*;
use searchright_validation::ValidationError;
use searchright_validation::witness_check::{
    WitnessVerificationSummary, evaluate_witness_independently, verify_comparison_report,
};

type TestResult = Result<(), Box<dyn Error>>;

const CLAIM_BOUNDARY: &str =
    "Declared model proof only; not proof of live database retrieval equivalence.";

fn literal_term(text: &str, field: SearchField) -> QueryExpr {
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

fn phrase_term(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase: true,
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

fn mesh_term(text: &str, explode: bool) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode,
            phrase: true,
            truncation: false,
        },
    }
}

fn and_expr(left: QueryExpr, right: QueryExpr) -> QueryExpr {
    QueryExpr::And {
        children: vec![left, right],
    }
}

fn or_expr(left: QueryExpr, right: QueryExpr) -> QueryExpr {
    QueryExpr::Or {
        children: vec![left, right],
    }
}

fn not_expr(include: QueryExpr, exclude: QueryExpr) -> QueryExpr {
    QueryExpr::Not {
        include: Box::new(include),
        exclude: Box::new(exclude),
    }
}

fn prox_expr(left: QueryExpr, right: QueryExpr, distance: u16, ordered: bool) -> QueryExpr {
    QueryExpr::Proximity {
        left: Box::new(left),
        right: Box::new(right),
        distance,
        ordered,
    }
}

fn rich_assumptions() -> DeclaredSemanticsAssumptions {
    let mut vocabulary_expansions = BTreeMap::new();
    vocabulary_expansions.insert(
        "MeSH:Cardiology".to_owned(),
        vec!["MeSH:Arrhythmia".to_owned()],
    );
    vocabulary_expansions.insert("MeSH:Arrhythmia".to_owned(), vec!["MeSH:Heart".to_owned()]);
    vocabulary_expansions.insert("MeSH:Heart".to_owned(), Vec::new());

    let mut truncation_expansions = BTreeMap::new();
    truncation_expansions.insert(
        "genom".to_owned(),
        vec!["genome".to_owned(), "genomic".to_owned()],
    );

    DeclaredSemanticsAssumptions {
        field_subsumptions: vec![
            FieldSubsumption {
                narrower: SearchField::Title,
                broader: SearchField::TitleAbstract,
            },
            FieldSubsumption {
                narrower: SearchField::Abstract,
                broader: SearchField::TitleAbstract,
            },
        ],
        vocabulary_expansions,
        truncation_expansions,
        allow_exact_proximity_predicates: true,
    }
}

fn strategy_with_query(id: &str, dialect: SearchDialect, query: QueryExpr) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: id.to_owned(),
        review_id: format!("review-{id}"),
        source_id: "test-source".to_owned(),
        dialect,
        query,
        limits: SearchLimit::default(),
        translated_from: None,
        notes: Vec::new(),
    }
}

fn arb_primitive_text_field() -> impl Strategy<Value = SearchField> {
    prop_oneof![
        Just(SearchField::Title),
        Just(SearchField::Abstract),
        Just(SearchField::Keyword),
    ]
}

fn arb_text_field_including_tiab() -> impl Strategy<Value = SearchField> {
    prop_oneof![
        Just(SearchField::Title),
        Just(SearchField::Abstract),
        Just(SearchField::TitleAbstract),
        Just(SearchField::Keyword),
    ]
}

fn arb_word() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("alpha"), Just("beta"), Just("gamma"), Just("delta")]
}

fn arb_leaf_expr() -> impl Strategy<Value = QueryExpr> {
    prop_oneof![
        (arb_word(), arb_text_field_including_tiab())
            .prop_map(|(word, field)| literal_term(word, field)),
        (
            prop_oneof![Just("alpha"), Just("rare disease")],
            arb_text_field_including_tiab()
        )
            .prop_map(|(phrase, field)| phrase_term(phrase, field)),
        arb_text_field_including_tiab().prop_map(|field| trunc_term("genom", field)),
        (
            prop_oneof![Just("Cardiology"), Just("Arrhythmia"), Just("Heart")],
            any::<bool>()
        )
            .prop_map(|(heading, explode)| mesh_term(heading, explode)),
        (
            arb_word(),
            arb_word(),
            arb_primitive_text_field(),
            1_u16..=4_u16,
            any::<bool>()
        )
            .prop_map(|(left, right, field, distance, ordered)| prox_expr(
                literal_term(left, field.clone()),
                literal_term(right, field),
                distance,
                ordered,
            )),
    ]
}

fn arb_declared_query_expr() -> impl Strategy<Value = QueryExpr> {
    arb_leaf_expr().prop_recursive(3, 14, 3, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 2..=3)
                .prop_map(|children| QueryExpr::And { children }),
            proptest::collection::vec(inner.clone(), 2..=3)
                .prop_map(|children| QueryExpr::Or { children }),
            (inner.clone(), inner).prop_map(|(include, exclude)| not_expr(include, exclude)),
        ]
    })
}

fn arb_witness_token() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("alpha".to_owned()),
        Just("beta".to_owned()),
        Just("gamma".to_owned()),
        Just("delta".to_owned()),
        Just("\"alpha\"".to_owned()),
        Just("\"rare disease\"".to_owned()),
        Just("genome".to_owned()),
        Just("genomic".to_owned()),
        Just("sep".to_owned()),
    ]
}

fn arb_witness() -> impl Strategy<Value = RealizableDocumentWitness> {
    (
        proptest::collection::vec(arb_witness_token(), 0..=8),
        proptest::collection::vec(arb_witness_token(), 0..=8),
        proptest::collection::vec(arb_witness_token(), 0..=6),
        proptest::collection::vec(
            prop_oneof![
                Just("MeSH:Cardiology".to_owned()),
                Just("MeSH:Arrhythmia".to_owned()),
                Just("MeSH:Heart".to_owned()),
            ],
            0..=3,
        ),
    )
        .prop_map(
            |(title_tokens, abstract_tokens, keyword_tokens, subject_headings)| {
                RealizableDocumentWitness {
                    title_tokens,
                    abstract_tokens,
                    keyword_tokens,
                    subject_headings,
                    matched_source: false,
                    matched_target: true,
                    realizability_verified: true,
                    claim_boundary: CLAIM_BOUNDARY.to_owned(),
                }
            },
        )
}

fn transpose_classification(classification: &SemanticClassification) -> SemanticClassification {
    match classification {
        SemanticClassification::Equivalent => SemanticClassification::Equivalent,
        SemanticClassification::BroadenedSuperset => SemanticClassification::NarrowedSubset,
        SemanticClassification::NarrowedSubset => SemanticClassification::BroadenedSuperset,
        SemanticClassification::Incomparable => SemanticClassification::Incomparable,
        SemanticClassification::Unknown { reason, detail } => SemanticClassification::Unknown {
            reason: *reason,
            detail: detail.clone(),
        },
    }
}

fn assert_equivalent_and_verified(
    left: &QueryExpr,
    right: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> Result<(), TestCaseError> {
    let report = analyze_declared_query_model(left, right, assumptions, budget);
    prop_assert_eq!(&report.classification, &SemanticClassification::Equivalent);
    let summary = verify_comparison_report(left, right, &report)
        .map_err(|err| TestCaseError::fail(err.to_string()))?;
    prop_assert_eq!(
        summary,
        WitnessVerificationSummary {
            valid: true,
            lost_witness_checked: false,
            added_witness_checked: false,
            classification_consistent: true,
        }
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_reflexivity_and_witness_verification(q in arb_declared_query_expr()) {
        let assumptions = rich_assumptions();
        let budget = QueryEquivalenceBudget::default();
        assert_equivalent_and_verified(&q, &q, &assumptions, budget)?;
    }

    #[test]
    fn prop_directional_transpose_symmetry_and_witness_verification(
        source in arb_declared_query_expr(),
        target in arb_declared_query_expr(),
    ) {
        let assumptions = rich_assumptions();
        let budget = QueryEquivalenceBudget::default();

        let forward = analyze_declared_query_model(&source, &target, &assumptions, budget);
        let reverse = analyze_declared_query_model(&target, &source, &assumptions, budget);

        let forward_summary = verify_comparison_report(&source, &target, &forward)
            .map_err(|err| TestCaseError::fail(err.to_string()))?;
        let reverse_summary = verify_comparison_report(&target, &source, &reverse)
            .map_err(|err| TestCaseError::fail(err.to_string()))?;

        prop_assert!(forward_summary.valid && forward_summary.classification_consistent);
        prop_assert!(reverse_summary.valid && reverse_summary.classification_consistent);
        prop_assert_eq!(
            forward_summary.lost_witness_checked,
            forward.lost_witness.is_some()
        );
        prop_assert_eq!(
            forward_summary.added_witness_checked,
            forward.added_witness.is_some()
        );
        prop_assert_eq!(
            &reverse.classification,
            &transpose_classification(&forward.classification)
        );
    }

    #[test]
    fn prop_boolean_laws_hold_under_declared_model(
        a in arb_declared_query_expr(),
        b in arb_declared_query_expr(),
        c in arb_declared_query_expr(),
    ) {
        let assumptions = rich_assumptions();
        let budget = QueryEquivalenceBudget::default();

        // Idempotence
        assert_equivalent_and_verified(&and_expr(a.clone(), a.clone()), &a, &assumptions, budget)?;
        assert_equivalent_and_verified(&or_expr(a.clone(), a.clone()), &a, &assumptions, budget)?;

        // Commutativity
        assert_equivalent_and_verified(
            &and_expr(a.clone(), b.clone()),
            &and_expr(b.clone(), a.clone()),
            &assumptions,
            budget,
        )?;
        assert_equivalent_and_verified(
            &or_expr(a.clone(), b.clone()),
            &or_expr(b.clone(), a.clone()),
            &assumptions,
            budget,
        )?;

        // Absorption
        assert_equivalent_and_verified(
            &and_expr(a.clone(), or_expr(a.clone(), b.clone())),
            &a,
            &assumptions,
            budget,
        )?;
        assert_equivalent_and_verified(
            &or_expr(a.clone(), and_expr(a.clone(), b.clone())),
            &a,
            &assumptions,
            budget,
        )?;

        // Distributivity: a AND (b OR c) == (a AND b) OR (a AND c)
        assert_equivalent_and_verified(
            &and_expr(a.clone(), or_expr(b.clone(), c.clone())),
            &or_expr(and_expr(a.clone(), b), and_expr(a, c)),
            &assumptions,
            budget,
        )?;
    }

    #[test]
    fn prop_independent_evaluator_matches_core_evaluator(
        q in arb_declared_query_expr(),
        witness in arb_witness(),
    ) {
        let assumptions = rich_assumptions();
        let indep = evaluate_witness_independently(&q, &assumptions, &witness)
            .map_err(|err| TestCaseError::fail(err.to_string()))?;
        let core = evaluate_expr_on_witness(&q, &assumptions, &witness)
            .map_err(|err| TestCaseError::fail(err.to_string()))?;
        prop_assert_eq!(indep, core);
    }
}

#[test]
fn compile_and_native_reparse_pubmed_preserves_declared_semantics() -> TestResult {
    let assumptions = rich_assumptions();
    let budget = QueryEquivalenceBudget::default();

    let query = not_expr(
        and_expr(
            or_expr(
                phrase_term("rare disease", SearchField::TitleAbstract),
                trunc_term("genom", SearchField::TitleAbstract),
            ),
            mesh_term("Cardiology", true),
        ),
        literal_term("pediatric", SearchField::Title),
    );
    let strategy = strategy_with_query("pubmed-roundtrip", SearchDialect::PubMed, query.clone());
    let compiled = QueryCompiler::compile(&strategy, SearchDialect::PubMed)?;
    assert_eq!(compiled.fidelity, TranslationFidelity::Exact);
    assert!(compiled.warnings.is_empty());

    let reparsed = parse_native_semantic_strategy(
        &strategy.strategy_id,
        &SearchDialect::PubMed,
        &compiled.query,
    )
    .map_err(std::io::Error::other)?;

    let report = analyze_declared_query_model(&query, &reparsed.query, &assumptions, budget);
    assert_eq!(report.classification, SemanticClassification::Equivalent);
    let summary = verify_comparison_report(&query, &reparsed.query, &report)?;
    assert!(summary.valid);
    assert!(summary.classification_consistent);
    assert!(!summary.lost_witness_checked);
    assert!(!summary.added_witness_checked);
    Ok(())
}

#[test]
fn compile_and_native_reparse_europe_pmc_preserves_exact_subset_and_degraded_warnings() -> TestResult
{
    let mut assumptions = rich_assumptions();
    assumptions.field_subsumptions.push(FieldSubsumption {
        narrower: SearchField::Title,
        broader: SearchField::All,
    });
    assumptions.field_subsumptions.push(FieldSubsumption {
        narrower: SearchField::Abstract,
        broader: SearchField::All,
    });
    assumptions.field_subsumptions.push(FieldSubsumption {
        narrower: SearchField::Keyword,
        broader: SearchField::All,
    });
    let budget = QueryEquivalenceBudget::default();

    // Unadorned Europe PMC query compiles and reparses without semantic drift.
    let exact_query = not_expr(
        and_expr(
            literal_term("alpha", SearchField::All),
            phrase_term("rare disease", SearchField::All),
        ),
        literal_term("beta", SearchField::All),
    );
    let exact_strategy =
        strategy_with_query("epmc-exact", SearchDialect::EuropePmc, exact_query.clone());
    let compiled_exact = QueryCompiler::compile(&exact_strategy, SearchDialect::EuropePmc)?;
    assert_eq!(compiled_exact.fidelity, TranslationFidelity::Exact);
    assert!(compiled_exact.warnings.is_empty());

    let reparsed_exact = parse_native_semantic_strategy(
        &exact_strategy.strategy_id,
        &SearchDialect::EuropePmc,
        &compiled_exact.query,
    )
    .map_err(std::io::Error::other)?;
    let exact_report =
        analyze_declared_query_model(&exact_query, &reparsed_exact.query, &assumptions, budget);
    assert_eq!(
        exact_report.classification,
        SemanticClassification::Equivalent
    );
    verify_comparison_report(&exact_query, &reparsed_exact.query, &exact_report)?;

    // Keyword field in Europe PMC degrades to an unadorned `All` term and keeps warnings.
    let degraded_kw_query = literal_term("alpha", SearchField::Keyword);
    let degraded_kw_strategy = strategy_with_query(
        "epmc-degraded-kw",
        SearchDialect::EuropePmc,
        degraded_kw_query.clone(),
    );
    let compiled_kw = QueryCompiler::compile(&degraded_kw_strategy, SearchDialect::EuropePmc)?;
    assert_eq!(compiled_kw.fidelity, TranslationFidelity::Degraded);
    assert!(compiled_kw.review_required);
    assert!(
        compiled_kw
            .warnings
            .iter()
            .any(|warning| warning.code == "translation.field.degraded" && warning.review_required)
    );
    assert!(
        compiled_kw
            .loss_codes
            .contains(&"translation.field.degraded".to_owned())
    );

    let reparsed_kw = parse_native_semantic_strategy(
        &degraded_kw_strategy.strategy_id,
        &SearchDialect::EuropePmc,
        &compiled_kw.query,
    )
    .map_err(std::io::Error::other)?;
    let kw_report =
        analyze_declared_query_model(&degraded_kw_query, &reparsed_kw.query, &assumptions, budget);
    assert_eq!(
        kw_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    let kw_summary = verify_comparison_report(&degraded_kw_query, &reparsed_kw.query, &kw_report)?;
    assert!(kw_summary.valid);
    assert!(kw_summary.added_witness_checked);
    assert!(!kw_summary.lost_witness_checked);

    // Proximity in both PubMed and Europe PMC degrades to AND with explicit warnings.
    let prox_query = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Title),
        2,
        true,
    );

    let epmc_prox = QueryCompiler::compile(
        &strategy_with_query("epmc-prox", SearchDialect::EuropePmc, prox_query.clone()),
        SearchDialect::EuropePmc,
    )?;
    assert_eq!(epmc_prox.fidelity, TranslationFidelity::Degraded);
    assert!(epmc_prox.review_required);
    assert!(epmc_prox.warnings.iter().any(|warning| warning.code
        == "translation.europe_pmc.proximity_degraded"
        && warning.review_required));

    let pubmed_prox_strategy =
        strategy_with_query("pubmed-prox", SearchDialect::PubMed, prox_query.clone());
    let pubmed_prox = QueryCompiler::compile(&pubmed_prox_strategy, SearchDialect::PubMed)?;
    assert_eq!(pubmed_prox.fidelity, TranslationFidelity::Degraded);
    assert!(pubmed_prox.review_required);
    assert!(pubmed_prox.warnings.iter().any(|warning| warning.code
        == "translation.pubmed.proximity_review"
        && warning.review_required));

    let reparsed_pubmed_prox = parse_native_semantic_strategy(
        &pubmed_prox_strategy.strategy_id,
        &SearchDialect::PubMed,
        &pubmed_prox.query,
    )
    .map_err(std::io::Error::other)?;
    let prox_report = analyze_declared_query_model(
        &prox_query,
        &reparsed_pubmed_prox.query,
        &assumptions,
        budget,
    );
    assert_eq!(
        prox_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    let prox_summary =
        verify_comparison_report(&prox_query, &reparsed_pubmed_prox.query, &prox_report)?;
    assert!(prox_summary.valid);
    assert!(prox_summary.added_witness_checked);
    Ok(())
}

#[test]
fn tampered_witness_and_mismatched_classification_are_rejected() -> TestResult {
    let assumptions = rich_assumptions();
    let budget = QueryEquivalenceBudget::default();
    let a = literal_term("alpha", SearchField::Title);
    let b = literal_term("beta", SearchField::Title);

    // 1. Tampered token in added_witness (BroadenedSuperset)
    let broad =
        analyze_declared_query_model(&a, &or_expr(a.clone(), b.clone()), &assumptions, budget);
    assert_eq!(
        broad.classification,
        SemanticClassification::BroadenedSuperset
    );
    assert!(verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &broad)?.valid);

    let mut flipped_token = broad.clone();
    if let Some(witness) = flipped_token.added_witness.as_mut() {
        witness.title_tokens = vec!["gamma".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &flipped_token),
        Err(ValidationError::Invariant(_))
    ));

    // 2. Added token making added_witness also match source
    let mut matches_source_too = broad.clone();
    if let Some(witness) = matches_source_too.added_witness.as_mut() {
        witness.title_tokens = vec!["alpha".to_owned(), "beta".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &matches_source_too),
        Err(ValidationError::Invariant(_))
    ));

    // 3. Flipped matched_source flag on added_witness
    let mut flipped_flag = broad.clone();
    if let Some(witness) = flipped_flag.added_witness.as_mut() {
        witness.matched_source = true;
    }
    assert!(verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &flipped_flag).is_err());

    // 4. Unverified realizability flag
    let mut unverified_witness = broad.clone();
    if let Some(witness) = unverified_witness.added_witness.as_mut() {
        witness.realizability_verified = false;
    }
    assert!(
        verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &unverified_witness).is_err()
    );

    // 5. Mismatched classification
    let mut wrong_class = broad;
    wrong_class.classification = SemanticClassification::Equivalent;
    assert!(verify_comparison_report(&a, &or_expr(a.clone(), b.clone()), &wrong_class).is_err());

    // 6. Tampered token in lost_witness (NarrowedSubset)
    let narrow =
        analyze_declared_query_model(&or_expr(a.clone(), b.clone()), &a, &assumptions, budget);
    assert_eq!(
        narrow.classification,
        SemanticClassification::NarrowedSubset
    );
    let mut flipped_lost = narrow;
    if let Some(witness) = flipped_lost.lost_witness.as_mut() {
        witness.title_tokens = vec!["delta".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&or_expr(a.clone(), b.clone()), &a, &flipped_lost),
        Err(ValidationError::Invariant(_))
    ));

    // 7a. Structurally valid mismatched literal-field proof relation on Equivalent report
    let mut wrong_valid_proof = analyze_declared_query_model(&a, &a, &assumptions, budget);
    let broadened_proof = analyze_query_equivalence(&a, &or_expr(a.clone(), b.clone()), budget)?;
    assert_eq!(
        broadened_proof.relation,
        SemanticRelation::BroadenedSuperset
    );
    wrong_valid_proof.proof = Some(broadened_proof);
    assert!(matches!(
        verify_comparison_report(&a, &a, &wrong_valid_proof),
        Err(ValidationError::Invariant(_))
    ));

    // 7b. Structurally corrupted literal-field proof fails contract validation
    let mut corrupt_proof = analyze_declared_query_model(&a, &a, &assumptions, budget);
    if let Some(proof) = corrupt_proof.proof.as_mut() {
        proof.relation = SemanticRelation::BroadenedSuperset;
    }
    assert!(matches!(
        verify_comparison_report(&a, &a, &corrupt_proof),
        Err(ValidationError::Contract(_))
    ));

    // 8. Unknown report with attached witness must fail
    let unknown_source = literal_term("alpha", SearchField::Author);
    let unknown_report = analyze_declared_query_model(&unknown_source, &a, &assumptions, budget);
    assert!(matches!(
        unknown_report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedFieldScope,
            ..
        }
    ));
    assert!(verify_comparison_report(&unknown_source, &a, &unknown_report)?.valid);

    let mut unknown_with_witness: DeclaredModelComparisonReport = unknown_report;
    unknown_with_witness.lost_witness = Some(RealizableDocumentWitness {
        title_tokens: vec!["alpha".to_owned()],
        abstract_tokens: Vec::new(),
        keyword_tokens: Vec::new(),
        subject_headings: Vec::new(),
        matched_source: true,
        matched_target: false,
        realizability_verified: true,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    });
    assert!(verify_comparison_report(&unknown_source, &a, &unknown_with_witness).is_err());

    // 9. Proximity separator tampering: removing separators makes added_witness match source too
    let prox = prox_expr(a.clone(), b.clone(), 1, true);
    let conj = and_expr(a, b);
    let prox_report = analyze_declared_query_model(&prox, &conj, &assumptions, budget);
    assert_eq!(
        prox_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    let mut stripped_prox_witness = prox_report;
    if let Some(witness) = stripped_prox_witness.added_witness.as_mut() {
        witness.title_tokens = vec!["alpha".to_owned(), "beta".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&prox, &conj, &stripped_prox_witness),
        Err(ValidationError::Invariant(_))
    ));

    Ok(())
}
