//! Tests for the declared-assumptions dialect model and realizable witness synthesis.

use std::collections::BTreeMap;

use evidence_search_contracts::{
    DateLimit, DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, FieldSubsumption,
    QueryEquivalenceModel, QueryExpr, RealizableDocumentWitness, SEARCH_STRATEGY_SCHEMA_VERSION,
    SearchDialect, SearchField, SearchLimit, SearchStrategy, SearchTerm, SemanticClassification,
    SemanticRelation, UnknownClassificationReason, Validate,
};
use evidence_search_core::{
    QueryCompiler, QueryEquivalenceBudget, QueryEquivalenceError, analyze_declared_query_model,
    evaluate_expr_on_witness,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const EXPECTED_CLAIM_BOUNDARY: &str =
    "Declared model proof only; not proof of live database retrieval equivalence.";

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

fn trunc_term(text: &str, field: SearchField, phrase: bool) -> QueryExpr {
    QueryExpr::Term {
        term: SearchTerm {
            text: text.to_owned(),
            fields: vec![field],
            vocabulary: None,
            explode: false,
            phrase,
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

fn prox(left: QueryExpr, right: QueryExpr, distance: u16, ordered: bool) -> QueryExpr {
    QueryExpr::Proximity {
        left: Box::new(left),
        right: Box::new(right),
        distance,
        ordered,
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

fn not(include: QueryExpr, exclude: QueryExpr) -> QueryExpr {
    QueryExpr::Not {
        include: Box::new(include),
        exclude: Box::new(exclude),
    }
}

fn verify_report_and_witnesses(
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    report: &DeclaredModelComparisonReport,
) -> TestResult {
    report.validate()?;
    assert_eq!(
        report.model,
        QueryEquivalenceModel::DeclaredDialectPredicateV1
    );
    assert_eq!(report.claim_boundary, EXPECTED_CLAIM_BOUNDARY);
    if let Some(witness) = &report.lost_witness {
        assert_eq!(witness.claim_boundary, EXPECTED_CLAIM_BOUNDARY);
        assert!(witness.realizability_verified);
        assert!(evaluate_expr_on_witness(source, assumptions, witness)?);
        assert!(!evaluate_expr_on_witness(target, assumptions, witness)?);
    }
    if let Some(witness) = &report.added_witness {
        assert_eq!(witness.claim_boundary, EXPECTED_CLAIM_BOUNDARY);
        assert!(witness.realizability_verified);
        assert!(!evaluate_expr_on_witness(source, assumptions, witness)?);
        assert!(evaluate_expr_on_witness(target, assumptions, witness)?);
    }
    Ok(())
}

#[test]
fn boolean_relations_and_literal_proof_attachment() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();
    let a = term("alpha", SearchField::Title);
    let b = term("beta", SearchField::Abstract);

    let eq = analyze_declared_query_model(
        &and(a.clone(), b.clone()),
        &and(b.clone(), a.clone()),
        &assumptions,
        budget,
    );
    assert_eq!(eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(
        &and(a.clone(), b.clone()),
        &and(b.clone(), a.clone()),
        &assumptions,
        &eq,
    )?;
    assert_eq!(
        eq.proof.as_ref().map(|p| p.relation),
        Some(SemanticRelation::Equivalent)
    );
    assert!(eq.usage.is_some());

    let broad = analyze_declared_query_model(&a, &or(a.clone(), b.clone()), &assumptions, budget);
    assert_eq!(
        broad.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&a, &or(a.clone(), b.clone()), &assumptions, &broad)?;
    assert_eq!(
        broad.proof.as_ref().map(|p| p.relation),
        Some(SemanticRelation::BroadenedSuperset)
    );

    let narrow = analyze_declared_query_model(&or(a.clone(), b.clone()), &a, &assumptions, budget);
    assert_eq!(
        narrow.classification,
        SemanticClassification::NarrowedSubset
    );
    verify_report_and_witnesses(&or(a.clone(), b.clone()), &a, &assumptions, &narrow)?;
    assert_eq!(
        narrow.proof.as_ref().map(|p| p.relation),
        Some(SemanticRelation::NarrowedSubset)
    );

    let incomp = analyze_declared_query_model(&a, &b, &assumptions, budget);
    assert_eq!(incomp.classification, SemanticClassification::Incomparable);
    verify_report_and_witnesses(&a, &b, &assumptions, &incomp)?;
    assert_eq!(
        incomp.proof.as_ref().map(|p| p.relation),
        Some(SemanticRelation::Incomparable)
    );

    // Binary Not = include AND NOT exclude
    let diff = not(a.clone(), b);
    let diff_report = analyze_declared_query_model(&diff, &a, &assumptions, budget);
    assert_eq!(
        diff_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&diff, &a, &assumptions, &diff_report)?;

    // Keyword leaves LiteralFieldMembershipV1 so proof must be None.
    let kw = term("alpha", SearchField::Keyword);
    let kw_report = analyze_declared_query_model(&kw, &kw, &assumptions, budget);
    assert_eq!(kw_report.classification, SemanticClassification::Equivalent);
    assert!(kw_report.proof.is_none());

    Ok(())
}

#[test]
fn title_abstract_union_and_custom_field_subsumptions() -> TestResult {
    let default_assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();

    let ta = term("alpha", SearchField::TitleAbstract);
    let t_or_a = or(
        term("alpha", SearchField::Title),
        term("alpha", SearchField::Abstract),
    );
    let eq = analyze_declared_query_model(&ta, &t_or_a, &default_assumptions, budget);
    assert_eq!(eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&ta, &t_or_a, &default_assumptions, &eq)?;
    assert!(eq.proof.is_some());

    // Unmapped fields fail closed with UnmappedFieldScope.
    for unmapped in [
        SearchField::All,
        SearchField::Author,
        SearchField::Journal,
        SearchField::Identifier,
        SearchField::Custom("ts".to_owned()),
    ] {
        let report = analyze_declared_query_model(
            &term("alpha", unmapped),
            &ta,
            &default_assumptions,
            budget,
        );
        assert!(matches!(
            report.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::UnmappedFieldScope,
                ..
            }
        ));
        assert!(report.proof.is_none());
        assert!(report.usage.is_none());
    }

    // Transitive custom subsumption: Title -> Custom("ti_kw") <- Keyword, and Custom("ti_kw") -> All
    let custom_assumptions = DeclaredSemanticsAssumptions {
        field_subsumptions: vec![
            FieldSubsumption {
                narrower: SearchField::Title,
                broader: SearchField::Custom("ti_kw".to_owned()),
            },
            FieldSubsumption {
                narrower: SearchField::Keyword,
                broader: SearchField::Custom("ti_kw".to_owned()),
            },
            FieldSubsumption {
                narrower: SearchField::Custom("ti_kw".to_owned()),
                broader: SearchField::All,
            },
        ],
        ..DeclaredSemanticsAssumptions::default()
    };
    let all_term = term("alpha", SearchField::All);
    let t_or_k = or(
        term("alpha", SearchField::Title),
        term("alpha", SearchField::Keyword),
    );
    let custom_eq = analyze_declared_query_model(&all_term, &t_or_k, &custom_assumptions, budget);
    assert_eq!(custom_eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&all_term, &t_or_k, &custom_assumptions, &custom_eq)?;

    // Narrower checks only narrower: Title is strictly narrower than All.
    let title_vs_all = analyze_declared_query_model(
        &term("alpha", SearchField::Title),
        &all_term,
        &custom_assumptions,
        budget,
    );
    assert_eq!(
        title_vs_all.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(
        &term("alpha", SearchField::Title),
        &all_term,
        &custom_assumptions,
        &title_vs_all,
    )?;

    // Cycle in field_subsumptions terminates cleanly and still rejects unmapped cycles.
    let cyclic_assumptions = DeclaredSemanticsAssumptions {
        field_subsumptions: vec![
            FieldSubsumption {
                narrower: SearchField::Custom("a".to_owned()),
                broader: SearchField::Custom("b".to_owned()),
            },
            FieldSubsumption {
                narrower: SearchField::Custom("b".to_owned()),
                broader: SearchField::Custom("a".to_owned()),
            },
        ],
        ..DeclaredSemanticsAssumptions::default()
    };
    let cyclic_report = analyze_declared_query_model(
        &term("alpha", SearchField::Custom("a".to_owned())),
        &ta,
        &cyclic_assumptions,
        budget,
    );
    assert!(matches!(
        cyclic_report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedFieldScope,
            ..
        }
    ));

    Ok(())
}

#[test]
fn controlled_vocabulary_explosion_cycles_and_missing_keys() -> TestResult {
    let budget = QueryEquivalenceBudget::default();
    let mut vocab = BTreeMap::new();
    vocab.insert(
        "MeSH:Neoplasms".to_owned(),
        vec!["MeSH:Carcinoma".to_owned(), "MeSH:Sarcoma".to_owned()],
    );
    vocab.insert(
        "MeSH:Carcinoma".to_owned(),
        vec!["MeSH:Adenocarcinoma".to_owned()],
    );
    // Deliberate cycle: Adenocarcinoma -> Neoplasms
    vocab.insert(
        "MeSH:Adenocarcinoma".to_owned(),
        vec!["MeSH:Neoplasms".to_owned()],
    );
    vocab.insert("HeadingsRoot".to_owned(), vec!["ChildHeading".to_owned()]);

    let assumptions = DeclaredSemanticsAssumptions {
        vocabulary_expansions: vocab,
        ..DeclaredSemanticsAssumptions::default()
    };

    let non_exp = mesh_term("Neoplasms", false, true);
    let exp = mesh_term("Neoplasms", true, true);
    let subsumption = analyze_declared_query_model(&non_exp, &exp, &assumptions, budget);
    assert_eq!(
        subsumption.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&non_exp, &exp, &assumptions, &subsumption)?;

    // Exploded MeSH:Neoplasms == OR over {Neoplasms, Carcinoma, Sarcoma, Adenocarcinoma}
    let explicit_union = or(
        or(
            mesh_term("Neoplasms", false, false),
            mesh_term("Carcinoma", false, false),
        ),
        or(
            mesh_term("Sarcoma", false, false),
            mesh_term("Adenocarcinoma", false, false),
        ),
    );
    let eq = analyze_declared_query_model(&exp, &explicit_union, &assumptions, budget);
    assert_eq!(eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&exp, &explicit_union, &assumptions, &eq)?;

    // SubjectHeading without vocabulary uses plain text key.
    let plain_exp = QueryExpr::Term {
        term: SearchTerm {
            text: "HeadingsRoot".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: None,
            explode: true,
            phrase: false,
            truncation: false,
        },
    };
    let plain_child = term("ChildHeading", SearchField::SubjectHeading);
    let plain_rel = analyze_declared_query_model(&plain_child, &plain_exp, &assumptions, budget);
    assert_eq!(
        plain_rel.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&plain_child, &plain_exp, &assumptions, &plain_rel)?;

    // Missing root key -> Unknown(UnmappedVocabularyExpansion)
    let missing = mesh_term("MissingHeading", true, false);
    let missing_report = analyze_declared_query_model(&missing, &non_exp, &assumptions, budget);
    assert!(matches!(
        missing_report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedVocabularyExpansion,
            ..
        }
    ));

    Ok(())
}

#[test]
fn truncation_expansion_and_phrase_distinction() -> TestResult {
    let budget = QueryEquivalenceBudget::default();
    let mut trunc = BTreeMap::new();
    trunc.insert(
        "genom".to_owned(),
        vec!["genome".to_owned(), "genomics".to_owned()],
    );
    trunc.insert(
        "rare dis".to_owned(),
        vec!["rare disease".to_owned(), "rare disorder".to_owned()],
    );

    let assumptions = DeclaredSemanticsAssumptions {
        truncation_expansions: trunc,
        ..DeclaredSemanticsAssumptions::default()
    };

    let trunc_q = trunc_term("genom", SearchField::Title, false);
    let explicit_q = or(
        term("genome", SearchField::Title),
        term("genomics", SearchField::Title),
    );
    let eq = analyze_declared_query_model(&trunc_q, &explicit_q, &assumptions, budget);
    assert_eq!(eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&trunc_q, &explicit_q, &assumptions, &eq)?;

    // Narrower concrete literal vs truncation
    let concrete = term("genome", SearchField::Title);
    let broad = analyze_declared_query_model(&concrete, &trunc_q, &assumptions, budget);
    assert_eq!(
        broad.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&concrete, &trunc_q, &assumptions, &broad)?;

    // Truncation + phrase keeps phrase-distinct semantics.
    let trunc_phrase = trunc_term("rare dis", SearchField::Abstract, true);
    let explicit_phrase = or(
        phrase_term("rare disease", SearchField::Abstract),
        phrase_term("rare disorder", SearchField::Abstract),
    );
    let phrase_eq =
        analyze_declared_query_model(&trunc_phrase, &explicit_phrase, &assumptions, budget);
    assert_eq!(phrase_eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&trunc_phrase, &explicit_phrase, &assumptions, &phrase_eq)?;

    let bare_vs_phrase = analyze_declared_query_model(
        &trunc_phrase,
        &term("rare disease", SearchField::Abstract),
        &assumptions,
        budget,
    );
    assert_eq!(
        bare_vs_phrase.classification,
        SemanticClassification::Incomparable
    );
    verify_report_and_witnesses(
        &trunc_phrase,
        &term("rare disease", SearchField::Abstract),
        &assumptions,
        &bare_vs_phrase,
    )?;

    // Single-word phrase vs bare term must stay distinct too.
    let single_phrase = phrase_term("alpha", SearchField::Title);
    let single_bare = term("alpha", SearchField::Title);
    let single_cmp =
        analyze_declared_query_model(&single_phrase, &single_bare, &assumptions, budget);
    assert_eq!(
        single_cmp.classification,
        SemanticClassification::Incomparable
    );
    verify_report_and_witnesses(&single_phrase, &single_bare, &assumptions, &single_cmp)?;
    assert!(single_cmp.proof.is_none());

    // Missing truncation expansion -> Unknown(UnmappedTruncationExpansion)
    let missing_trunc = trunc_term("unmapped", SearchField::Title, false);
    let missing_report =
        analyze_declared_query_model(&missing_trunc, &concrete, &assumptions, budget);
    assert!(matches!(
        missing_report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedTruncationExpansion,
            ..
        }
    ));

    Ok(())
}

#[test]
fn proximity_axioms_guards_and_padded_witnesses() -> TestResult {
    let budget = QueryEquivalenceBudget::default();
    let disabled = DeclaredSemanticsAssumptions::default();
    let a = term("alpha", SearchField::Title);
    let b = term("beta", SearchField::Title);
    let p_ord_2 = prox(a.clone(), b.clone(), 2, true);

    // Disabled proximity -> Unknown(UnsupportedConstruct)
    let disabled_report = analyze_declared_query_model(&p_ord_2, &a, &disabled, budget);
    assert!(matches!(
        disabled_report.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnsupportedConstruct,
            ..
        }
    ));

    let enabled = DeclaredSemanticsAssumptions {
        allow_exact_proximity_predicates: true,
        ..DeclaredSemanticsAssumptions::default()
    };

    // Unsupported proximity shapes -> Unknown(UnsupportedConstruct)
    let bad_proxs = [
        prox(and(a.clone(), b.clone()), b.clone(), 2, true),
        prox(phrase_term("alpha", SearchField::Title), b.clone(), 2, true),
        prox(
            trunc_term("alpha", SearchField::Title, false),
            b.clone(),
            2,
            true,
        ),
        prox(a.clone(), term("beta", SearchField::Abstract), 2, true),
        prox(
            term("alpha", SearchField::TitleAbstract),
            term("beta", SearchField::TitleAbstract),
            2,
            true,
        ),
    ];
    for bad in bad_proxs {
        let rep = analyze_declared_query_model(&bad, &a, &enabled, budget);
        assert!(matches!(
            rep.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::UnsupportedConstruct,
                ..
            }
        ));
    }

    // Axiom 1: prox(A, B, 2, true) => A AND B
    let both = and(a.clone(), b.clone());
    let ax1 = analyze_declared_query_model(&p_ord_2, &both, &enabled, budget);
    assert_eq!(
        ax1.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&p_ord_2, &both, &enabled, &ax1)?;
    let added = ax1.added_witness.as_ref().ok_or("expected added witness")?;
    assert!(added.title_tokens.len() >= 4);

    // Axiom 2: prox(A, B, 1, ord) => prox(A, B, 3, ord) for both ordered and unordered
    for ordered in [true, false] {
        let p1 = prox(a.clone(), b.clone(), 1, ordered);
        let p3 = prox(a.clone(), b.clone(), 3, ordered);
        let ax2 = analyze_declared_query_model(&p1, &p3, &enabled, budget);
        assert_eq!(
            ax2.classification,
            SemanticClassification::BroadenedSuperset
        );
        verify_report_and_witnesses(&p1, &p3, &enabled, &ax2)?;
    }

    // Axiom 3: prox(A, B, 2, true) => prox(A, B, 2, false)
    let p_unord_2 = prox(a.clone(), b.clone(), 2, false);
    let ax3 = analyze_declared_query_model(&p_ord_2, &p_unord_2, &enabled, budget);
    assert_eq!(
        ax3.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&p_ord_2, &p_unord_2, &enabled, &ax3)?;

    // Reverse ordered also implies unordered: prox(B, A, 2, true) => prox(A, B, 2, false)
    let p_rev_2 = prox(b.clone(), a.clone(), 2, true);
    let ax3_rev = analyze_declared_query_model(&p_rev_2, &p_unord_2, &enabled, budget);
    assert_eq!(
        ax3_rev.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&p_rev_2, &p_unord_2, &enabled, &ax3_rev)?;

    // Cross-distance ordered -> unordered: prox(A, B, 1, true) => prox(A, B, 3, false)
    let p_ord_1 = prox(a.clone(), b.clone(), 1, true);
    let p_unord_3 = prox(a.clone(), b.clone(), 3, false);
    let cross = analyze_declared_query_model(&p_ord_1, &p_unord_3, &enabled, budget);
    assert_eq!(
        cross.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&p_ord_1, &p_unord_3, &enabled, &cross)?;

    // Unordered symmetry: A NEAR/2 B == B NEAR/2 A
    let sym_left = prox(a.clone(), b.clone(), 2, false);
    let sym_right = prox(b.clone(), a.clone(), 2, false);
    let sym = analyze_declared_query_model(&sym_left, &sym_right, &enabled, budget);
    assert_eq!(sym.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&sym_left, &sym_right, &enabled, &sym)?;

    // Disjunction of both ordered directions == unordered at same distance
    let either_dir = or(p_ord_2, p_rev_2);
    let disj_eq = analyze_declared_query_model(&either_dir, &p_unord_2, &enabled, budget);
    assert_eq!(disj_eq.classification, SemanticClassification::Equivalent);
    verify_report_and_witnesses(&either_dir, &p_unord_2, &enabled, &disj_eq)?;

    // Self-proximity requires two distinct occurrences (`i != j`)
    let self_prox = prox(a.clone(), a.clone(), 2, false);
    let self_cmp = analyze_declared_query_model(&self_prox, &a, &enabled, budget);
    assert_eq!(
        self_cmp.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&self_prox, &a, &enabled, &self_cmp)?;

    // Excessive distance requiring > 128 padding tokens fails closed cleanly.
    let huge = prox(a, b, 200, false);
    let huge_rep = analyze_declared_query_model(&huge, &both, &enabled, budget);
    assert!(matches!(
        huge_rep.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnsupportedConstruct,
            ..
        }
    ));

    Ok(())
}

