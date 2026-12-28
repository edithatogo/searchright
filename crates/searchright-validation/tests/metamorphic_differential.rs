//! Metamorphic, witness-evaluation, and tamper-detection tests for declared-model validation.

use std::collections::BTreeMap;
use std::error::Error;

use searchright_contracts::{
    DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, FieldSubsumption,
    LiteralFieldModelProof, LiteralFieldPredicate, LiteralMembershipField, QueryEquivalenceModel,
    QueryEquivalenceUsage, QueryExpr, QueryModelCounterassignment, RealizableDocumentWitness,
    SearchField, SearchTerm, SemanticClassification, SemanticRelation, UnknownClassificationReason,
};
use searchright_validation::ValidationError;
use searchright_validation::witness_check::{
    WitnessVerificationSummary, evaluate_witness_independently, verify_comparison_report,
};

type TestResult = Result<(), Box<dyn Error>>;

const CLAIM_BOUNDARY: &str =
    "Declared model proof only; not proof of live database retrieval equivalence.";
const HASH_A: &str = "blake3:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const HASH_B: &str = "blake3:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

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
            FieldSubsumption {
                narrower: SearchField::Title,
                broader: SearchField::All,
            },
            FieldSubsumption {
                narrower: SearchField::Abstract,
                broader: SearchField::All,
            },
            FieldSubsumption {
                narrower: SearchField::Keyword,
                broader: SearchField::All,
            },
        ],
        vocabulary_expansions,
        truncation_expansions,
        allow_exact_proximity_predicates: true,
    }
}

fn witness(
    title_tokens: &[&str],
    abstract_tokens: &[&str],
    keyword_tokens: &[&str],
    subject_headings: &[&str],
    matched_source: bool,
    matched_target: bool,
) -> RealizableDocumentWitness {
    RealizableDocumentWitness {
        title_tokens: title_tokens.iter().map(|s| (*s).to_owned()).collect(),
        abstract_tokens: abstract_tokens.iter().map(|s| (*s).to_owned()).collect(),
        keyword_tokens: keyword_tokens.iter().map(|s| (*s).to_owned()).collect(),
        subject_headings: subject_headings.iter().map(|s| (*s).to_owned()).collect(),
        matched_source,
        matched_target,
        realizability_verified: true,
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    }
}

fn report_with(
    assumptions: DeclaredSemanticsAssumptions,
    classification: SemanticClassification,
    proof: Option<LiteralFieldModelProof>,
    lost_witness: Option<RealizableDocumentWitness>,
    added_witness: Option<RealizableDocumentWitness>,
) -> DeclaredModelComparisonReport {
    DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions,
        classification,
        proof,
        lost_witness,
        added_witness,
        usage: Some(QueryEquivalenceUsage {
            input_nodes: 4,
            input_text_bytes: 12,
            variables: 2,
            bdd_nodes: 4,
            work_units: 8,
        }),
        claim_boundary: CLAIM_BOUNDARY.to_owned(),
    }
}

fn valid_literal_proof(relation: SemanticRelation) -> LiteralFieldModelProof {
    let variable_order = vec![
        LiteralFieldPredicate {
            text: "alpha".to_owned(),
            field: LiteralMembershipField::Title,
        },
        LiteralFieldPredicate {
            text: "beta".to_owned(),
            field: LiteralMembershipField::Title,
        },
    ];
    let (source_root_hash, target_root_hash) = if relation == SemanticRelation::Equivalent {
        (HASH_A.to_owned(), HASH_A.to_owned())
    } else {
        (HASH_A.to_owned(), HASH_B.to_owned())
    };
    let lost_assignment = matches!(
        relation,
        SemanticRelation::NarrowedSubset | SemanticRelation::Incomparable
    )
    .then(|| QueryModelCounterassignment {
        values: vec![true, false],
        matched_source: true,
        matched_target: false,
    });
    let added_assignment = matches!(
        relation,
        SemanticRelation::BroadenedSuperset | SemanticRelation::Incomparable
    )
    .then(|| QueryModelCounterassignment {
        values: vec![false, true],
        matched_source: false,
        matched_target: true,
    });

    LiteralFieldModelProof {
        model: QueryEquivalenceModel::LiteralFieldMembershipV1,
        relation,
        variable_order,
        source_root_hash,
        target_root_hash,
        lost_assignment,
        added_assignment,
        usage: QueryEquivalenceUsage {
            input_nodes: 4,
            input_text_bytes: 10,
            variables: 2,
            bdd_nodes: 4,
            work_units: 6,
        },
    }
}

