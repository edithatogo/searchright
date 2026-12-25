//! Independent model truth tables, metamorphic laws, and fail-closed budgets.

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_contracts::{
    DateLimit, LiteralFieldModelProof, LiteralMembershipField, QueryExpr,
    SEARCH_STRATEGY_SCHEMA_VERSION, SearchDialect, SearchField, SearchLimit, SearchStrategy,
    SearchTerm, SemanticRelation, TranslationFidelity, Validate,
};
use evidence_search_core::{
    QueryCompiler, QueryEquivalenceBudget, QueryEquivalenceError, analyze_query_equivalence,
};
use proptest::prelude::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Assignment = BTreeSet<(String, LiteralMembershipField)>;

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

fn difference(left: QueryExpr, right: QueryExpr) -> QueryExpr {
    QueryExpr::Not {
        include: Box::new(left),
        exclude: Box::new(right),
    }
}

// A separate straightforward set interpreter, with no BDD, lowering, hashes,
// arena IDs, or production variable-index helper.
fn reference_matches(expression: &QueryExpr, assignment: &Assignment) -> bool {
    match expression {
        QueryExpr::Term { term } => term.fields.iter().any(|field| {
            let in_title = assignment.contains(&(term.text.clone(), LiteralMembershipField::Title));
            let in_abstract =
                assignment.contains(&(term.text.clone(), LiteralMembershipField::Abstract));
            match field {
                SearchField::Title => in_title,
                SearchField::Abstract => in_abstract,
                SearchField::TitleAbstract => in_title || in_abstract,
                _ => false,
            }
        }),
        QueryExpr::And { children } => children
            .iter()
            .all(|child| reference_matches(child, assignment)),
        QueryExpr::Or { children } => children
            .iter()
            .any(|child| reference_matches(child, assignment)),
        QueryExpr::Not { include, exclude } => {
            reference_matches(include, assignment) && !reference_matches(exclude, assignment)
        }
        QueryExpr::Proximity { .. } => false,
    }
}

fn reference_assignments() -> Vec<Assignment> {
    let mut assignments = Vec::new();
    for title in [false, true] {
        for abstract_field in [false, true] {
            for beta in [false, true] {
                let mut assignment = Assignment::new();
                for (present, text, field) in [
                    (title, "alpha", LiteralMembershipField::Title),
                    (abstract_field, "alpha", LiteralMembershipField::Abstract),
                    (beta, "beta", LiteralMembershipField::Title),
                ] {
                    if present {
                        assignment.insert((text.to_owned(), field));
                    }
                }
                assignments.push(assignment);
            }
        }
    }
    assignments
}

fn verify_against_truth_table(
    source: &QueryExpr,
    target: &QueryExpr,
    proof: &LiteralFieldModelProof,
) -> TestResult {
    proof.validate()?;
    let table = reference_assignments();
    let lost = table
        .iter()
        .find(|row| reference_matches(source, row) && !reference_matches(target, row));
    let added = table
        .iter()
        .find(|row| !reference_matches(source, row) && reference_matches(target, row));
    let expected_relation = match (lost.is_some(), added.is_some()) {
        (false, false) => SemanticRelation::Equivalent,
        (false, true) => SemanticRelation::BroadenedSuperset,
        (true, false) => SemanticRelation::NarrowedSubset,
        (true, true) => SemanticRelation::Incomparable,
    };
    assert_eq!(
        proof.relation, expected_relation,
        "source={source:?}; target={target:?}"
    );
    for (actual, expected) in [
        (&proof.lost_assignment, lost),
        (&proof.added_assignment, added),
    ] {
        assert_eq!(actual.is_some(), expected.is_some());
        if let (Some(actual), Some(expected)) = (actual, expected) {
            let expected_values = proof
                .variable_order
                .iter()
                .map(|predicate| expected.contains(&(predicate.text.clone(), predicate.field)))
                .collect::<Vec<_>>();
            assert_eq!(
                actual.values, expected_values,
                "counterassignment must be lexicographically first"
            );
            let interpreted = proof
                .variable_order
                .iter()
                .zip(&actual.values)
                .filter(|(_, value)| **value)
                .map(|(predicate, _)| (predicate.text.clone(), predicate.field))
                .collect::<Assignment>();
            assert_eq!(
                reference_matches(source, &interpreted),
                actual.matched_source
            );
            assert_eq!(
                reference_matches(target, &interpreted),
                actual.matched_target
            );
        }
    }
    assert_eq!(
        proof.source_root_hash == proof.target_root_hash,
        proof.relation == SemanticRelation::Equivalent
    );
    Ok(())
}