fn strategy(query: QueryExpr, limits: SearchLimit) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "s1".to_owned(),
        review_id: "r1".to_owned(),
        source_id: "pubmed".to_owned(),
        dialect: SearchDialect::PubMed,
        query,
        limits,
        translated_from: None,
        notes: Vec::new(),
    }
}

#[test]
fn compiler_analyze_declared_model_rejects_limits_and_delegates_clean_strategies() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();
    let clean = strategy(term("alpha", SearchField::Title), SearchLimit::default());
    let clean_ta = strategy(
        term("alpha", SearchField::TitleAbstract),
        SearchLimit::default(),
    );

    let ok_rep = QueryCompiler::analyze_declared_model(&clean, &clean_ta, &assumptions, budget);
    assert_eq!(
        ok_rep.classification,
        SemanticClassification::BroadenedSuperset
    );
    verify_report_and_witnesses(&clean.query, &clean_ta.query, &assumptions, &ok_rep)?;
    assert!(ok_rep.proof.is_some());

    for limits in [
        SearchLimit {
            publication_date: Some(DateLimit {
                from_year: Some(2020),
                to_year: None,
            }),
            ..SearchLimit::default()
        },
        SearchLimit {
            languages: vec!["English".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            publication_types: vec!["Randomized Controlled Trial".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            filters: vec!["rct-filter".to_owned()],
            ..SearchLimit::default()
        },
    ] {
        let restricted = strategy(term("alpha", SearchField::Title), limits);
        for (left, right) in [(&clean, &restricted), (&restricted, &clean)] {
            let rep = QueryCompiler::analyze_declared_model(left, right, &assumptions, budget);
            assert!(matches!(
                rep.classification,
                SemanticClassification::Unknown {
                    reason: UnknownClassificationReason::UnmodelledRestriction,
                    ..
                }
            ));
            assert!(rep.proof.is_none());
            assert!(rep.usage.is_none());
        }
    }

    Ok(())
}

#[test]
fn budgets_and_invalid_inputs_fail_closed() {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let default = QueryEquivalenceBudget::default();
    let simple = term("alpha", SearchField::Title);
    let ta = term("alpha", SearchField::TitleAbstract);

    for (budget, source) in [
        (
            QueryEquivalenceBudget {
                max_input_nodes: 1,
                ..default
            },
            simple.clone(),
        ),
        (
            QueryEquivalenceBudget {
                max_depth: 1,
                ..default
            },
            and(simple.clone(), simple.clone()),
        ),
        (
            QueryEquivalenceBudget {
                max_input_text_bytes: 5,
                ..default
            },
            simple.clone(),
        ),
        (
            QueryEquivalenceBudget {
                max_variables: 1,
                ..default
            },
            ta,
        ),
        (
            QueryEquivalenceBudget {
                max_bdd_nodes: 2,
                ..default
            },
            simple.clone(),
        ),
        (
            QueryEquivalenceBudget {
                max_work_units: 1,
                ..default
            },
            simple.clone(),
        ),
    ] {
        let rep = analyze_declared_query_model(&source, &simple, &assumptions, budget);
        assert!(matches!(
            rep.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::BudgetExceeded,
                ..
            }
        ));
        assert!(rep.proof.is_none());
        assert!(rep.usage.is_none());
    }

    // Invalid budgets -> InvalidInput
    for bad_budget in [
        QueryEquivalenceBudget {
            max_input_nodes: 0,
            ..default
        },
        QueryEquivalenceBudget {
            max_input_nodes: 5000,
            ..default
        },
        QueryEquivalenceBudget {
            max_bdd_nodes: 1,
            ..default
        },
    ] {
        let rep = analyze_declared_query_model(&simple, &simple, &assumptions, bad_budget);
        assert!(matches!(
            rep.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::InvalidInput,
                ..
            }
        ));
    }

    // Invalid assumptions -> InvalidInput
    let bad_assumptions = DeclaredSemanticsAssumptions {
        field_subsumptions: vec![
            FieldSubsumption {
                narrower: SearchField::Title,
                broader: SearchField::TitleAbstract,
            },
            FieldSubsumption {
                narrower: SearchField::Title,
                broader: SearchField::TitleAbstract,
            },
        ],
        ..DeclaredSemanticsAssumptions::default()
    };
    let rep_bad_assumptions =
        analyze_declared_query_model(&simple, &simple, &bad_assumptions, default);
    assert!(matches!(
        rep_bad_assumptions.classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::InvalidInput,
            ..
        }
    ));

    // Invalid queries -> InvalidInput (including distance == 0 even if proximity disabled)
    for bad_query in [
        term("", SearchField::Title),
        term("bad\n", SearchField::Title),
        QueryExpr::And {
            children: vec![simple.clone()],
        },
        prox(simple.clone(), simple.clone(), 0, true),
    ] {
        let rep = analyze_declared_query_model(&bad_query, &simple, &assumptions, default);
        assert!(matches!(
            rep.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::InvalidInput,
                ..
            }
        ));
    }
}