#[test]
fn independent_evaluator_satisfies_boolean_laws_and_dialect_semantics() -> TestResult {
    let assumptions = rich_assumptions();
    let expressions = [
        literal_term("alpha", SearchField::Title),
        phrase_term("rare disease", SearchField::TitleAbstract),
        trunc_term("genom", SearchField::Abstract),
        mesh_term("Cardiology", true),
        mesh_term("Cardiology", false),
        prox_expr(
            literal_term("alpha", SearchField::Title),
            literal_term("beta", SearchField::Title),
            1,
            true,
        ),
        literal_term("delta", SearchField::Keyword),
    ];
    let witnesses = [
        witness(&[], &[], &[], &[], false, true),
        witness(&["alpha", "beta"], &[], &[], &[], false, true),
        witness(&["alpha", "sep", "sep", "beta"], &[], &[], &[], false, true),
        witness(
            &["beta", "alpha"],
            &["\"rare disease\""],
            &[],
            &[],
            false,
            true,
        ),
        witness(&[], &["genome"], &["delta"], &["MeSH:Heart"], false, true),
        witness(&[], &["genomic"], &[], &["MeSH:Cardiology"], false, true),
    ];

    for w in &witnesses {
        for a in &expressions {
            let va = evaluate_witness_independently(a, &assumptions, w)?;
            // Idempotence
            assert_eq!(
                evaluate_witness_independently(&and_expr(a.clone(), a.clone()), &assumptions, w)?,
                va
            );
            assert_eq!(
                evaluate_witness_independently(&or_expr(a.clone(), a.clone()), &assumptions, w)?,
                va
            );

            for b in &expressions {
                let vb = evaluate_witness_independently(b, &assumptions, w)?;
                // Commutativity
                assert_eq!(
                    evaluate_witness_independently(
                        &and_expr(a.clone(), b.clone()),
                        &assumptions,
                        w
                    )?,
                    evaluate_witness_independently(
                        &and_expr(b.clone(), a.clone()),
                        &assumptions,
                        w
                    )?
                );
                assert_eq!(
                    evaluate_witness_independently(
                        &or_expr(a.clone(), b.clone()),
                        &assumptions,
                        w
                    )?,
                    evaluate_witness_independently(
                        &or_expr(b.clone(), a.clone()),
                        &assumptions,
                        w
                    )?
                );
                // Absorption
                assert_eq!(
                    evaluate_witness_independently(
                        &and_expr(a.clone(), or_expr(a.clone(), b.clone())),
                        &assumptions,
                        w
                    )?,
                    va
                );
                assert_eq!(
                    evaluate_witness_independently(
                        &or_expr(a.clone(), and_expr(a.clone(), b.clone())),
                        &assumptions,
                        w
                    )?,
                    va
                );
                // Not semantics
                assert_eq!(
                    evaluate_witness_independently(
                        &not_expr(a.clone(), b.clone()),
                        &assumptions,
                        w
                    )?,
                    va && !vb
                );
            }
        }

        // Distributivity on representative triples
        let [a, b, _, c, ..] = &expressions;
        assert_eq!(
            evaluate_witness_independently(
                &and_expr(a.clone(), or_expr(b.clone(), c.clone())),
                &assumptions,
                w
            )?,
            evaluate_witness_independently(
                &or_expr(
                    and_expr(a.clone(), b.clone()),
                    and_expr(a.clone(), c.clone())
                ),
                &assumptions,
                w
            )?
        );

        // Field subsumption: TitleAbstract == Title OR Abstract
        assert_eq!(
            evaluate_witness_independently(
                &literal_term("alpha", SearchField::TitleAbstract),
                &assumptions,
                w
            )?,
            evaluate_witness_independently(
                &or_expr(
                    literal_term("alpha", SearchField::Title),
                    literal_term("alpha", SearchField::Abstract)
                ),
                &assumptions,
                w
            )?
        );
    }

    // Proximity ordered vs unordered and exact distance boundary checks
    let prox_ordered = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Title),
        1,
        true,
    );
    let prox_unordered = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Title),
        1,
        false,
    );
    assert!(evaluate_witness_independently(
        &prox_ordered,
        &assumptions,
        &witness(&["alpha", "sep", "beta"], &[], &[], &[], false, true)
    )?);
    assert!(!evaluate_witness_independently(
        &prox_ordered,
        &assumptions,
        &witness(&["alpha", "sep", "sep", "beta"], &[], &[], &[], false, true)
    )?);
    assert!(!evaluate_witness_independently(
        &prox_ordered,
        &assumptions,
        &witness(&["beta", "alpha"], &[], &[], &[], false, true)
    )?);
    assert!(evaluate_witness_independently(
        &prox_unordered,
        &assumptions,
        &witness(&["beta", "sep", "alpha"], &[], &[], &[], false, true)
    )?);

    Ok(())
}

