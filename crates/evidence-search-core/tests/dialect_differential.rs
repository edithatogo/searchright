//! Differential, property-based, and bounded-BDD baseline tests for declared dialect semantics.

use std::collections::BTreeMap;
use std::error::Error;
use std::io;

use evidence_search_contracts::{
    DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, FieldSubsumption, QueryExpr,
    SEARCH_STRATEGY_SCHEMA_VERSION, SearchDialect, SearchField, SearchLimit, SearchStrategy,
    SearchTerm, SemanticClassification, TranslationFidelity, UnknownClassificationReason, Validate,
};
use evidence_search_core::{
    QueryCompiler, QueryEquivalenceBudget, analyze_declared_query_model, evaluate_expr_on_witness,
    parse_native_semantic_strategy,
};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn Error>>;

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

fn mesh_term(text: &str, explode: bool, phrase: bool) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode,
            phrase,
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

const fn and_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::And { children }
}

const fn or_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::Or { children }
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
            .prop_map(|(heading, explode)| mesh_term(heading, explode, true)),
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

fn verify_report_witnesses(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    report: &DeclaredModelComparisonReport,
) -> Result<(), String> {
    report.validate().map_err(|err| err.to_string())?;

    let expected_witnesses = match &report.classification {
        SemanticClassification::Equivalent | SemanticClassification::Unknown { .. } => {
            (false, false)
        }
        SemanticClassification::BroadenedSuperset => (false, true),
        SemanticClassification::NarrowedSubset => (true, false),
        SemanticClassification::Incomparable => (true, true),
    };
    if (
        report.lost_witness.is_some(),
        report.added_witness.is_some(),
    ) != expected_witnesses
    {
        return Err("classification does not match attached witness presence".to_owned());
    }

    if let Some(witness) = &report.lost_witness {
        if !witness.realizability_verified || !witness.matched_source || witness.matched_target {
            return Err("lost_witness metadata flags violated direction".to_owned());
        }
        let matches_source = evaluate_expr_on_witness(source, assumptions, witness)
            .map_err(|err| err.to_string())?;
        let matches_target = evaluate_expr_on_witness(target, assumptions, witness)
            .map_err(|err| err.to_string())?;
        if !matches_source || matches_target {
            return Err(format!(
                "lost_witness failed source && !target check: ({matches_source}, {matches_target})"
            ));
        }
    }

    if let Some(witness) = &report.added_witness {
        if !witness.realizability_verified || witness.matched_source || !witness.matched_target {
            return Err("added_witness metadata flags violated direction".to_owned());
        }
        let matches_source = evaluate_expr_on_witness(source, assumptions, witness)
            .map_err(|err| err.to_string())?;
        let matches_target = evaluate_expr_on_witness(target, assumptions, witness)
            .map_err(|err| err.to_string())?;
        if matches_source || !matches_target {
            return Err(format!(
                "added_witness failed !source && target check: ({matches_source}, {matches_target})"
            ));
        }
    }

    Ok(())
}

