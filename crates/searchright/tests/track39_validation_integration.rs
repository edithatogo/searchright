//! End-to-end Track 39 integration tests for declared dialect semantics and validation.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use evidence_search_core::{
    QueryCompiler, QueryEquivalenceBudget, analyze_declared_query_model, analyze_query_equivalence,
    evaluate_expr_on_witness,
};
use searchright_contracts::{
    DateLimit, DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, FieldSubsumption,
    QueryExpr, SEARCH_STRATEGY_SCHEMA_VERSION, SearchDialect, SearchField, SearchLimit,
    SearchStrategy, SearchTerm, SemanticClassification, SemanticRelation, TranslationFidelity,
    UnknownClassificationReason,
};
use searchright_validation::ValidationError;
use searchright_validation::engine_benchmark::{
    AdoptionDecision, EngineMeasurementReport, WorkloadMeasurement,
    evaluate_bdd_engine_measurements,
};
use searchright_validation::retention_benchmark::{
    RetentionBenchmarkCase, RetentionBenchmarkSummary, RetentionCorpusDocument,
    evaluate_retention_benchmark,
};
use searchright_validation::semantic_comparison::{
    TranslationComparisonAssessment, assess_translation_comparison,
};
use searchright_validation::witness_check::{
    WitnessVerificationSummary, evaluate_witness_independently, verify_comparison_report,
};

type TestResult = Result<(), Box<dyn Error>>;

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
            phrase: false,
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

const fn and_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::And { children }
}

const fn or_group(children: Vec<QueryExpr>) -> QueryExpr {
    QueryExpr::Or { children }
}

fn prox_expr(
    left_text: &str,
    right_text: &str,
    field: SearchField,
    distance: u16,
    ordered: bool,
) -> QueryExpr {
    QueryExpr::Proximity {
        left: Box::new(text_term(left_text, field.clone())),
        right: Box::new(text_term(right_text, field)),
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
        review_id: "review-track39".to_owned(),
        source_id: "source-track39".to_owned(),
        dialect,
        query,
        limits,
        translated_from: None,
        notes: Vec::new(),
    }
}