#[test]
fn verify_comparison_report_accepts_all_consistent_classifications_and_yaml_roundtrip() -> TestResult
{
    let assumptions = rich_assumptions();
    let a = literal_term("alpha", SearchField::Title);
    let b = literal_term("beta", SearchField::Title);

    let eq_report = report_with(
        assumptions.clone(),
        SemanticClassification::Equivalent,
        Some(valid_literal_proof(SemanticRelation::Equivalent)),
        None,
        None,
    );
    assert_eq!(
        verify_comparison_report(&a, &a, &eq_report)?,
        WitnessVerificationSummary {
            valid: true,
            lost_witness_checked: false,
            added_witness_checked: false,
            classification_consistent: true,
        }
    );

    let broad_target = or_expr(a.clone(), b.clone());
    let broad_report = report_with(
        assumptions.clone(),
        SemanticClassification::BroadenedSuperset,
        Some(valid_literal_proof(SemanticRelation::BroadenedSuperset)),
        None,
        Some(witness(&["beta"], &[], &[], &[], false, true)),
    );
    assert_eq!(
        verify_comparison_report(&a, &broad_target, &broad_report)?,
        WitnessVerificationSummary {
            valid: true,
            lost_witness_checked: false,
            added_witness_checked: true,
            classification_consistent: true,
        }
    );

    let narrow_report = report_with(
        assumptions.clone(),
        SemanticClassification::NarrowedSubset,
        Some(valid_literal_proof(SemanticRelation::NarrowedSubset)),
        Some(witness(&["beta"], &[], &[], &[], true, false)),
        None,
    );
    assert_eq!(
        verify_comparison_report(&broad_target, &a, &narrow_report)?,
        WitnessVerificationSummary {
            valid: true,
            lost_witness_checked: true,
            added_witness_checked: false,
            classification_consistent: true,
        }
    );

    let inc_report = report_with(
        assumptions.clone(),
        SemanticClassification::Incomparable,
        Some(valid_literal_proof(SemanticRelation::Incomparable)),
        Some(witness(&["alpha"], &[], &[], &[], true, false)),
        Some(witness(&["beta"], &[], &[], &[], false, true)),
    );
    let inc_summary = verify_comparison_report(&a, &b, &inc_report)?;
    assert_eq!(
        inc_summary,
        WitnessVerificationSummary {
            valid: true,
            lost_witness_checked: true,
            added_witness_checked: true,
            classification_consistent: true,
        }
    );

    let unknown_report = report_with(
        assumptions,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedFieldScope,
            detail: "Author field has no declared primitive mapping.".to_owned(),
        },
        None,
        None,
        None,
    );
    let unknown_summary = verify_comparison_report(
        &literal_term("Smith", SearchField::Author),
        &a,
        &unknown_report,
    )?;
    assert!(unknown_summary.valid && unknown_summary.classification_consistent);

    let yaml = noyalib::to_string(&inc_report)?;
    let decoded_report: DeclaredModelComparisonReport = noyalib::from_str(&yaml)?;
    assert_eq!(decoded_report, inc_report);
    assert_eq!(
        verify_comparison_report(&a, &b, &decoded_report)?,
        inc_summary
    );

    let summary_yaml = noyalib::to_string(&inc_summary)?;
    let decoded_summary: WitnessVerificationSummary = noyalib::from_str(&summary_yaml)?;
    assert_eq!(decoded_summary, inc_summary);

    Ok(())
}