fn assert_equivalent_and_verified(
    left: &QueryExpr,
    right: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> Result<(), TestCaseError> {
    let report = analyze_declared_query_model(left, right, assumptions, budget);
    prop_assert_eq!(&report.classification, &SemanticClassification::Equivalent);
    prop_assert!(report.lost_witness.is_none());
    prop_assert!(report.added_witness.is_none());
    verify_report_witnesses(left, right, assumptions, &report).map_err(TestCaseError::fail)?;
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

        verify_report_witnesses(&source, &target, &assumptions, &forward)
            .map_err(TestCaseError::fail)?;
        verify_report_witnesses(&target, &source, &assumptions, &reverse)
            .map_err(TestCaseError::fail)?;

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

        // Commutativity of And and Or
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
            mesh_term("Cardiology", true, true),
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
    .map_err(io::Error::other)?;

    let report = analyze_declared_query_model(&query, &reparsed.query, &assumptions, budget);
    assert_eq!(report.classification, SemanticClassification::Equivalent);
    verify_report_witnesses(&query, &reparsed.query, &assumptions, &report)
        .map_err(io::Error::other)?;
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
    .map_err(io::Error::other)?;
    let exact_report =
        analyze_declared_query_model(&exact_query, &reparsed_exact.query, &assumptions, budget);
    assert_eq!(
        exact_report.classification,
        SemanticClassification::Equivalent
    );
    verify_report_witnesses(
        &exact_query,
        &reparsed_exact.query,
        &assumptions,
        &exact_report,
    )
    .map_err(io::Error::other)?;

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
    .map_err(io::Error::other)?;
    let kw_report =
        analyze_declared_query_model(&degraded_kw_query, &reparsed_kw.query, &assumptions, budget);
    assert_eq!(
        kw_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_witnesses(
        &degraded_kw_query,
        &reparsed_kw.query,
        &assumptions,
        &kw_report,
    )
    .map_err(io::Error::other)?;

    // Proximity in Europe PMC and PubMed degrades to AND with explicit warnings/fidelity.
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
    assert!(epmc_prox.warnings.iter().any(|warning| {
        warning.code == "translation.europe_pmc.proximity_degraded" && warning.review_required
    }));
    assert!(
        epmc_prox
            .loss_codes
            .contains(&"translation.europe_pmc.proximity_degraded".to_owned())
    );

    let pubmed_prox_strategy =
        strategy_with_query("pubmed-prox", SearchDialect::PubMed, prox_query.clone());
    let pubmed_prox = QueryCompiler::compile(&pubmed_prox_strategy, SearchDialect::PubMed)?;
    assert_eq!(pubmed_prox.fidelity, TranslationFidelity::Degraded);
    assert!(pubmed_prox.review_required);
    assert!(pubmed_prox.warnings.iter().any(|warning| {
        warning.code == "translation.pubmed.proximity_review" && warning.review_required
    }));
    assert!(
        pubmed_prox
            .loss_codes
            .contains(&"translation.pubmed.proximity_review".to_owned())
    );

    let reparsed_pubmed_prox = parse_native_semantic_strategy(
        &pubmed_prox_strategy.strategy_id,
        &SearchDialect::PubMed,
        &pubmed_prox.query,
    )
    .map_err(io::Error::other)?;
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
    verify_report_witnesses(
        &prox_query,
        &reparsed_pubmed_prox.query,
        &assumptions,
        &prox_report,
    )
    .map_err(io::Error::other)?;
    Ok(())
}

fn build_simple_4var_workload() -> (QueryExpr, QueryExpr) {
    let source = and_group(vec![
        literal_term("asthma", SearchField::TitleAbstract),
        literal_term("inhaler", SearchField::Title),
        literal_term("trial", SearchField::Abstract),
    ]);
    let target = and_group(vec![
        or_group(vec![
            literal_term("asthma", SearchField::Title),
            literal_term("asthma", SearchField::Abstract),
        ]),
        literal_term("inhaler", SearchField::Title),
        literal_term("trial", SearchField::Abstract),
    ]);
    (source, target)
}

fn build_pico_16var_workload() -> (QueryExpr, QueryExpr) {
    let p_block = or_group(vec![
        literal_term("pico_p1", SearchField::Title),
        literal_term("pico_p2", SearchField::Title),
        literal_term("pico_p3", SearchField::Title),
        literal_term("pico_p4", SearchField::Title),
    ]);
    let i_block = or_group(vec![
        literal_term("pico_i1", SearchField::Title),
        literal_term("pico_i2", SearchField::Title),
        literal_term("pico_i3", SearchField::Title),
        literal_term("pico_i4", SearchField::Title),
    ]);
    let c_block = or_group(vec![
        literal_term("pico_c1", SearchField::Title),
        literal_term("pico_c2", SearchField::Title),
        literal_term("pico_c3", SearchField::Title),
        literal_term("pico_c4", SearchField::Title),
    ]);
    let o_block = or_group(vec![
        literal_term("pico_o1", SearchField::Title),
        literal_term("pico_o2", SearchField::Title),
        literal_term("pico_o3", SearchField::Title),
        literal_term("pico_o4", SearchField::Title),
    ]);

    let source = and_group(vec![
        p_block.clone(),
        i_block.clone(),
        c_block,
        o_block.clone(),
    ]);
    let target = and_group(vec![p_block, i_block, o_block]);
    (source, target)
}

fn build_vocab_trunc_24var_workload() -> (QueryExpr, QueryExpr, DeclaredSemanticsAssumptions) {
    let mut vocabulary_expansions = BTreeMap::new();
    vocabulary_expansions.insert(
        "MeSH:Cardiovascular Diseases".to_owned(),
        vec![
            "MeSH:Arrhythmias, Cardiac".to_owned(),
            "MeSH:Cardiomyopathies".to_owned(),
            "MeSH:Coronary Artery Disease".to_owned(),
            "MeSH:Endocarditis".to_owned(),
            "MeSH:Heart Failure".to_owned(),
            "MeSH:Heart Valve Diseases".to_owned(),
            "MeSH:Hypertension".to_owned(),
            "MeSH:Myocardial Infarction".to_owned(),
            "MeSH:Myocarditis".to_owned(),
            "MeSH:Pericarditis".to_owned(),
            "MeSH:Vascular Diseases".to_owned(),
        ],
    );

    let mut truncation_expansions = BTreeMap::new();
    truncation_expansions.insert(
        "cardi*".to_owned(),
        vec![
            "cardiac".to_owned(),
            "cardiology".to_owned(),
            "cardiomyopathy".to_owned(),
            "cardiopulmonary".to_owned(),
            "cardiotoxicity".to_owned(),
            "cardiovascular".to_owned(),
        ],
    );
    truncation_expansions.insert(
        "therap*".to_owned(),
        vec![
            "therapeutic".to_owned(),
            "therapeutics".to_owned(),
            "therapies".to_owned(),
            "therapies_adjunctive".to_owned(),
            "therapist".to_owned(),
            "therapy".to_owned(),
        ],
    );

    let assumptions = DeclaredSemanticsAssumptions {
        vocabulary_expansions,
        truncation_expansions,
        ..DeclaredSemanticsAssumptions::default()
    };

    let source = and_group(vec![
        mesh_term("Cardiovascular Diseases", false, false),
        trunc_term("cardi*", SearchField::Title),
        trunc_term("therap*", SearchField::Abstract),
    ]);
    let target = and_group(vec![
        mesh_term("Cardiovascular Diseases", true, false),
        trunc_term("cardi*", SearchField::Title),
        trunc_term("therap*", SearchField::Abstract),
    ]);

    (source, target, assumptions)
}

fn build_proximity_32var_workload() -> (QueryExpr, QueryExpr, DeclaredSemanticsAssumptions) {
    let assumptions = DeclaredSemanticsAssumptions {
        allow_exact_proximity_predicates: true,
        ..DeclaredSemanticsAssumptions::default()
    };

    let title_pairs = [
        ("prox_t0", "prox_u0"),
        ("prox_t1", "prox_u1"),
        ("prox_t2", "prox_u2"),
    ];
    let abstract_pairs = [
        ("prox_a0", "prox_b0"),
        ("prox_a1", "prox_b1"),
        ("prox_a2", "prox_b2"),
    ];

    let source_title = or_group(
        title_pairs
            .iter()
            .map(|(left, right)| {
                prox_expr(
                    literal_term(left, SearchField::Title),
                    literal_term(right, SearchField::Title),
                    1,
                    true,
                )
            })
            .collect(),
    );
    let source_abstract = or_group(
        abstract_pairs
            .iter()
            .map(|(left, right)| {
                prox_expr(
                    literal_term(left, SearchField::Abstract),
                    literal_term(right, SearchField::Abstract),
                    1,
                    true,
                )
            })
            .collect(),
    );
    let kw0 = literal_term("prox_kw0", SearchField::Keyword);
    let kw1 = literal_term("prox_kw1", SearchField::Keyword);

    let mut target_title_clauses = Vec::with_capacity(6);
    for (left, right) in title_pairs {
        target_title_clauses.push(prox_expr(
            literal_term(left, SearchField::Title),
            literal_term(right, SearchField::Title),
            2,
            true,
        ));
        target_title_clauses.push(prox_expr(
            literal_term(left, SearchField::Title),
            literal_term(right, SearchField::Title),
            2,
            false,
        ));
    }
    let mut target_abstract_clauses = Vec::with_capacity(6);
    for (left, right) in abstract_pairs {
        target_abstract_clauses.push(prox_expr(
            literal_term(left, SearchField::Abstract),
            literal_term(right, SearchField::Abstract),
            2,
            true,
        ));
        target_abstract_clauses.push(prox_expr(
            literal_term(left, SearchField::Abstract),
            literal_term(right, SearchField::Abstract),
            2,
            false,
        ));
    }

    let source = and_group(vec![source_title, source_abstract, kw0.clone()]);
    let target = and_group(vec![
        or_group(target_title_clauses),
        or_group(target_abstract_clauses),
        or_group(vec![kw0, kw1]),
    ]);

    (source, target, assumptions)
}

fn build_budget_stress_probe_workload() -> (QueryExpr, QueryExpr) {
    let first_half = or_group(vec![
        literal_term("stress_00", SearchField::Title),
        literal_term("stress_01", SearchField::Title),
        literal_term("stress_02", SearchField::Title),
        literal_term("stress_03", SearchField::Title),
        literal_term("stress_04", SearchField::Title),
        literal_term("stress_05", SearchField::Title),
    ]);
    let second_half = or_group(vec![
        literal_term("stress_06", SearchField::Title),
        literal_term("stress_07", SearchField::Title),
        literal_term("stress_08", SearchField::Title),
        literal_term("stress_09", SearchField::Title),
        literal_term("stress_10", SearchField::Title),
        literal_term("stress_11", SearchField::Title),
    ]);
    let source = and_group(vec![first_half.clone(), second_half]);
    let target = first_half;
    (source, target)
}

fn assert_budget_exceeded(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> TestResult {
    let report = analyze_declared_query_model(source, target, assumptions, budget);
    assert!(matches!(
        report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::BudgetExceeded,
            ..
        }
    ));
    assert!(report.usage.is_none());
    assert!(report.lost_witness.is_none());
    assert!(report.added_witness.is_none());
    assert!(report.proof.is_none());
    report.validate()?;
    Ok(())
}

#[test]
fn bdd_baseline_five_workloads_and_tight_budget_fail_closed() -> TestResult {
    let default_assumptions = DeclaredSemanticsAssumptions::default();
    let default_budget = QueryEquivalenceBudget::default();

    let (simple_src, simple_tgt) = build_simple_4var_workload();
    let simple_report = analyze_declared_query_model(
        &simple_src,
        &simple_tgt,
        &default_assumptions,
        default_budget,
    );
    assert_eq!(
        simple_report.classification,
        SemanticClassification::Equivalent
    );
    verify_report_witnesses(
        &simple_src,
        &simple_tgt,
        &default_assumptions,
        &simple_report,
    )
    .map_err(io::Error::other)?;
    let simple_usage = simple_report
        .usage
        .ok_or("simple_4var missing resource usage")?;
    assert_eq!(simple_usage.variables, 4);
    assert!(simple_usage.bdd_nodes >= 2);
    assert!(simple_usage.work_units > 0);

    let (pico_src, pico_tgt) = build_pico_16var_workload();
    let pico_report =
        analyze_declared_query_model(&pico_src, &pico_tgt, &default_assumptions, default_budget);
    assert_eq!(
        pico_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_witnesses(&pico_src, &pico_tgt, &default_assumptions, &pico_report)
        .map_err(io::Error::other)?;
    let pico_usage = pico_report
        .usage
        .ok_or("pico_16var missing resource usage")?;
    assert_eq!(pico_usage.variables, 16);
    assert!(pico_usage.bdd_nodes >= 2);
    assert!(pico_usage.work_units > 0);

    let (vocab_src, vocab_tgt, vocab_assumptions) = build_vocab_trunc_24var_workload();
    let vocab_report =
        analyze_declared_query_model(&vocab_src, &vocab_tgt, &vocab_assumptions, default_budget);
    assert_eq!(
        vocab_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_witnesses(&vocab_src, &vocab_tgt, &vocab_assumptions, &vocab_report)
        .map_err(io::Error::other)?;
    let vocab_usage = vocab_report
        .usage
        .ok_or("vocab_trunc_24var missing resource usage")?;
    assert_eq!(vocab_usage.variables, 24);
    assert!(vocab_usage.bdd_nodes >= 2);
    assert!(vocab_usage.work_units > 0);

    let (prox_src, prox_tgt, prox_assumptions) = build_proximity_32var_workload();
    let prox_report =
        analyze_declared_query_model(&prox_src, &prox_tgt, &prox_assumptions, default_budget);
    assert_eq!(
        prox_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_witnesses(&prox_src, &prox_tgt, &prox_assumptions, &prox_report)
        .map_err(io::Error::other)?;
    let prox_usage = prox_report
        .usage
        .ok_or("proximity_32var missing resource usage")?;
    assert_eq!(prox_usage.variables, 32);
    assert!(prox_usage.bdd_nodes >= 2);
    assert!(prox_usage.work_units > 0);

    let (stress_src, stress_tgt) = build_budget_stress_probe_workload();
    let stress_budget = QueryEquivalenceBudget {
        max_variables: 4,
        max_bdd_nodes: 4,
        ..default_budget
    };
    assert_budget_exceeded(
        &stress_src,
        &stress_tgt,
        &default_assumptions,
        stress_budget,
    )?;

    let tight_var_budget = QueryEquivalenceBudget {
        max_variables: 8,
        ..default_budget
    };
    assert_budget_exceeded(&pico_src, &pico_tgt, &default_assumptions, tight_var_budget)?;
    assert_budget_exceeded(&vocab_src, &vocab_tgt, &vocab_assumptions, tight_var_budget)?;
    assert_budget_exceeded(&prox_src, &prox_tgt, &prox_assumptions, tight_var_budget)?;

    Ok(())
}