#[test]
fn direct_witness_evaluator_handles_proximity_distance_and_fails_closed() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions {
        allow_exact_proximity_predicates: true,
        ..DeclaredSemanticsAssumptions::default()
    };
    let witness = RealizableDocumentWitness {
        title_tokens: vec![
            "alpha".to_owned(),
            "pad".to_owned(),
            "beta".to_owned(),
            "\"exact phrase\"".to_owned(),
        ],
        abstract_tokens: Vec::new(),
        keyword_tokens: vec!["kw1".to_owned()],
        subject_headings: vec!["MeSH:Neoplasms".to_owned()],
        matched_source: true,
        matched_target: false,
        realizability_verified: true,
        claim_boundary: EXPECTED_CLAIM_BOUNDARY.to_owned(),
    };

    let a = term("alpha", SearchField::Title);
    let b = term("beta", SearchField::Title);
    assert!(evaluate_expr_on_witness(
        &prox(a.clone(), b.clone(), 1, true),
        &assumptions,
        &witness
    )?);
    assert!(!evaluate_expr_on_witness(
        &prox(b.clone(), a.clone(), 1, true),
        &assumptions,
        &witness
    )?);
    assert!(evaluate_expr_on_witness(
        &prox(b.clone(), a.clone(), 1, false),
        &assumptions,
        &witness
    )?);
    assert!(evaluate_expr_on_witness(
        &phrase_term("exact phrase", SearchField::Title),
        &assumptions,
        &witness
    )?);
    assert!(!evaluate_expr_on_witness(
        &term("exact phrase", SearchField::Title),
        &assumptions,
        &witness
    )?);
    assert!(evaluate_expr_on_witness(
        &mesh_term("Neoplasms", false, false),
        &assumptions,
        &witness
    )?);

    // Unmapped field / missing expansion / disabled proximity in second branch must still error!
    let unmapped_second_branch = or(a.clone(), term("x", SearchField::Author));
    assert!(matches!(
        evaluate_expr_on_witness(&unmapped_second_branch, &assumptions, &witness),
        Err(QueryEquivalenceError::Unsupported { .. })
    ));

    let missing_vocab_second_branch = and(
        term("missing", SearchField::Title),
        mesh_term("Unknown", true, false),
    );
    assert!(matches!(
        evaluate_expr_on_witness(&missing_vocab_second_branch, &assumptions, &witness),
        Err(QueryEquivalenceError::Unsupported { .. })
    ));

    let disabled = DeclaredSemanticsAssumptions::default();
    assert!(matches!(
        evaluate_expr_on_witness(&prox(a, b, 1, true), &disabled, &witness),
        Err(QueryEquivalenceError::Unsupported { .. })
    ));

    Ok(())
}