#[test]
fn tampered_witness_proof_and_classification_are_rejected() -> TestResult {
    let assumptions = rich_assumptions();
    let a = literal_term("alpha", SearchField::Title);
    let b = literal_term("beta", SearchField::Title);
    let conj = and_expr(a.clone(), b.clone());
    let disj = or_expr(a.clone(), b.clone());

    let broad = report_with(
        assumptions.clone(),
        SemanticClassification::BroadenedSuperset,
        Some(valid_literal_proof(SemanticRelation::BroadenedSuperset)),
        None,
        Some(witness(&["beta"], &[], &[], &[], false, true)),
    );

    // 1. Tampered token in added_witness (matches neither source nor target)
    let mut flipped_token = broad.clone();
    if let Some(w) = flipped_token.added_witness.as_mut() {
        w.title_tokens = vec!["gamma".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&a, &disj, &flipped_token),
        Err(ValidationError::Invariant(_))
    ));

    // 2. Added token making added_witness match source too
    let mut matches_source_too = broad.clone();
    if let Some(w) = matches_source_too.added_witness.as_mut() {
        w.title_tokens = vec!["alpha".to_owned(), "beta".to_owned()];
    }
    assert!(matches!(
        verify_comparison_report(&a, &disj, &matches_source_too),
        Err(ValidationError::Invariant(_))
    ));

    // 3. Flipped matched_source flag fails contract validation
    let mut flipped_flag = broad.clone();
    if let Some(w) = flipped_flag.added_witness.as_mut() {
        w.matched_source = true;
    }
    assert!(matches!(
        verify_comparison_report(&a, &disj, &flipped_flag),
        Err(ValidationError::Contract(_))
    ));

    // 4. Unverified realizability_verified flag fails contract validation
    let mut unverified_witness = broad.clone();
    if let Some(w) = unverified_witness.added_witness.as_mut() {
        w.realizability_verified = false;
    }
    assert!(matches!(
        verify_comparison_report(&a, &disj, &unverified_witness),
        Err(ValidationError::Contract(_))
    ));

    // 5. Mismatched classification vs attached witness
    let mut wrong_class = broad;
    wrong_class.classification = SemanticClassification::Equivalent;
    assert!(matches!(
        verify_comparison_report(&a, &disj, &wrong_class),
        Err(ValidationError::Contract(_))
    ));

    // 6. Tampered token in lost_witness (NarrowedSubset)
    let flipped_lost = report_with(
        assumptions.clone(),
        SemanticClassification::NarrowedSubset,
        None,
        Some(witness(&["delta"], &[], &[], &[], true, false)),
        None,
    );
    assert!(matches!(
        verify_comparison_report(&disj, &a, &flipped_lost),
        Err(ValidationError::Invariant(_))
    ));

    // 7a. Structurally valid literal-field proof with mismatched relation on Equivalent report
    let wrong_valid_proof = report_with(
        assumptions.clone(),
        SemanticClassification::Equivalent,
        Some(valid_literal_proof(SemanticRelation::BroadenedSuperset)),
        None,
        None,
    );
    assert!(matches!(
        verify_comparison_report(&a, &a, &wrong_valid_proof),
        Err(ValidationError::Invariant(_))
    ));

    // 7b. Structurally corrupted literal-field proof fails contract validation
    let mut corrupt_proof_inner = valid_literal_proof(SemanticRelation::Equivalent);
    corrupt_proof_inner.relation = SemanticRelation::BroadenedSuperset;
    let corrupt_proof = report_with(
        assumptions.clone(),
        SemanticClassification::Equivalent,
        Some(corrupt_proof_inner),
        None,
        None,
    );
    assert!(matches!(
        verify_comparison_report(&a, &a, &corrupt_proof),
        Err(ValidationError::Contract(_))
    ));

    // 8. Unknown report with attached witness fails contract validation
    let unknown_with_witness = report_with(
        assumptions.clone(),
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnmappedFieldScope,
            detail: "Unmapped field.".to_owned(),
        },
        None,
        Some(witness(&["alpha"], &[], &[], &[], true, false)),
        None,
    );
    assert!(matches!(
        verify_comparison_report(
            &literal_term("alpha", SearchField::Author),
            &a,
            &unknown_with_witness
        ),
        Err(ValidationError::Contract(_))
    ));

    // 9. Proximity separator tampering: removing separators makes added_witness match proximity source too
    let prox = prox_expr(a, b, 1, true);
    let prox_report_valid = report_with(
        assumptions.clone(),
        SemanticClassification::BroadenedSuperset,
        None,
        None,
        Some(witness(
            &["alpha", "sep", "sep", "beta"],
            &[],
            &[],
            &[],
            false,
            true,
        )),
    );
    assert!(verify_comparison_report(&prox, &conj, &prox_report_valid)?.valid);

    let stripped_prox = report_with(
        assumptions,
        SemanticClassification::BroadenedSuperset,
        None,
        None,
        Some(witness(&["alpha", "beta"], &[], &[], &[], false, true)),
    );
    assert!(matches!(
        verify_comparison_report(&prox, &conj, &stripped_prox),
        Err(ValidationError::Invariant(_))
    ));

    Ok(())
}