#[test]
fn all_small_formula_pairs_match_independent_truth_tables() -> TestResult {
    let basis = [
        term("alpha", SearchField::Title),
        term("alpha", SearchField::Abstract),
        term("beta", SearchField::Title),
        term("alpha", SearchField::TitleAbstract),
    ];
    let mut expressions = basis.to_vec();
    for left in &basis {
        for right in &basis {
            expressions.extend([
                and(left.clone(), right.clone()),
                or(left.clone(), right.clone()),
                difference(left.clone(), right.clone()),
            ]);
        }
    }
    assert_eq!(expressions.len(), 52);
    let mut canonical_roots = BTreeMap::new();
    for (source_index, source) in expressions.iter().enumerate() {
        for (target_index, target) in expressions.iter().enumerate() {
            let proof =
                analyze_query_equivalence(source, target, QueryEquivalenceBudget::default())?;
            verify_against_truth_table(source, target, &proof)?;
            // Root identity must survive different partner queries and arenas.
            for (index, hash) in [
                (source_index, proof.source_root_hash),
                (target_index, proof.target_root_hash),
            ] {
                if let Some(previous) = canonical_roots.insert(index, hash.clone()) {
                    assert_eq!(previous, hash);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn boolean_laws_have_identical_canonical_roots() -> TestResult {
    let a = term("alpha", SearchField::Title);
    let b = term("alpha", SearchField::Abstract);
    let c = term("beta", SearchField::Title);
    let universe = or(or(a.clone(), b.clone()), c.clone());
    let cases = [
        (and(a.clone(), or(a.clone(), b.clone())), a.clone()),
        (or(a.clone(), and(a.clone(), b.clone())), a.clone()),
        (
            and(a.clone(), or(b.clone(), c.clone())),
            or(and(a.clone(), b.clone()), and(a.clone(), c.clone())),
        ),
        (
            or(a.clone(), and(b.clone(), c.clone())),
            and(or(a.clone(), b.clone()), or(a.clone(), c.clone())),
        ),
        (
            difference(universe.clone(), or(a.clone(), b.clone())),
            and(
                difference(universe.clone(), a.clone()),
                difference(universe.clone(), b.clone()),
            ),
        ),
        (
            difference(universe.clone(), and(a.clone(), b.clone())),
            or(
                difference(universe.clone(), a.clone()),
                difference(universe, b.clone()),
            ),
        ),
        (
            difference(a.clone(), or(b.clone(), c.clone())),
            and(difference(a.clone(), b), difference(a, c)),
        ),
    ];
    for (source, target) in cases {
        let proof = analyze_query_equivalence(&source, &target, QueryEquivalenceBudget::default())?;
        assert_eq!(proof.relation, SemanticRelation::Equivalent);
        verify_against_truth_table(&source, &target, &proof)?;
    }
    Ok(())
}

#[test]
fn title_abstract_union_enforces_domain_constraints_in_both_directions() -> TestResult {
    let title = term("alpha", SearchField::Title);
    let abstract_field = term("alpha", SearchField::Abstract);
    let combined = term("alpha", SearchField::TitleAbstract);
    let proof = analyze_query_equivalence(&title, &combined, QueryEquivalenceBudget::default())?;
    assert_eq!(proof.relation, SemanticRelation::BroadenedSuperset);
    let Some(added) = &proof.added_assignment else {
        return Err("expected abstract-only model assignment".into());
    };
    assert_eq!(added.values, [false, true]);
    assert_eq!(proof.variable_order.len(), 2);
    let reversed = analyze_query_equivalence(&combined, &title, QueryEquivalenceBudget::default())?;
    assert_eq!(reversed.relation, SemanticRelation::NarrowedSubset);
    assert_eq!(
        reversed
            .lost_assignment
            .as_ref()
            .map(|assignment| &assignment.values),
        Some(&added.values)
    );
    let explicit_union = or(title.clone(), abstract_field);
    let proof = analyze_query_equivalence(
        &combined,
        &explicit_union,
        QueryEquivalenceBudget::default(),
    )?;
    assert_eq!(proof.relation, SemanticRelation::Equivalent);
    let impossible = difference(title.clone(), combined);
    let false_expression = difference(title.clone(), title);
    let proof = analyze_query_equivalence(
        &impossible,
        &false_expression,
        QueryEquivalenceBudget::default(),
    )?;
    assert_eq!(proof.relation, SemanticRelation::Equivalent);
    let mut multi_field = term("alpha", SearchField::Title);
    if let QueryExpr::Term { term } = &mut multi_field {
        term.fields = vec![SearchField::Abstract, SearchField::Title];
    }
    let proof = analyze_query_equivalence(
        &multi_field,
        &explicit_union,
        QueryEquivalenceBudget::default(),
    )?;
    assert_eq!(proof.relation, SemanticRelation::Equivalent);
    Ok(())
}

#[test]
fn predicate_hashes_preserve_exact_text_and_field_identity() -> TestResult {
    let reference = term("alpha", SearchField::Title);
    for other in [
        term("Alpha", SearchField::Title),
        term(" alpha", SearchField::Title),
        term("alpha ", SearchField::Title),
        term("beta", SearchField::Title),
        term("alpha", SearchField::Abstract),
        term("é", SearchField::Title),
        term("e\u{301}", SearchField::Title),
    ] {
        let proof =
            analyze_query_equivalence(&reference, &other, QueryEquivalenceBudget::default())?;
        assert_eq!(proof.relation, SemanticRelation::Incomparable);
        assert_ne!(proof.source_root_hash, proof.target_root_hash);
    }
    let unicode = analyze_query_equivalence(
        &term("é", SearchField::Title),
        &term("e\u{301}", SearchField::Title),
        QueryEquivalenceBudget::default(),
    )?;
    assert_eq!(unicode.relation, SemanticRelation::Incomparable);
    let proof =
        analyze_query_equivalence(&reference, &reference, QueryEquivalenceBudget::default())?;
    assert!(proof.source_root_hash.starts_with("blake3:"));
    assert_eq!(
        proof,
        analyze_query_equivalence(&reference, &reference, QueryEquivalenceBudget::default())?
    );
    Ok(())
}

fn generated_expression() -> impl Strategy<Value = QueryExpr> {
    prop_oneof![
        Just(term("alpha", SearchField::Title)),
        Just(term("alpha", SearchField::Abstract)),
        Just(term("alpha", SearchField::TitleAbstract)),
        Just(term("beta", SearchField::Title)),
    ]
    .prop_recursive(4, 48, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(left, right)| and(left, right)),
            (inner.clone(), inner.clone()).prop_map(|(left, right)| or(left, right)),
            (inner.clone(), inner).prop_map(|(left, right)| difference(left, right)),
        ]
    })
}

proptest! {
    #[test]
    fn recursive_queries_match_reference_interpretation(source in generated_expression(), target in generated_expression()) {
        let proof = analyze_query_equivalence(&source, &target, QueryEquivalenceBudget::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        verify_against_truth_table(&source, &target, &proof)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let reversed = analyze_query_equivalence(&target, &source, QueryEquivalenceBudget::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(&proof.source_root_hash, &reversed.target_root_hash);
        prop_assert_eq!(&proof.target_root_hash, &reversed.source_root_hash);
        prop_assert_eq!(proof.lost_assignment.as_ref().map(|assignment| &assignment.values), reversed.added_assignment.as_ref().map(|assignment| &assignment.values));
    }
}

#[test]
fn unsupported_constructs_never_receive_model_proofs() {
    let supported = term("alpha", SearchField::Title);
    let mut cases = Vec::new();
    for field in [
        SearchField::All,
        SearchField::Author,
        SearchField::SubjectHeading,
        SearchField::Custom("title".to_owned()),
    ] {
        cases.push(term("alpha", field));
    }
    for mutate in 0..5 {
        let mut expression = supported.clone();
        if let QueryExpr::Term { term } = &mut expression {
            match mutate {
                0 => term.fields.clear(),
                1 => term.vocabulary = Some("MeSH".to_owned()),
                2 => term.explode = true,
                3 => term.phrase = true,
                _ => term.truncation = true,
            }
        }
        cases.push(expression);
    }
    cases.push(QueryExpr::Proximity {
        left: Box::new(supported.clone()),
        right: Box::new(supported.clone()),
        distance: 2,
        ordered: true,
    });
    for unsupported in cases {
        for query in [
            unsupported.clone(),
            and(
                difference(supported.clone(), supported.clone()),
                unsupported,
            ),
        ] {
            assert!(matches!(
                analyze_query_equivalence(&query, &supported, QueryEquivalenceBudget::default()),
                Err(QueryEquivalenceError::Unsupported { .. })
            ));
        }
    }
}

#[test]
fn invalid_supported_inputs_are_rejected_before_lowering() {
    let valid = term("alpha", SearchField::Title);
    let mut duplicate = valid.clone();
    if let QueryExpr::Term { term } = &mut duplicate {
        term.fields.push(SearchField::Title);
    }
    for invalid in [
        term("", SearchField::Title),
        term("alpha\n", SearchField::Title),
        duplicate,
        QueryExpr::And {
            children: vec![valid.clone()],
        },
        QueryExpr::Or {
            children: Vec::new(),
        },
    ] {
        assert!(matches!(
            analyze_query_equivalence(&invalid, &valid, QueryEquivalenceBudget::default()),
            Err(QueryEquivalenceError::Contract(_))
        ));
    }
}

#[test]
fn every_resource_budget_fails_explicitly_and_limits_are_shared() -> TestResult {
    let simple = term("alpha", SearchField::Title);
    let combined = term("alpha", SearchField::TitleAbstract);
    let default = QueryEquivalenceBudget::default();
    let cases = [
        (
            "input_nodes",
            QueryEquivalenceBudget {
                max_input_nodes: 1,
                ..default
            },
            simple.clone(),
        ),
        (
            "input_text_bytes",
            QueryEquivalenceBudget {
                max_input_text_bytes: 5,
                ..default
            },
            simple.clone(),
        ),
        (
            "variables",
            QueryEquivalenceBudget {
                max_variables: 1,
                ..default
            },
            combined,
        ),
        (
            "bdd_nodes",
            QueryEquivalenceBudget {
                max_bdd_nodes: 2,
                ..default
            },
            simple.clone(),
        ),
        (
            "work_units",
            QueryEquivalenceBudget {
                max_work_units: 1,
                ..default
            },
            simple.clone(),
        ),
        (
            "depth",
            QueryEquivalenceBudget {
                max_depth: 1,
                ..default
            },
            and(simple.clone(), simple.clone()),
        ),
    ];
    for (resource, budget, source) in cases {
        assert!(matches!(
            analyze_query_equivalence(&source, &simple, budget),
            Err(QueryEquivalenceError::BudgetExceeded { resource: found, .. }) if found == resource
        ));
    }
    let proof = analyze_query_equivalence(&simple, &simple, default)?;
    let exact = QueryEquivalenceBudget {
        max_input_nodes: proof.usage.input_nodes,
        max_input_text_bytes: proof.usage.input_text_bytes,
        max_variables: proof.usage.variables,
        max_bdd_nodes: proof.usage.bdd_nodes,
        max_work_units: proof.usage.work_units,
        max_depth: 1,
    };
    assert_eq!(proof, analyze_query_equivalence(&simple, &simple, exact)?);
    let too_little_work = QueryEquivalenceBudget {
        max_work_units: proof.usage.work_units - 1,
        ..exact
    };
    assert!(matches!(
        analyze_query_equivalence(&simple, &simple, too_little_work),
        Err(QueryEquivalenceError::BudgetExceeded {
            resource: "work_units",
            ..
        })
    ));
    Ok(())
}

#[test]
fn deep_and_wide_shapes_are_bounded_before_recursive_processing() {
    let atom = term("alpha", SearchField::Title);
    let mut deep = atom.clone();
    for _ in 0..130 {
        deep = difference(deep, atom.clone());
    }
    assert!(matches!(
        analyze_query_equivalence(&deep, &atom, QueryEquivalenceBudget::default()),
        Err(QueryEquivalenceError::BudgetExceeded {
            resource: "depth",
            ..
        })
    ));
    let wide = QueryExpr::And {
        children: vec![atom.clone(); 100],
    };
    let budget = QueryEquivalenceBudget {
        max_input_nodes: 64,
        ..QueryEquivalenceBudget::default()
    };
    assert!(matches!(
        analyze_query_equivalence(&wide, &atom, budget),
        Err(QueryEquivalenceError::BudgetExceeded {
            resource: "input_nodes",
            ..
        })
    ));
}

#[test]
fn hard_budget_ceilings_cannot_be_disabled() {
    let simple = term("alpha", SearchField::Title);
    let default = QueryEquivalenceBudget::default();
    for invalid in [
        QueryEquivalenceBudget {
            max_input_nodes: 4097,
            ..default
        },
        QueryEquivalenceBudget {
            max_depth: 129,
            ..default
        },
        QueryEquivalenceBudget {
            max_input_text_bytes: 262_145,
            ..default
        },
        QueryEquivalenceBudget {
            max_variables: 129,
            ..default
        },
        QueryEquivalenceBudget {
            max_bdd_nodes: 32_769,
            ..default
        },
        QueryEquivalenceBudget {
            max_work_units: 1_000_001,
            ..default
        },
        QueryEquivalenceBudget {
            max_bdd_nodes: 1,
            ..default
        },
        QueryEquivalenceBudget {
            max_work_units: 0,
            ..default
        },
    ] {
        assert!(matches!(
            analyze_query_equivalence(&simple, &simple, invalid),
            Err(QueryEquivalenceError::InvalidBudget { .. })
        ));
    }
}

fn strategy(query: QueryExpr, dialect: SearchDialect) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "model-example".to_owned(),
        review_id: "review-example".to_owned(),
        source_id: "source-example".to_owned(),
        dialect,
        query,
        limits: SearchLimit::default(),
        translated_from: None,
        notes: Vec::new(),
    }
}

#[test]
fn compiler_model_analysis_keeps_provider_losses_and_review_requirements() -> TestResult {
    let source = strategy(term("alpha", SearchField::Title), SearchDialect::PubMed);
    let target = strategy(source.query.clone(), SearchDialect::Crossref);
    let before = QueryCompiler::compile(&source, target.dialect.clone())?;
    let proof = QueryCompiler::analyze_translation_model(
        &source,
        &target,
        QueryEquivalenceBudget::default(),
    )?;
    assert_eq!(proof.relation, SemanticRelation::Equivalent);
    let after = QueryCompiler::compile(&source, target.dialect)?;
    assert_eq!(before, after);
    assert_eq!(after.fidelity, TranslationFidelity::Degraded);
    assert!(after.review_required);
    assert!(
        after
            .loss_codes
            .iter()
            .any(|code| code == "translation.field.degraded")
    );
    assert!(after.warnings.iter().any(|warning| warning.review_required));
    Ok(())
}

#[test]
fn compiler_rejects_all_strategy_restrictions_even_when_identical() {
    let source = strategy(term("alpha", SearchField::Title), SearchDialect::PubMed);
    let limits = [
        SearchLimit {
            publication_date: Some(DateLimit {
                from_year: Some(2000),
                to_year: None,
            }),
            ..SearchLimit::default()
        },
        SearchLimit {
            languages: vec!["English".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            publication_types: vec!["trial".to_owned()],
            ..SearchLimit::default()
        },
        SearchLimit {
            filters: vec!["candidate-filter".to_owned()],
            ..SearchLimit::default()
        },
    ];
    for limits in limits {
        let mut restricted = source.clone();
        restricted.limits = limits;
        for (left, right) in [
            (&source, &restricted),
            (&restricted, &source),
            (&restricted, &restricted),
        ] {
            assert!(matches!(
                QueryCompiler::analyze_translation_model(
                    left,
                    right,
                    QueryEquivalenceBudget::default()
                ),
                Err(QueryEquivalenceError::Unsupported { .. })
            ));
        }
    }
}

#[test]
fn model_proof_roundtrip_and_structural_checks_preserve_claim_boundary() -> TestResult {
    let proof = analyze_query_equivalence(
        &term("alpha", SearchField::Title),
        &term("alpha", SearchField::TitleAbstract),
        QueryEquivalenceBudget::default(),
    )?;
    let json = serde_json::to_value(&proof)?;
    assert_eq!(
        json.get("model").and_then(serde_json::Value::as_str),
        Some("literal_field_membership_v1")
    );
    let decoded: LiteralFieldModelProof = serde_json::from_value(json)?;
    assert_eq!(decoded, proof);
    decoded.validate()?;
    let mut invalid = proof.clone();
    invalid.variable_order.reverse();
    assert!(invalid.validate().is_err());
    let mut invalid = proof.clone();
    invalid.relation = SemanticRelation::Equivalent;
    assert!(invalid.validate().is_err());
    let mut invalid = proof.clone();
    invalid.source_root_hash = invalid.target_root_hash.clone();
    assert!(invalid.validate().is_err());
    let mut invalid = proof.clone();
    invalid.source_root_hash = "0".repeat(64);
    assert!(invalid.validate().is_err());
    let mut invalid = proof.clone();
    if let Some(assignment) = &mut invalid.added_assignment {
        assignment.values.clear();
    }
    assert!(invalid.validate().is_err());
    let mut invalid = proof;
    invalid.usage.variables += 1;
    assert!(invalid.validate().is_err());
    Ok(())
}