fn corpus_doc(
    doc_id: &str,
    title_tokens: &[&str],
    abstract_tokens: &[&str],
) -> RetentionCorpusDocument {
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

fn rich_assumptions() -> DeclaredSemanticsAssumptions {
    let mut vocabulary_expansions = BTreeMap::new();
    vocabulary_expansions.insert(
        "MeSH:Neoplasms".to_owned(),
        vec!["MeSH:Carcinoma".to_owned(), "MeSH:Melanoma".to_owned()],
    );
    vocabulary_expansions.insert("MeSH:Carcinoma".to_owned(), Vec::new());
    vocabulary_expansions.insert("MeSH:Melanoma".to_owned(), Vec::new());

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

fn check_witness_agreement(
    source: &QueryExpr,
    target: &QueryExpr,
    report: &DeclaredModelComparisonReport,
) -> TestResult {
    let summary: WitnessVerificationSummary = verify_comparison_report(source, target, report)?;
    assert!(summary.valid);
    assert!(summary.classification_consistent);

    for witness in [&report.lost_witness, &report.added_witness]
        .into_iter()
        .flatten()
    {
        assert_eq!(
            evaluate_witness_independently(source, &report.assumptions, witness)?,
            evaluate_expr_on_witness(source, &report.assumptions, witness)?
        );
        assert_eq!(
            evaluate_witness_independently(target, &report.assumptions, witness)?,
            evaluate_expr_on_witness(target, &report.assumptions, witness)?
        );
    }

    Ok(())
}

const fn classification_tag(classification: &SemanticClassification) -> &'static str {
    match classification {
        SemanticClassification::Equivalent => "equivalent",
        SemanticClassification::BroadenedSuperset => "broadened_superset",
        SemanticClassification::NarrowedSubset => "narrowed_subset",
        SemanticClassification::Incomparable => "incomparable",
        SemanticClassification::Unknown { reason, .. } => match reason {
            UnknownClassificationReason::UnsupportedConstruct => "unknown:unsupported_construct",
            UnknownClassificationReason::UnmappedVocabularyExpansion => {
                "unknown:unmapped_vocabulary_expansion"
            }
            UnknownClassificationReason::UnmappedTruncationExpansion => {
                "unknown:unmapped_truncation_expansion"
            }
            UnknownClassificationReason::UnmodelledRestriction => "unknown:unmodelled_restriction",
            UnknownClassificationReason::BudgetExceeded => "unknown:budget_exceeded",
            UnknownClassificationReason::InvalidInput => "unknown:invalid_input",
            UnknownClassificationReason::UnmappedFieldScope => "unknown:unmapped_field_scope",
        },
    }
}

fn measure_workload(
    workload_id: &str,
    source: &QueryExpr,
    target: &QueryExpr,
    assumptions: &DeclaredSemanticsAssumptions,
    budget: QueryEquivalenceBudget,
) -> WorkloadMeasurement {
    let report = analyze_declared_query_model(source, target, assumptions, budget);
    let tag = classification_tag(&report.classification).to_owned();
    match (&report.classification, report.usage) {
        (SemanticClassification::Unknown { .. }, _) | (_, None) => WorkloadMeasurement {
            workload_id: workload_id.to_owned(),
            variables: 0,
            input_nodes: 0,
            bdd_nodes: 0,
            work_units: 0,
            classification_tag: tag,
            within_budget: false,
        },
        (_, Some(usage)) => WorkloadMeasurement {
            workload_id: workload_id.to_owned(),
            variables: usage.variables,
            input_nodes: usage.input_nodes,
            bdd_nodes: usage.bdd_nodes,
            work_units: usage.work_units,
            classification_tag: tag,
            within_budget: true,
        },
    }
}

#[test]
fn translation_comparison_preserves_crossref_field_loss_and_review() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();

    let source = strategy(
        "src-title-pubmed",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );
    let target = strategy(
        "tgt-title-crossref",
        SearchDialect::Crossref,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );

    let compiled = QueryCompiler::compile(&source, SearchDialect::Crossref)?;
    let report = QueryCompiler::analyze_declared_model(&source, &target, &assumptions, budget);
    let assessment = assess_translation_comparison(&compiled, &report)?;

    assert_eq!(
        assessment.report.classification,
        SemanticClassification::Equivalent
    );
    assert!(assessment.compiled.review_required);
    assert!(!assessment.compiled.loss_codes.is_empty());
    assert_eq!(assessment.compiled.fidelity, TranslationFidelity::Degraded);
    assert!(assessment.compiler_review_preserved);
    assert!(!assessment.live_equivalence_proven);

    let encoded = serde_json::to_string(&assessment)?;
    let decoded: TranslationComparisonAssessment = serde_json::from_str(&encoded)?;
    assert_eq!(decoded, assessment);

    let restricted_limits = [
        SearchLimit {
            languages: vec!["eng".to_owned()],
            rationale: vec!["English-only screening scope".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            publication_date: Some(DateLimit {
                from_year: Some(2020),
                to_year: Some(2026),
            }),
            rationale: vec!["Recent clinical evidence window".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            publication_types: vec!["Randomized Controlled Trial".to_owned()],
            rationale: vec!["RCT eligibility criterion".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            filters: vec!["cochrane-rct-filter-v1".to_owned()],
            rationale: vec!["Validated method filter".to_owned()],
            ..SearchLimit::default()
        },
    ];

    for (idx, limits) in restricted_limits.into_iter().enumerate() {
        let restricted = strategy(
            &format!("restricted-{idx}"),
            SearchDialect::PubMed,
            text_term("sepsis", SearchField::Title),
            limits,
        );
        let restricted_compiled = QueryCompiler::compile(&restricted, SearchDialect::Crossref)?;
        let restricted_report =
            QueryCompiler::analyze_declared_model(&source, &restricted, &assumptions, budget);
        let restricted_assessment =
            assess_translation_comparison(&restricted_compiled, &restricted_report)?;

        assert!(matches!(
            restricted_assessment.report.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::UnmodelledRestriction,
                ..
            }
        ));
        assert!(restricted_assessment.compiled.review_required);
        assert!(restricted_assessment.compiler_review_preserved);
        assert!(!restricted_assessment.live_equivalence_proven);
    }

    Ok(())
}

#[test]
fn independent_witness_evaluator_agrees_with_core_across_declared_features() -> TestResult {
    let assumptions = rich_assumptions();
    let budget = QueryEquivalenceBudget::default();

    let title_alpha = text_term("alpha", SearchField::Title);
    let title_beta = text_term("beta", SearchField::Title);
    let abstract_alpha = text_term("alpha", SearchField::Abstract);
    let abstract_beta = text_term("beta", SearchField::Abstract);
    let tiab_alpha = text_term("alpha", SearchField::TitleAbstract);

    // 1. Equivalent
    let eq_src = and_expr(title_alpha.clone(), abstract_beta.clone());
    let eq_tgt = and_expr(abstract_beta.clone(), title_alpha.clone());
    let eq_report = analyze_declared_query_model(&eq_src, &eq_tgt, &assumptions, budget);
    assert_eq!(eq_report.classification, SemanticClassification::Equivalent);
    check_witness_agreement(&eq_src, &eq_tgt, &eq_report)?;

    // 2. BroadenedSuperset
    let broad_tgt = or_expr(title_alpha.clone(), title_beta.clone());
    let broad_report = analyze_declared_query_model(&title_alpha, &broad_tgt, &assumptions, budget);
    assert_eq!(
        broad_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    check_witness_agreement(&title_alpha, &broad_tgt, &broad_report)?;

    // 3. NarrowedSubset
    let narrow_report =
        analyze_declared_query_model(&broad_tgt, &title_alpha, &assumptions, budget);
    assert_eq!(
        narrow_report.classification,
        SemanticClassification::NarrowedSubset
    );
    check_witness_agreement(&broad_tgt, &title_alpha, &narrow_report)?;

    // 4. Incomparable
    let inc_report =
        analyze_declared_query_model(&title_alpha, &abstract_beta, &assumptions, budget);
    assert_eq!(
        inc_report.classification,
        SemanticClassification::Incomparable
    );
    check_witness_agreement(&title_alpha, &abstract_beta, &inc_report)?;

    // 5. TitleAbstract union (Equivalent and BroadenedSuperset)
    let tiab_union = or_expr(title_alpha.clone(), abstract_alpha);
    let tiab_eq_report =
        analyze_declared_query_model(&tiab_alpha, &tiab_union, &assumptions, budget);
    assert_eq!(
        tiab_eq_report.classification,
        SemanticClassification::Equivalent
    );
    check_witness_agreement(&tiab_alpha, &tiab_union, &tiab_eq_report)?;

    let tiab_broad_report =
        analyze_declared_query_model(&title_alpha, &tiab_alpha, &assumptions, budget);
    assert_eq!(
        tiab_broad_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    check_witness_agreement(&title_alpha, &tiab_alpha, &tiab_broad_report)?;

    // 6. MeSH explode: true
    let mesh_noexp = mesh_term("Neoplasms", false);
    let mesh_exp = mesh_term("Neoplasms", true);
    let mesh_report = analyze_declared_query_model(&mesh_noexp, &mesh_exp, &assumptions, budget);
    assert_eq!(
        mesh_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    check_witness_agreement(&mesh_noexp, &mesh_exp, &mesh_report)?;

    let mesh_union = or_group(vec![
        mesh_noexp,
        mesh_term("Carcinoma", false),
        mesh_term("Melanoma", false),
    ]);
    let mesh_eq_report = analyze_declared_query_model(&mesh_exp, &mesh_union, &assumptions, budget);
    assert_eq!(
        mesh_eq_report.classification,
        SemanticClassification::Equivalent
    );
    check_witness_agreement(&mesh_exp, &mesh_union, &mesh_eq_report)?;

    // 7. Truncation
    let genome = text_term("genome", SearchField::Title);
    let genom_trunc = trunc_term("genom", SearchField::Title);
    let trunc_report = analyze_declared_query_model(&genome, &genom_trunc, &assumptions, budget);
    assert_eq!(
        trunc_report.classification,
        SemanticClassification::BroadenedSuperset
    );
    check_witness_agreement(&genome, &genom_trunc, &trunc_report)?;

    // 8. Quoted phrase vs bare term
    let bare_phrase_text = text_term("rare disease", SearchField::Title);
    let quoted_phrase = phrase_term("rare disease", SearchField::Title);
    let phrase_report =
        analyze_declared_query_model(&bare_phrase_text, &quoted_phrase, &assumptions, budget);
    assert_eq!(
        phrase_report.classification,
        SemanticClassification::Incomparable
    );
    check_witness_agreement(&bare_phrase_text, &quoted_phrase, &phrase_report)?;

    // 9. Ordered and unordered proximity (including padded separators)
    let prox_ord_d1 = prox_expr("alpha", "beta", SearchField::Title, 1, true);
    let prox_unord_d1 = prox_expr("alpha", "beta", SearchField::Title, 1, false);
    let prox_ord_d3 = prox_expr("alpha", "beta", SearchField::Title, 3, true);
    let title_conj = and_expr(title_alpha.clone(), title_beta);

    let ord_vs_unord =
        analyze_declared_query_model(&prox_ord_d1, &prox_unord_d1, &assumptions, budget);
    assert_eq!(
        ord_vs_unord.classification,
        SemanticClassification::BroadenedSuperset
    );
    check_witness_agreement(&prox_ord_d1, &prox_unord_d1, &ord_vs_unord)?;

    let ord_d1_vs_d3 =
        analyze_declared_query_model(&prox_ord_d1, &prox_ord_d3, &assumptions, budget);
    assert_eq!(
        ord_d1_vs_d3.classification,
        SemanticClassification::BroadenedSuperset
    );
    let Some(padded_witness) = ord_d1_vs_d3.added_witness.as_ref() else {
        return Err("expected added_witness with padded separators for distance broadening".into());
    };
    assert!(
        padded_witness
            .title_tokens
            .iter()
            .any(|token| token.starts_with("__sr_sep_")),
        "expected padded separator tokens in proximity witness: {:?}",
        padded_witness.title_tokens
    );
    check_witness_agreement(&prox_ord_d1, &prox_ord_d3, &ord_d1_vs_d3)?;

    let prox_vs_and = analyze_declared_query_model(&prox_ord_d1, &title_conj, &assumptions, budget);
    assert_eq!(
        prox_vs_and.classification,
        SemanticClassification::BroadenedSuperset
    );
    let Some(conj_added) = prox_vs_and.added_witness.as_ref() else {
        return Err("expected added_witness with padded separators for proximity vs AND".into());
    };
    assert!(
        conj_added
            .title_tokens
            .iter()
            .any(|token| token.starts_with("__sr_sep_")),
        "expected padded separator tokens in proximity-vs-AND witness: {:?}",
        conj_added.title_tokens
    );
    check_witness_agreement(&prox_ord_d1, &title_conj, &prox_vs_and)?;

    let narrowed_prox =
        analyze_declared_query_model(&prox_unord_d1, &prox_ord_d1, &assumptions, budget);
    assert_eq!(
        narrowed_prox.classification,
        SemanticClassification::NarrowedSubset
    );
    check_witness_agreement(&prox_unord_d1, &prox_ord_d1, &narrowed_prox)?;

    // 10. Negative check: attach structurally valid BroadenedSuperset proof onto Equivalent report
    let mut wrong_valid_proof =
        analyze_declared_query_model(&title_alpha, &title_alpha, &assumptions, budget);
    let broadened_proof = analyze_query_equivalence(&title_alpha, &broad_tgt, budget)?;
    assert_eq!(
        broadened_proof.relation,
        SemanticRelation::BroadenedSuperset
    );
    wrong_valid_proof.proof = Some(broadened_proof);
    assert!(matches!(
        verify_comparison_report(&title_alpha, &title_alpha, &wrong_valid_proof),
        Err(ValidationError::Invariant(_))
    ));

    Ok(())
}

#[test]
fn bdd_engine_measurements_evaluate_all_five_workloads_and_retain_baseline() -> TestResult {
    let default_assumptions = DeclaredSemanticsAssumptions::default();
    let default_budget = QueryEquivalenceBudget::default();

    // 1. simple_4var
    let simple_src = and_group(vec![
        text_term("asthma", SearchField::TitleAbstract),
        text_term("inhaler", SearchField::Title),
        text_term("trial", SearchField::Abstract),
    ]);
    let simple_tgt = and_group(vec![
        or_expr(
            text_term("asthma", SearchField::Title),
            text_term("asthma", SearchField::Abstract),
        ),
        text_term("inhaler", SearchField::Title),
        text_term("trial", SearchField::Abstract),
    ]);
    let simple_4var = measure_workload(
        "simple_4var",
        &simple_src,
        &simple_tgt,
        &default_assumptions,
        default_budget,
    );

    // 2. pico_16var
    let p_block = or_group(vec![
        text_term("pico_p1", SearchField::Title),
        text_term("pico_p2", SearchField::Title),
        text_term("pico_p3", SearchField::Title),
        text_term("pico_p4", SearchField::Title),
    ]);
    let i_block = or_group(vec![
        text_term("pico_i1", SearchField::Title),
        text_term("pico_i2", SearchField::Title),
        text_term("pico_i3", SearchField::Title),
        text_term("pico_i4", SearchField::Title),
    ]);
    let c_block = or_group(vec![
        text_term("pico_c1", SearchField::Title),
        text_term("pico_c2", SearchField::Title),
        text_term("pico_c3", SearchField::Title),
        text_term("pico_c4", SearchField::Title),
    ]);
    let o_block = or_group(vec![
        text_term("pico_o1", SearchField::Title),
        text_term("pico_o2", SearchField::Title),
        text_term("pico_o3", SearchField::Title),
        text_term("pico_o4", SearchField::Title),
    ]);
    let pico_src = and_group(vec![
        p_block.clone(),
        i_block.clone(),
        c_block,
        o_block.clone(),
    ]);
    let pico_tgt = and_group(vec![p_block, i_block, o_block]);
    let pico_16var = measure_workload(
        "pico_16var",
        &pico_src,
        &pico_tgt,
        &default_assumptions,
        default_budget,
    );

    // 3. vocab_trunc_24var
    let mut vocab_map = BTreeMap::new();
    vocab_map.insert(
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
    let mut trunc_map = BTreeMap::new();
    trunc_map.insert(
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
    trunc_map.insert(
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
    let vocab_assumptions = DeclaredSemanticsAssumptions {
        vocabulary_expansions: vocab_map,
        truncation_expansions: trunc_map,
        ..DeclaredSemanticsAssumptions::default()
    };
    let vocab_src = and_group(vec![
        mesh_term("Cardiovascular Diseases", false),
        trunc_term("cardi*", SearchField::Title),
        trunc_term("therap*", SearchField::Abstract),
    ]);
    let vocab_tgt = and_group(vec![
        mesh_term("Cardiovascular Diseases", true),
        trunc_term("cardi*", SearchField::Title),
        trunc_term("therap*", SearchField::Abstract),
    ]);
    let vocab_trunc_24var = measure_workload(
        "vocab_trunc_24var",
        &vocab_src,
        &vocab_tgt,
        &vocab_assumptions,
        default_budget,
    );

    // 4. proximity_32var
    let prox_assumptions = DeclaredSemanticsAssumptions {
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
            .map(|(left, right)| prox_expr(left, right, SearchField::Title, 1, true))
            .collect(),
    );
    let source_abstract = or_group(
        abstract_pairs
            .iter()
            .map(|(left, right)| prox_expr(left, right, SearchField::Abstract, 1, true))
            .collect(),
    );
    let kw0 = text_term("prox_kw0", SearchField::Keyword);
    let kw1 = text_term("prox_kw1", SearchField::Keyword);

    let mut target_title_clauses = Vec::with_capacity(6);
    for (left, right) in title_pairs {
        target_title_clauses.push(prox_expr(left, right, SearchField::Title, 2, true));
        target_title_clauses.push(prox_expr(left, right, SearchField::Title, 2, false));
    }
    let mut target_abstract_clauses = Vec::with_capacity(6);
    for (left, right) in abstract_pairs {
        target_abstract_clauses.push(prox_expr(left, right, SearchField::Abstract, 2, true));
        target_abstract_clauses.push(prox_expr(left, right, SearchField::Abstract, 2, false));
    }
    let prox_src = and_group(vec![source_title, source_abstract, kw0.clone()]);
    let prox_tgt = and_group(vec![
        or_group(target_title_clauses),
        or_group(target_abstract_clauses),
        or_expr(kw0, kw1),
    ]);
    let proximity_32var = measure_workload(
        "proximity_32var",
        &prox_src,
        &prox_tgt,
        &prox_assumptions,
        default_budget,
    );

    // 5. budget_stress_probe
    let stress_first_half = or_group(vec![
        text_term("stress_00", SearchField::Title),
        text_term("stress_01", SearchField::Title),
        text_term("stress_02", SearchField::Title),
        text_term("stress_03", SearchField::Title),
        text_term("stress_04", SearchField::Title),
        text_term("stress_05", SearchField::Title),
    ]);
    let stress_second_half = or_group(vec![
        text_term("stress_06", SearchField::Title),
        text_term("stress_07", SearchField::Title),
        text_term("stress_08", SearchField::Title),
        text_term("stress_09", SearchField::Title),
        text_term("stress_10", SearchField::Title),
        text_term("stress_11", SearchField::Title),
    ]);
    let stress_src = and_expr(stress_first_half.clone(), stress_second_half);
    let stress_budget = QueryEquivalenceBudget {
        max_variables: 4,
        max_bdd_nodes: 4,
        ..default_budget
    };
    let budget_stress_probe = measure_workload(
        "budget_stress_probe",
        &stress_src,
        &stress_first_half,
        &default_assumptions,
        stress_budget,
    );

    let workloads = vec![
        simple_4var,
        pico_16var,
        vocab_trunc_24var,
        proximity_32var,
        budget_stress_probe,
    ];
    let report = evaluate_bdd_engine_measurements(workloads)?;

    let [w1, w2, w3, w4, w5]: &[WorkloadMeasurement; 5] = report
        .workloads
        .as_slice()
        .try_into()
        .map_err(|_| "expected five workload measurements")?;
    for workload in [w1, w2, w3, w4] {
        assert!(workload.within_budget);
        assert!(workload.bdd_nodes >= 2);
        assert!(workload.work_units > 0);
    }
    assert!(!w5.within_budget);
    assert_eq!(w5.classification_tag, "unknown:budget_exceeded");

    assert_eq!(report.decision, AdoptionDecision::RetainBaseline);
    assert!(
        report
            .evaluations
            .iter()
            .any(|eval| eval.candidate == "oxidd"
                && eval.decision == AdoptionDecision::RetainBaseline)
    );
    assert!(
        report
            .evaluations
            .iter()
            .any(|eval| eval.candidate == "smt_z3_or_sat"
                && eval.decision == AdoptionDecision::RetainBaseline)
    );

    let encoded = serde_json::to_string(&report)?;
    let decoded: EngineMeasurementReport = serde_json::from_str(&encoded)?;
    assert_eq!(decoded, report);

    Ok(())
}

#[test]
fn retention_benchmark_integrates_core_reports_with_zero_silent_failures() -> TestResult {
    let assumptions = DeclaredSemanticsAssumptions::default();
    let budget = QueryEquivalenceBudget::default();

    let eq_src = strategy(
        "src-eq",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::TitleAbstract),
        SearchLimit::default(),
    );
    let eq_tgt = strategy(
        "tgt-eq",
        SearchDialect::Embase,
        or_expr(
            text_term("sepsis", SearchField::Title),
            text_term("sepsis", SearchField::Abstract),
        ),
        SearchLimit::default(),
    );
    let eq_report = QueryCompiler::analyze_declared_model(&eq_src, &eq_tgt, &assumptions, budget);
    let eq_case = RetentionBenchmarkCase {
        case_id: "case-equivalent".to_owned(),
        source: eq_src,
        target: eq_tgt,
        assumptions: assumptions.clone(),
        report: eq_report,
        corpus: vec![
            corpus_doc("doc-1", &["sepsis"], &[]),
            corpus_doc("doc-2", &[], &["sepsis"]),
            corpus_doc("doc-3", &["asthma"], &["control"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let broad_src = strategy(
        "src-broad",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );
    let broad_tgt = strategy(
        "tgt-broad",
        SearchDialect::Embase,
        text_term("sepsis", SearchField::TitleAbstract),
        SearchLimit::default(),
    );
    let broad_report =
        QueryCompiler::analyze_declared_model(&broad_src, &broad_tgt, &assumptions, budget);
    let broad_case = RetentionBenchmarkCase {
        case_id: "case-broadened".to_owned(),
        source: broad_src,
        target: broad_tgt,
        assumptions: assumptions.clone(),
        report: broad_report,
        corpus: vec![
            corpus_doc("doc-1", &["sepsis"], &[]),
            corpus_doc("doc-2", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let narrow_src = strategy(
        "src-narrow",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::TitleAbstract),
        SearchLimit::default(),
    );
    let narrow_tgt = strategy(
        "tgt-narrow",
        SearchDialect::OvidMedline,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );
    let narrow_report =
        QueryCompiler::analyze_declared_model(&narrow_src, &narrow_tgt, &assumptions, budget);
    let narrow_case = RetentionBenchmarkCase {
        case_id: "case-narrowed".to_owned(),
        source: narrow_src,
        target: narrow_tgt,
        assumptions: assumptions.clone(),
        report: narrow_report,
        corpus: vec![
            corpus_doc("doc-3", &[], &["sepsis"]),
            corpus_doc("doc-2", &["sepsis"], &[]),
            corpus_doc("doc-1", &[], &["sepsis"]),
            corpus_doc("doc-nonrel", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2", "doc-3"]),
        is_synthetic: true,
    };

    let inc_src = strategy(
        "src-inc",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );
    let inc_tgt = strategy(
        "tgt-inc",
        SearchDialect::Embase,
        text_term("sepsis", SearchField::Abstract),
        SearchLimit::default(),
    );
    let inc_report =
        QueryCompiler::analyze_declared_model(&inc_src, &inc_tgt, &assumptions, budget);
    let inc_case = RetentionBenchmarkCase {
        case_id: "case-incomparable".to_owned(),
        source: inc_src,
        target: inc_tgt,
        assumptions: assumptions.clone(),
        report: inc_report,
        corpus: vec![
            corpus_doc("doc-1", &["sepsis"], &[]),
            corpus_doc("doc-2", &[], &["sepsis"]),
        ],
        known_relevant_ids: id_set(&["doc-1", "doc-2"]),
        is_synthetic: true,
    };

    let unk_src = strategy(
        "src-unk",
        SearchDialect::PubMed,
        text_term("sepsis", SearchField::Title),
        SearchLimit::default(),
    );
    let unk_tgt = strategy(
        "tgt-unk",
        SearchDialect::Embase,
        trunc_term("sep", SearchField::Title),
        SearchLimit::default(),
    );
    let unk_report =
        QueryCompiler::analyze_declared_model(&unk_src, &unk_tgt, &assumptions, budget);
    let unk_case = RetentionBenchmarkCase {
        case_id: "case-unknown-trunc".to_owned(),
        source: unk_src,
        target: unk_tgt,
        assumptions,
        report: unk_report,
        corpus: vec![corpus_doc("doc-1", &["sepsis"], &[])],
        known_relevant_ids: id_set(&["doc-1"]),
        is_synthetic: true,
    };

    let cases = vec![eq_case, broad_case, narrow_case, inc_case, unk_case];
    let summary: RetentionBenchmarkSummary = evaluate_retention_benchmark(&cases)?;

    assert_eq!(summary.case_outcomes.len(), 5);
    assert_eq!(summary.silent_semantic_failures, 0);
    assert_eq!(summary.unknown_classifications, 1);
    assert!(summary.external_expert_strategies_required);
    assert!(!summary.live_retrieval_proven);

    let narrowed_outcome = summary
        .case_outcomes
        .iter()
        .find(|outcome| outcome.case_id == "case-narrowed")
        .ok_or("missing narrowed benchmark outcome")?;
    assert_eq!(
        narrowed_outcome.classification,
        SemanticClassification::NarrowedSubset
    );
    assert_eq!(
        narrowed_outcome.missed_known_studies,
        vec!["doc-1".to_owned(), "doc-3".to_owned()]
    );
    assert!(!narrowed_outcome.silent_semantic_failure);

    Ok(())
}