#[test]
fn independent_evaluator_fails_closed_on_invalid_constructs_and_inputs() -> TestResult {
    let mut assumptions = rich_assumptions();
    let sample_witness = witness(&["alpha", "beta"], &[], &[], &[], false, true);

    // Truncation combined with controlled-vocabulary explosion
    let trunc_vocab = QueryExpr::Term {
        term: SearchTerm {
            text: "Cardio".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode: true,
            phrase: false,
            truncation: true,
        },
    };
    assert!(matches!(
        evaluate_witness_independently(&trunc_vocab, &assumptions, &sample_witness),
        Err(ValidationError::Invariant(_))
    ));

    // Unmapped field / vocabulary / truncation
    assert!(matches!(
        evaluate_witness_independently(
            &literal_term("Smith", SearchField::Author),
            &assumptions,
            &sample_witness
        ),
        Err(ValidationError::Invariant(_))
    ));
    assert!(matches!(
        evaluate_witness_independently(
            &mesh_term("UnmappedHeading", true),
            &assumptions,
            &sample_witness
        ),
        Err(ValidationError::Invariant(_))
    ));
    assert!(matches!(
        evaluate_witness_independently(
            &trunc_term("unmapped", SearchField::Title),
            &assumptions,
            &sample_witness
        ),
        Err(ValidationError::Invariant(_))
    ));

    // Proximity disabled by assumptions
    assumptions.allow_exact_proximity_predicates = false;
    let prox = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Title),
        1,
        true,
    );
    assert!(matches!(
        evaluate_witness_independently(&prox, &assumptions, &sample_witness),
        Err(ValidationError::Invariant(_))
    ));

    // Proximity with cross-field operands or TitleAbstract fails closed
    assumptions.allow_exact_proximity_predicates = true;
    let cross_field_prox = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Abstract),
        1,
        true,
    );
    assert!(matches!(
        evaluate_witness_independently(&cross_field_prox, &assumptions, &sample_witness),
        Err(ValidationError::Invariant(_))
    ));
    let non_primitive_prox = prox_expr(
        literal_term("alpha", SearchField::TitleAbstract),
        literal_term("beta", SearchField::TitleAbstract),
        1,
        true,
    );
    assert!(matches!(
        evaluate_witness_independently(&non_primitive_prox, &assumptions, &sample_witness),
        Err(ValidationError::Invariant(_))
    ));

    // Malformed witness tokens and invalid AST fail closed as Contract errors
    let blank_token_witness = witness(&["  "], &[], &[], &[], false, true);
    assert!(matches!(
        evaluate_witness_independently(
            &literal_term("alpha", SearchField::Title),
            &assumptions,
            &blank_token_witness
        ),
        Err(ValidationError::Contract(_))
    ));

    let zero_dist_prox = prox_expr(
        literal_term("alpha", SearchField::Title),
        literal_term("beta", SearchField::Title),
        0,
        true,
    );
    assert!(matches!(
        evaluate_witness_independently(&zero_dist_prox, &assumptions, &sample_witness),
        Err(ValidationError::Contract(_))
    ));

    Ok(())
}
