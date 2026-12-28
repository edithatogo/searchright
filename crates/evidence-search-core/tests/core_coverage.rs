//! Integration coverage tests for evidence-search-core.

use std::{
    collections::{BTreeMap, VecDeque},
    net::{IpAddr, Ipv6Addr},
    time::Duration,
};

use async_trait::async_trait;
use evidence_search_contracts::{
    Actor, AuditEvent, AuditEventDraft, BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord,
    COMPILED_STRATEGY_SCHEMA_VERSION, CompiledStrategy, DateLimit, DeclaredSemanticsAssumptions,
    ExecutionPolicy, FieldSubsumption, NativeNormalisationState, PROVIDER_PAGE_SCHEMA_VERSION,
    ProviderCapability, ProviderManifest, ProviderPage, ProviderSupportLevel, QueryExpr,
    RealizableDocumentWitness, RecordIdentifiers, RecordKind, SEARCH_STRATEGY_SCHEMA_VERSION,
    SearchDialect, SearchField, SearchLimit, SearchRequest, SearchStrategy, SearchTerm,
    SemanticClassification, TranslationFidelity, UnknownClassificationReason,
};
use evidence_search_core::{
    AuditError, AuditLedger, CachedProviderPage, MemoryPageCache, PageCache, PageExecutionContext,
    ProviderError, ProviderMode, ProviderRegistry, QueryCompiler, QueryEquivalenceBudget,
    QueryEquivalenceError, RecoveryReservation, SearchProvider, analyze_declared_query_model,
    analyze_query_equivalence, canonical_blake3_hex, canonical_json_blake3_hex,
    evaluate_expr_on_witness, parse_native_semantic_strategy, parse_native_strategy,
    validate_resolved_endpoint_addresses, verify_event_integrity, verify_source_receipt_inputs,
};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn simple_term(text: &str, fields: Vec<SearchField>) -> SearchTerm {
    SearchTerm {
        text: text.to_owned(),
        fields,
        vocabulary: None,
        explode: false,
        phrase: false,
        truncation: false,
    }
}

fn term_expr(text: &str, field: SearchField) -> QueryExpr {
    QueryExpr::Term {
        term: simple_term(text, vec![field]),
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

fn not_expr(include: QueryExpr, exclude: QueryExpr) -> QueryExpr {
    QueryExpr::Not {
        include: Box::new(include),
        exclude: Box::new(exclude),
    }
}

fn strategy(dialect: SearchDialect, query: QueryExpr, limits: SearchLimit) -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "strat-cov".to_owned(),
        review_id: "rev-cov".to_owned(),
        source_id: "src-cov".to_owned(),
        dialect,
        query,
        limits,
        translated_from: None,
        notes: Vec::new(),
    }
}

fn event_with_prev(
    event_id: &str,
    review_id: &str,
    occurred_at: &str,
    previous_hash: &str,
) -> Result<AuditEvent, Box<dyn std::error::Error>> {
    let draft = AuditEventDraft {
        schema_version: "org.searchright.audit-event.v1".to_owned(),
        event_id: event_id.to_owned(),
        review_id: review_id.to_owned(),
        event_type: "coverage.check".to_owned(),
        occurred_at: occurred_at.to_owned(),
        actor: Actor {
            actor_id: "tester".to_owned(),
            actor_type: "human".to_owned(),
            provenance: None,
        },
        payload: json!({"step": 1}),
    };
    let mut value = serde_json::to_value(&draft)?;
    if let serde_json::Value::Object(map) = &mut value {
        map.insert(
            "previous_hash".to_owned(),
            serde_json::Value::String(previous_hash.to_owned()),
        );
    }
    let event_hash = canonical_json_blake3_hex(&value)?;
    Ok(AuditEvent {
        schema_version: draft.schema_version,
        event_id: draft.event_id,
        review_id: draft.review_id,
        event_type: draft.event_type,
        occurred_at: draft.occurred_at,
        actor: draft.actor,
        payload: draft.payload,
        previous_hash: previous_hash.to_owned(),
        event_hash,
    })
}

#[test]
fn audit_ledger_error_paths_and_hashes() -> TestResult {
    assert_eq!(canonical_blake3_hex(b"").len(), 64);

    let mut bad_time_event = event_with_prev("e-1", "r-1", "not-rfc3339", "GENESIS")?;
    assert!(matches!(
        verify_event_integrity(&bad_time_event),
        Err(AuditError::InvalidTimestamp(_))
    ));
    let ledger_bad_time = AuditLedger::from_events(vec![bad_time_event.clone()]);
    assert!(matches!(
        ledger_bad_time.verify(),
        Err(AuditError::InvalidTimestamp(_))
    ));

    bad_time_event.occurred_at = "2026-08-05T00:00:00Z".to_owned();
    bad_time_event.event_hash = "bad-hash".to_owned();
    assert!(matches!(
        verify_event_integrity(&bad_time_event),
        Err(AuditError::InvalidHash {
            field: "event_hash"
        })
    ));

    let e0 = event_with_prev("e-1", "r-1", "2026-08-05T00:00:00Z", "GENESIS")?;
    let e_dup = event_with_prev("e-1", "r-1", "2026-08-05T00:01:00Z", &e0.event_hash)?;
    assert!(matches!(
        AuditLedger::from_events(vec![e0.clone(), e_dup]).verify(),
        Err(AuditError::DuplicateEventId(id)) if id == "e-1"
    ));

    let e_rev = event_with_prev("e-2", "r-2", "2026-08-05T00:01:00Z", &e0.event_hash)?;
    assert!(matches!(
        AuditLedger::from_events(vec![e0.clone(), e_rev]).verify(),
        Err(AuditError::ReviewMismatch { .. })
    ));

    let wrong_prev = "a".repeat(64);
    let prev_mismatch = event_with_prev("e-2", "r-1", "2026-08-05T00:01:00Z", &wrong_prev)?;
    assert!(matches!(
        AuditLedger::from_events(vec![e0, prev_mismatch]).verify(),
        Err(AuditError::PreviousHashMismatch { index: 1 })
    ));

    Ok(())
}

#[test]
fn compiler_covers_fidelity_fields_vocabularies_and_pubmed_dates() -> TestResult {
    let mesh_exploded = QueryExpr::Term {
        term: SearchTerm {
            text: "Asthma".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode: true,
            phrase: false,
            truncation: false,
        },
    };
    let emtree_exploded = QueryExpr::Term {
        term: SearchTerm {
            text: "Asthma".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("Emtree".to_owned()),
            explode: true,
            phrase: false,
            truncation: false,
        },
    };

    // Vocabulary mismatch without loss marker produces Approximate fidelity
    let approx = QueryCompiler::compile(
        &strategy(
            SearchDialect::Embase,
            mesh_exploded.clone(),
            SearchLimit::default(),
        ),
        SearchDialect::Embase,
    )?;
    assert_eq!(approx.fidelity, TranslationFidelity::Approximate);
    assert!(approx.review_required);

    let ovid_exp = QueryCompiler::compile(
        &strategy(
            SearchDialect::OvidMedline,
            mesh_exploded.clone(),
            SearchLimit::default(),
        ),
        SearchDialect::OvidMedline,
    )?;
    assert_eq!(ovid_exp.query, "exp Asthma/");

    let psyc_exp = QueryCompiler::compile(
        &strategy(
            SearchDialect::PsycInfoOvid,
            mesh_exploded,
            SearchLimit::default(),
        ),
        SearchDialect::PsycInfoOvid,
    )?;
    assert_eq!(psyc_exp.query, "exp Asthma/");
    assert!(
        psyc_exp
            .warnings
            .iter()
            .any(|w| w.code == "translation.controlled_vocabulary.system_mismatch")
    );

    let embase_exp = QueryCompiler::compile(
        &strategy(
            SearchDialect::Embase,
            emtree_exploded,
            SearchLimit::default(),
        ),
        SearchDialect::Embase,
    )?;
    assert_eq!(embase_exp.query, "'Asthma'/exp");

    // Identifier and Journal field paths across dialects
    let id_term = term_expr("12345", SearchField::Identifier);
    let jn_term = term_expr("Lancet", SearchField::Journal);

    assert_eq!(
        QueryCompiler::compile(
            &strategy(
                SearchDialect::PubMed,
                id_term.clone(),
                SearchLimit::default()
            ),
            SearchDialect::PubMed
        )?
        .query,
        "12345[AID]"
    );
    assert_eq!(
        QueryCompiler::compile(
            &strategy(
                SearchDialect::OvidMedline,
                id_term.clone(),
                SearchLimit::default()
            ),
            SearchDialect::OvidMedline
        )?
        .query,
        "12345.ui."
    );
    assert_eq!(
        QueryCompiler::compile(
            &strategy(
                SearchDialect::Embase,
                id_term.clone(),
                SearchLimit::default()
            ),
            SearchDialect::Embase
        )?
        .query,
        "12345:dn"
    );
    assert_eq!(
        QueryCompiler::compile(
            &strategy(
                SearchDialect::Embase,
                jn_term.clone(),
                SearchLimit::default()
            ),
            SearchDialect::Embase
        )?
        .query,
        "Lancet:jt"
    );
    assert_eq!(
        QueryCompiler::compile(
            &strategy(
                SearchDialect::EuropePmc,
                id_term.clone(),
                SearchLimit::default()
            ),
            SearchDialect::EuropePmc
        )?
        .query,
        "EXT_ID:12345"
    );
    assert_eq!(
        QueryCompiler::compile(
            &strategy(SearchDialect::CinahlEbsco, jn_term, SearchLimit::default()),
            SearchDialect::CinahlEbsco
        )?
        .query,
        "JN Lancet"
    );
    assert!(
        QueryCompiler::compile(
            &strategy(SearchDialect::Scopus, id_term, SearchLimit::default()),
            SearchDialect::Scopus
        )?
        .review_required
    );

    // PubMed publication date limits (both bounds, lower only, upper only)
    for date in [
        DateLimit {
            from_year: Some(2020),
            to_year: Some(2025),
        },
        DateLimit {
            from_year: Some(2020),
            to_year: None,
        },
        DateLimit {
            from_year: None,
            to_year: Some(2025),
        },
    ] {
        let compiled = QueryCompiler::compile(
            &strategy(
                SearchDialect::PubMed,
                term_expr("asthma", SearchField::Title),
                SearchLimit {
                    publication_date: Some(date),
                    rationale: vec!["window".to_owned()],
                    ..SearchLimit::default()
                },
            ),
            SearchDialect::PubMed,
        )?;
        assert!(compiled.query.contains("[Date - Publication]"));
    }

    Ok(())
}

#[test]
fn equivalence_and_bdd_budget_sweep_and_not_limits() -> TestResult {
    let a = term_expr("alpha", SearchField::Title);
    let b = term_expr("beta", SearchField::Abstract);
    let c = term_expr("gamma", SearchField::Title);
    let d = term_expr("delta", SearchField::Abstract);

    let tight_not = QueryEquivalenceBudget {
        max_input_nodes: 2,
        ..QueryEquivalenceBudget::default()
    };
    assert!(matches!(
        analyze_query_equivalence(&not_expr(a.clone(), b.clone()), &a, tight_not),
        Err(QueryEquivalenceError::BudgetExceeded {
            resource: "input_nodes",
            ..
        })
    ));

    let src = QueryExpr::And {
        children: vec![a, b],
    };
    let tgt = not_expr(c, d);
    let mut saw_budget_exceeded = false;
    let mut saw_ok = false;
    for units in 1..=250 {
        let budget = QueryEquivalenceBudget {
            max_work_units: units,
            ..QueryEquivalenceBudget::default()
        };
        if analyze_query_equivalence(&src, &tgt, budget).is_err() {
            saw_budget_exceeded = true;
        } else {
            saw_ok = true;
            break;
        }
    }
    assert!(saw_budget_exceeded && saw_ok);
    Ok(())
}

#[test]
fn dialect_model_budget_sweeps_witness_validation_and_proximity() -> TestResult {
    let a = term_expr("alpha", SearchField::Title);
    let b = term_expr("beta", SearchField::Title);
    let p = term_expr("pear", SearchField::Title);
    let q = term_expr("quince", SearchField::Title);
    let miss = term_expr("zz", SearchField::Title);

    let prox_assumptions = DeclaredSemanticsAssumptions {
        allow_exact_proximity_predicates: true,
        ..DeclaredSemanticsAssumptions::default()
    };
    let default_budget = QueryEquivalenceBudget::default();

    // Sweep work_units across declared model steps (lowering, domain BDD, apply, witness)
    let src_sweep = QueryExpr::And {
        children: vec![prox_expr(a.clone(), b.clone(), 2, true), a.clone()],
    };
    let tgt_sweep = QueryExpr::Or {
        children: vec![prox_expr(b.clone(), a.clone(), 3, false), b.clone()],
    };
    let mut saw_unknown_budget = false;
    let mut saw_classified = false;
    for units in 1..=300 {
        let budget = QueryEquivalenceBudget {
            max_work_units: units,
            ..default_budget
        };
        let report =
            analyze_declared_query_model(&src_sweep, &tgt_sweep, &prox_assumptions, budget);
        if matches!(
            report.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::BudgetExceeded,
                ..
            }
        ) {
            saw_unknown_budget = true;
        } else {
            assert!(!matches!(
                report.classification,
                SemanticClassification::Unknown { .. }
            ));
            saw_classified = true;
            break;
        }
    }
    assert!(saw_unknown_budget && saw_classified);

    // Tight input_nodes for And, Not, Proximity
    for expr in [
        QueryExpr::And {
            children: vec![a.clone(), b.clone()],
        },
        not_expr(a.clone(), b.clone()),
        prox_expr(a.clone(), b.clone(), 1, false),
    ] {
        let report = analyze_declared_query_model(
            &expr,
            &a,
            &prox_assumptions,
            QueryEquivalenceBudget {
                max_input_nodes: 2,
                ..default_budget
            },
        );
        assert!(matches!(
            report.classification,
            SemanticClassification::Unknown {
                reason: UnknownClassificationReason::BudgetExceeded,
                ..
            }
        ));
    }

    // Self-proximity axiom (unordered => ordered) and non-zero self-proximity gap witness
    let self_rel = analyze_declared_query_model(
        &prox_expr(a.clone(), a.clone(), 2, false),
        &prox_expr(a.clone(), a.clone(), 3, true),
        &prox_assumptions,
        default_budget,
    );
    assert_eq!(
        self_rel.classification,
        SemanticClassification::BroadenedSuperset
    );

    let self_gap = analyze_declared_query_model(
        &not_expr(
            prox_expr(a.clone(), a.clone(), 3, true),
            prox_expr(a.clone(), a.clone(), 1, true),
        ),
        &miss,
        &prox_assumptions,
        default_budget,
    );
    assert_eq!(
        self_gap.classification,
        SemanticClassification::Incomparable
    );
    if let Some(witness) = &self_gap.lost_witness {
        assert!(evaluate_expr_on_witness(
            &not_expr(
                prox_expr(a.clone(), a.clone(), 3, true),
                prox_expr(a.clone(), a, 1, true)
            ),
            &prox_assumptions,
            witness
        )?);
    }

    // Ordered p->q + unordered p<->q in witness, plus forced q->p when p->q is blocked
    let pq_both = analyze_declared_query_model(
        &QueryExpr::And {
            children: vec![
                prox_expr(p.clone(), q.clone(), 2, true),
                prox_expr(p.clone(), q.clone(), 3, false),
            ],
        },
        &miss,
        &prox_assumptions,
        default_budget,
    );
    assert_eq!(pq_both.classification, SemanticClassification::Incomparable);

    let qp_forced = analyze_declared_query_model(
        &QueryExpr::And {
            children: vec![
                not_expr(
                    prox_expr(q.clone(), p.clone(), 3, true),
                    prox_expr(q.clone(), p.clone(), 1, true),
                ),
                prox_expr(p.clone(), q.clone(), 4, false),
            ],
        },
        &miss,
        &prox_assumptions,
        default_budget,
    );
    assert_eq!(
        qp_forced.classification,
        SemanticClassification::Incomparable
    );

    let unord_falls_back_to_qp = analyze_declared_query_model(
        &not_expr(
            prox_expr(p.clone(), q.clone(), 2, false),
            prox_expr(p, q, 2, true),
        ),
        &miss,
        &prox_assumptions,
        default_budget,
    );
    assert_eq!(
        unord_falls_back_to_qp.classification,
        SemanticClassification::Incomparable
    );

    // Truncation + SubjectHeading without vocabulary, and truncation + vocabulary rejection
    let mut trunc_assumptions = DeclaredSemanticsAssumptions::default();
    trunc_assumptions
        .truncation_expansions
        .insert("neoplasm".to_owned(), vec!["Neoplasms".to_owned()]);
    let trunc_heading = QueryExpr::Term {
        term: SearchTerm {
            text: "neoplasm".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: true,
        },
    };
    let exact_heading = QueryExpr::Term {
        term: SearchTerm {
            text: "Neoplasms".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: None,
            explode: false,
            phrase: false,
            truncation: false,
        },
    };
    let heading_eq = analyze_declared_query_model(
        &trunc_heading,
        &exact_heading,
        &trunc_assumptions,
        default_budget,
    );
    assert_eq!(
        heading_eq.classification,
        SemanticClassification::Equivalent
    );

    let bad_combo = QueryExpr::Term {
        term: SearchTerm {
            text: "neoplasm".to_owned(),
            fields: vec![SearchField::SubjectHeading],
            vocabulary: Some("MeSH".to_owned()),
            explode: false,
            phrase: false,
            truncation: true,
        },
    };
    assert!(matches!(
        analyze_declared_query_model(
            &bad_combo,
            &exact_heading,
            &trunc_assumptions,
            default_budget
        )
        .classification,
        SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnsupportedConstruct,
            ..
        }
    ));

    // Title subsuming Keyword breaks LiteralFieldMembershipV1
    let mut title_kw = DeclaredSemanticsAssumptions::default();
    title_kw.field_subsumptions.push(FieldSubsumption {
        narrower: SearchField::Keyword,
        broader: SearchField::Title,
    });
    let lit_broken = analyze_declared_query_model(&b, &b, &title_kw, default_budget);
    assert_eq!(
        lit_broken.classification,
        SemanticClassification::Equivalent
    );
    assert!(lit_broken.proof.is_none());

    // evaluate_expr_on_witness validation and error cases
    let base_witness = RealizableDocumentWitness {
        title_tokens: vec!["alpha".to_owned()],
        abstract_tokens: Vec::new(),
        keyword_tokens: Vec::new(),
        subject_headings: Vec::new(),
        matched_source: true,
        matched_target: false,
        realizability_verified: true,
        claim_boundary: "Declared model only.".to_owned(),
    };

    let mut too_many = base_witness.clone();
    too_many.title_tokens = (0..129).map(|i| format!("t{i}")).collect();
    assert!(evaluate_expr_on_witness(&b, &prox_assumptions, &too_many).is_err());

    let mut empty_tok = base_witness.clone();
    empty_tok.title_tokens = vec!["  ".to_owned()];
    assert!(evaluate_expr_on_witness(&b, &prox_assumptions, &empty_tok).is_err());

    let mut ctrl_tok = base_witness.clone();
    ctrl_tok.title_tokens = vec!["a\nb".to_owned()];
    assert!(evaluate_expr_on_witness(&b, &prox_assumptions, &ctrl_tok).is_err());

    assert!(
        evaluate_expr_on_witness(
            &QueryExpr::And {
                children: vec![b.clone()]
            },
            &prox_assumptions,
            &base_witness
        )
        .is_err()
    );
    assert!(
        evaluate_expr_on_witness(
            &prox_expr(b.clone(), b, 0, false),
            &prox_assumptions,
            &base_witness
        )
        .is_err()
    );
    assert!(
        evaluate_expr_on_witness(
            &QueryExpr::Term {
                term: simple_term("alpha", Vec::new())
            },
            &prox_assumptions,
            &base_witness
        )
        .is_err()
    );
    assert!(
        evaluate_expr_on_witness(
            &QueryExpr::Term {
                term: SearchTerm {
                    text: "unmapped".to_owned(),
                    fields: vec![SearchField::Title],
                    vocabulary: None,
                    explode: false,
                    phrase: false,
                    truncation: true,
                }
            },
            &prox_assumptions,
            &base_witness
        )
        .is_err()
    );
    assert!(evaluate_expr_on_witness(&bad_combo, &prox_assumptions, &base_witness).is_err());

    Ok(())
}

#[test]
fn native_parser_dialects_edge_cases_and_errors() -> TestResult {
    // Comments, blank lines, and empty numbered line => Partial
    let partial = parse_native_strategy(
        "s-partial",
        SearchDialect::OvidMedline,
        "// lead comment\n# hash note\n1. \n\n2. alpha.ti.",
    );
    assert_eq!(
        partial.normalisation_state,
        NativeNormalisationState::Partial
    );

    // Unsupported-syntax dialects
    for dialect in [
        SearchDialect::Crossref,
        SearchDialect::OpenAlex,
        SearchDialect::ClinicalTrialsGov,
        SearchDialect::Custom("vendor".to_owned()),
    ] {
        let parsed = parse_native_strategy("s-other", dialect, "alpha");
        assert_eq!(
            parsed.normalisation_state,
            NativeNormalisationState::RawOnly
        );
    }

    // Ovid fields, headings, Not-group field application, and limits
    let ovid_ok = parse_native_semantic_strategy(
        "s-ovid",
        &SearchDialect::OvidMedline,
        "1. Neoplasms/\n2. (alpha NOT beta).ti.\n3. gamma.au. AND delta.jn.",
    )
    .map_err(|e| format!("ovid failed: {e}"))?;
    assert_eq!(ovid_ok.strategy_id, "s-ovid");

    let psyc_ok =
        parse_native_semantic_strategy("s-psyc", &SearchDialect::PsycInfoOvid, "exp Depression/")
            .map_err(|e| format!("psyc failed: {e}"))?;
    assert_eq!(psyc_ok.strategy_id, "s-psyc");

    // Embase unexploded /de, group suffix :ti,ab, single-quoted term, and extra fields
    let embase_ok = parse_native_semantic_strategy(
        "s-embase",
        &SearchDialect::Embase,
        "#1 'neoplasm'/de\n#2 ('aspirin' AND beta):ti,ab\n#3 gamma:au AND delta:jt AND epsilon:all",
    )
    .map_err(|e| format!("embase failed: {e}"))?;
    assert_eq!(embase_ok.strategy_id, "s-embase");

    // Scopus and WoS and CINAHL prefixed fields
    let scopus_ok = parse_native_semantic_strategy(
        "s-scopus",
        &SearchDialect::Scopus,
        "ABS(alpha) AND AUTH(beta) AND SRCTITLE(gamma)",
    )
    .map_err(|e| format!("scopus failed: {e}"))?;
    assert_eq!(scopus_ok.strategy_id, "s-scopus");

    let wos_ok = parse_native_semantic_strategy(
        "s-wos",
        &SearchDialect::WebOfScience,
        "AU=(beta) AND SO=(gamma)",
    )
    .map_err(|e| format!("wos failed: {e}"))?;
    assert_eq!(wos_ok.strategy_id, "s-wos");

    let cinahl_ok = parse_native_semantic_strategy(
        "s-cinahl",
        &SearchDialect::CinahlEbsco,
        "AU beta AND JN gamma",
    )
    .map_err(|e| format!("cinahl failed: {e}"))?;
    assert_eq!(cinahl_ok.strategy_id, "s-cinahl");

    // PubMed noexp, additional field tags, and `limits: english`
    let pubmed_ok = parse_native_semantic_strategy(
        "s-pubmed",
        &SearchDialect::PubMed,
        "alpha[ab] AND beta[au] AND gamma[ta] AND \"delta\"[all fields]\nlimits: english",
    )
    .map_err(|e| format!("pubmed failed: {e}"))?;
    assert_eq!(pubmed_ok.limits.languages, vec!["English".to_owned()]);

    let num_term = parse_native_semantic_strategy("s-num", &SearchDialect::OvidMedline, "123abc")
        .map_err(|e| format!("123abc failed: {e}"))?;
    assert_eq!(num_term.strategy_id, "s-num");
    let dot_only = parse_native_strategy("s-dot", SearchDialect::OvidMedline, "alpha.");
    assert_eq!(
        dot_only.normalisation_state,
        NativeNormalisationState::RawOnly
    );

    // Error paths & overflowed proximity digits
    assert!(parse_native_semantic_strategy("s", &SearchDialect::PubMed, "").is_err());
    let oversized = "a".repeat(270_000);
    assert!(parse_native_semantic_strategy("s", &SearchDialect::PubMed, &oversized).is_err());
    assert!(
        parse_native_semantic_strategy(
            "s",
            &SearchDialect::OvidMedline,
            "1. alpha.ti.\nlimit 1 to english\n2. beta.ti."
        )
        .is_err()
    );
    for (dialect, bad_query) in [
        (SearchDialect::OvidMedline, "alpha."),
        (SearchDialect::OvidMedline, "alpha.zz."),
        (SearchDialect::OvidMedline, "alpha adj99999 beta"),
        (SearchDialect::Embase, "#foo"),
        (SearchDialect::Embase, "#1abc"),
        (SearchDialect::Embase, "alpha:zz"),
        (SearchDialect::Embase, "alpha near/99999 beta"),
        (SearchDialect::Scopus, "TITLE(alpha beta)"),
        (SearchDialect::Scopus, "alpha pre/99999 beta"),
        (SearchDialect::Scopus, "alpha w/99999 beta"),
        (SearchDialect::CinahlEbsco, "S99"),
        (SearchDialect::CinahlEbsco, "mh foo"),
        (SearchDialect::CinahlEbsco, "mh \"foo\\bar\""),
        (SearchDialect::CinahlEbsco, "ti \"\""),
        (SearchDialect::CinahlEbsco, "alpha w99999 beta"),
        (SearchDialect::CinahlEbsco, "alpha n99999 beta"),
        (SearchDialect::PubMed, "alpha beta"),
        (SearchDialect::PubMed, "(alpha beta)"),
        (SearchDialect::PubMed, "AND alpha"),
        (SearchDialect::PubMed, "(alpha).ti."),
        (SearchDialect::PubMed, "(alpha):ti"),
        (SearchDialect::PubMed, "#99"),
    ] {
        assert!(
            parse_native_semantic_strategy("s-err", &dialect, bad_query).is_err(),
            "expected error for {dialect:?}: {bad_query}"
        );
    }

    Ok(())
}

const fn test_policy() -> ExecutionPolicy {
    ExecutionPolicy {
        live_enabled: false,
        max_records: 10,
        max_pages: 5,
        timeout_seconds: 5,
        total_timeout_seconds: Some(30),
        max_retries: 1,
        min_interval_ms: 0,
        retry_base_delay_ms: Some(1),
        retry_max_delay_ms: Some(50),
        max_response_bytes: Some(1024),
        replay_enabled: true,
        cache_write_enabled: false,
    }
}

fn test_request(policy: ExecutionPolicy) -> SearchRequest {
    SearchRequest {
        review_id: "rev-1".to_owned(),
        run_id: "run-1".to_owned(),
        strategy: CompiledStrategy {
            schema_version: COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
            strategy_id: "strat-1".to_owned(),
            dialect: SearchDialect::GenericBoolean,
            query: "asthma".to_owned(),
            warnings: Vec::new(),
            fidelity: TranslationFidelity::Exact,
            review_required: false,
            loss_codes: Vec::new(),
            compilation_hash: "a".repeat(64),
            compiler_version: "compiler/1".to_owned(),
        },
        cursor: None,
        page_size: 10,
        policy,
    }
}

fn valid_manifest(id: &str) -> ProviderManifest {
    ProviderManifest {
        provider_id: id.to_owned(),
        display_name: "Synthetic Provider".to_owned(),
        version: "1.0.0".to_owned(),
        support_level: ProviderSupportLevel::FixtureBacked,
        capabilities: vec![ProviderCapability::Search],
        allowed_hosts: Vec::new(),
        authentication_required: false,
        licensed: false,
        default_min_interval_ms: 0,
        policy_notes: Vec::new(),
    }
}

fn sample_record(id: &str) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: id.to_owned(),
        source_receipt_id: "pending".to_owned(),
        native_id: id.to_owned(),
        kind: RecordKind::JournalArticle,
        identifiers: RecordIdentifiers::default(),
        title: "Valid title".to_owned(),
        abstract_text: None,
        authors: Vec::new(),
        container_title: None,
        publication_year: None,
        publication_date: None,
        languages: Vec::new(),
        subjects: Vec::new(),
        urls: Vec::new(),
        provider_metadata: serde_json::Value::Null,
    }
}

enum ScriptOutcome {
    Page(ProviderPage),
    Err(ProviderError),
}

struct ScriptedProvider {
    manifest: ProviderManifest,
    mode: ProviderMode,
    endpoint: Option<String>,
    outcomes: tokio::sync::Mutex<VecDeque<ScriptOutcome>>,
    subrequest_steps: usize,
}

impl ScriptedProvider {
    fn new(
        manifest: ProviderManifest,
        mode: ProviderMode,
        endpoint: Option<String>,
        outcomes: Vec<ScriptOutcome>,
    ) -> Self {
        Self {
            manifest,
            mode,
            endpoint,
            outcomes: tokio::sync::Mutex::new(VecDeque::from(outcomes)),
            subrequest_steps: 1,
        }
    }
}

#[async_trait]
impl SearchProvider for ScriptedProvider {
    fn manifest(&self) -> ProviderManifest {
        self.manifest.clone()
    }

    fn mode(&self) -> ProviderMode {
        self.mode
    }

    fn endpoint_label(&self) -> Option<String> {
        self.endpoint.clone()
    }

    async fn execute_page(&self, _request: &SearchRequest) -> Result<ProviderPage, ProviderError> {
        let mut guard = self.outcomes.lock().await;
        match guard.pop_front().ok_or_else(|| {
            ProviderError::InvalidRequest("no scripted outcome remaining".to_owned())
        })? {
            ScriptOutcome::Page(page) => Ok(page),
            ScriptOutcome::Err(err) => Err(err),
        }
    }

    async fn execute_page_with_context(
        &self,
        request: &SearchRequest,
        context: &mut PageExecutionContext<'_>,
    ) -> Result<ProviderPage, ProviderError> {
        for _ in 1..self.subrequest_steps {
            context.run_subrequest(|| async { Ok(()) }).await?;
        }
        context.run_subrequest(|| self.execute_page(request)).await
    }
}

struct DefaultRecoveryCache;

#[async_trait]
impl PageCache for DefaultRecoveryCache {
    async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
        Ok(None)
    }

    async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
        Ok(())
    }

    async fn begin_recovery(
        &self,
        _execution_key: &str,
        _policy: &ExecutionPolicy,
    ) -> Result<Option<Duration>, ProviderError> {
        Ok(Some(Duration::ZERO))
    }
}

struct BeginRecoveryCache {
    elapsed: Option<Duration>,
}

#[async_trait]
impl PageCache for BeginRecoveryCache {
    async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
        Ok(None)
    }

    async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
        Ok(())
    }

    async fn begin_recovery(
        &self,
        _execution_key: &str,
        _policy: &ExecutionPolicy,
    ) -> Result<Option<Duration>, ProviderError> {
        match self.elapsed {
            None => std::future::pending().await,
            Some(duration) => Ok(Some(duration)),
        }
    }
}

struct ReserveRecoveryCache {
    page_attempt_count: Option<u32>,
    subrequest_count: u32,
}

#[async_trait]
impl PageCache for ReserveRecoveryCache {
    async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
        Ok(None)
    }

    async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
        Ok(())
    }

    async fn begin_recovery(
        &self,
        _execution_key: &str,
        _policy: &ExecutionPolicy,
    ) -> Result<Option<Duration>, ProviderError> {
        Ok(Some(Duration::ZERO))
    }

    async fn reserve_recovery(
        &self,
        _execution_key: &str,
        _page_key: &str,
        reservation: RecoveryReservation,
        _policy: &ExecutionPolicy,
    ) -> Result<u32, ProviderError> {
        match reservation {
            RecoveryReservation::PageAttempt => match self.page_attempt_count {
                None => std::future::pending().await,
                Some(count) => Ok(count),
            },
            RecoveryReservation::Subrequest => Ok(self.subrequest_count),
        }
    }
}

fn empty_page(next_cursor: Option<&str>) -> ProviderPage {
    ProviderPage {
        schema_version: PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
        records: Vec::new(),
        next_cursor: next_cursor.map(str::to_owned),
        total_available: Some(0),
        diagnostics: BTreeMap::new(),
    }
}

#[tokio::test(start_paused = true)]
async fn provider_manifest_request_cache_and_retry_paths() -> TestResult {
    // IPv6 NAT64 local-use prefix prohibited
    assert!(
        validate_resolved_endpoint_addresses(
            "p",
            "example.test",
            &[IpAddr::V6(Ipv6Addr::new(0x0064, 0xff9b, 1, 0, 0, 0, 0, 1))]
        )
        .is_err()
    );

    // MemoryPageCache::is_empty and set_cache
    let cache = std::sync::Arc::new(MemoryPageCache::new());
    assert!(cache.is_empty().await);
    let mut registry = ProviderRegistry::new();
    assert!(registry.set_cache(Some(cache.clone()), None).is_err());
    registry.set_cache(Some(cache), Some("ns-1".to_owned()))?;
    registry.set_cache(None, None)?;

    // Manifest validation failures
    let mut bad_id = valid_manifest(" ");
    bad_id.display_name = "ok".to_owned();
    assert!(
        registry
            .register(std::sync::Arc::new(ScriptedProvider::new(
                bad_id,
                ProviderMode::Fixture,
                None,
                Vec::new()
            )))
            .is_err()
    );

    let mut no_search = valid_manifest("no-search");
    no_search.capabilities.clear();
    assert!(
        registry
            .register(std::sync::Arc::new(ScriptedProvider::new(
                no_search,
                ProviderMode::Fixture,
                None,
                Vec::new()
            )))
            .is_err()
    );

    let live_no_hosts = valid_manifest("live-no-hosts");
    assert!(
        registry
            .register(std::sync::Arc::new(ScriptedProvider::new(
                live_no_hosts,
                ProviderMode::Live,
                Some("https://example.test".to_owned()),
                Vec::new()
            )))
            .is_err()
    );

    let mut bad_host = valid_manifest("bad-host");
    bad_host.allowed_hosts = vec!["example.test/path".to_owned()];
    assert!(
        registry
            .register(std::sync::Arc::new(ScriptedProvider::new(
                bad_host,
                ProviderMode::Fixture,
                None,
                Vec::new()
            )))
            .is_err()
    );

    let mut live_manifest = valid_manifest("live-check");
    live_manifest.allowed_hosts = vec!["example.test".to_owned()];
    for bad_endpoint in [
        None,
        Some("not a url".to_owned()),
        Some("http://example.test".to_owned()),
        Some("https://other.test".to_owned()),
    ] {
        assert!(
            registry
                .register(std::sync::Arc::new(ScriptedProvider::new(
                    live_manifest.clone(),
                    ProviderMode::Live,
                    bad_endpoint,
                    Vec::new()
                )))
                .is_err()
        );
    }

    // Replay mode disabled, then enabled miss
    registry.register(std::sync::Arc::new(ScriptedProvider::new(
        valid_manifest("replay-p"),
        ProviderMode::Replay,
        None,
        vec![ScriptOutcome::Page(empty_page(None))],
    )))?;
    let mut no_replay = test_policy();
    no_replay.replay_enabled = false;
    assert!(matches!(
        registry
            .execute("replay-p", test_request(no_replay), "Replay")
            .await,
        Err(ProviderError::ReplayDisabled(_))
    ));
    let replay_res = registry
        .execute("replay-p", test_request(test_policy()), "Replay")
        .await?;
    assert_eq!(replay_res.receipt.execution_mode, "replay");

    // Empty review_id in request
    let mut bad_req = test_request(test_policy());
    bad_req.review_id = "  ".to_owned();
    assert!(matches!(
        registry.execute("replay-p", bad_req, "Replay").await,
        Err(ProviderError::InvalidRequest(_))
    ));

    // Invalid record and invalid page schema_version
    let mut bad_record = sample_record("r-bad");
    bad_record.title = "  ".to_owned();
    registry.register(std::sync::Arc::new(ScriptedProvider::new(
        valid_manifest("bad-rec-p"),
        ProviderMode::Fixture,
        None,
        vec![ScriptOutcome::Page(ProviderPage {
            schema_version: PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
            records: vec![bad_record],
            next_cursor: None,
            total_available: Some(1),
            diagnostics: BTreeMap::new(),
        })],
    )))?;
    assert!(matches!(
        registry
            .execute("bad-rec-p", test_request(test_policy()), "Fixture")
            .await,
        Err(ProviderError::Upstream { .. })
    ));

    registry.register(std::sync::Arc::new(ScriptedProvider::new(
        valid_manifest("bad-page-p"),
        ProviderMode::Fixture,
        None,
        vec![ScriptOutcome::Page(ProviderPage {
            schema_version: "wrong".to_owned(),
            records: Vec::new(),
            next_cursor: None,
            total_available: None,
            diagnostics: BTreeMap::new(),
        })],
    )))?;
    assert!(matches!(
        registry
            .execute("bad-page-p", test_request(test_policy()), "Fixture")
            .await,
        Err(ProviderError::Upstream { .. })
    ));

    // Retry HttpStatus 503 and Upstream without total_timeout_seconds, then verify_source_receipt_inputs mismatch
    registry.register(std::sync::Arc::new(ScriptedProvider::new(
        valid_manifest("retry-p"),
        ProviderMode::Fixture,
        None,
        vec![
            ScriptOutcome::Err(ProviderError::HttpStatus {
                provider: "retry-p".to_owned(),
                status: 503,
                retry_after_ms: Some(1),
                message: "unavailable".to_owned(),
            }),
            ScriptOutcome::Err(ProviderError::Upstream {
                provider: "retry-p".to_owned(),
                message: "transient".to_owned(),
            }),
            ScriptOutcome::Page(ProviderPage {
                schema_version: PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
                records: vec![sample_record("rec-1")],
                next_cursor: None,
                total_available: Some(1),
                diagnostics: BTreeMap::new(),
            }),
        ],
    )))?;
    let mut no_total_policy = test_policy();
    no_total_policy.total_timeout_seconds = None;
    no_total_policy.max_retries = 2;
    let exec_req = test_request(no_total_policy);
    let ok_res = registry
        .execute("retry-p", exec_req.clone(), "Fixture")
        .await?;
    let mut tampered_rec = ok_res.records.clone();
    if let Some(rec) = tampered_rec.first_mut() {
        rec.source_receipt_id = "other".to_owned();
    }
    assert!(
        verify_source_receipt_inputs(
            &ok_res.receipt,
            &exec_req,
            "retry-p",
            "1.0.0",
            &tampered_rec
        )
        .is_err()
    );

    // Rate-limit interval overflow on second page and timeout_seconds overflow
    registry.register(std::sync::Arc::new(ScriptedProvider::new(
        valid_manifest("overflow-p"),
        ProviderMode::Fixture,
        None,
        vec![
            ScriptOutcome::Page(empty_page(Some("c1"))),
            ScriptOutcome::Page(empty_page(None)),
        ],
    )))?;
    let mut huge_interval = test_policy();
    huge_interval.min_interval_ms = u64::MAX;
    assert!(matches!(
        registry
            .execute("overflow-p", test_request(huge_interval), "Fixture")
            .await,
        Err(ProviderError::Timeout { .. })
    ));
    let mut huge_timeout = test_policy();
    huge_timeout.timeout_seconds = u64::MAX;
    huge_timeout.total_timeout_seconds = None;
    assert!(matches!(
        registry
            .execute("overflow-p", test_request(huge_timeout), "Fixture")
            .await,
        Err(ProviderError::InvalidRequest(_))
    ));

    Ok(())
}

#[tokio::test(start_paused = true)]
async fn provider_recovery_cache_error_and_timeout_paths() -> TestResult {
    let mut cache_policy = test_policy();
    cache_policy.cache_write_enabled = true;
    cache_policy.replay_enabled = true;

    let make_registry = |cache: std::sync::Arc<dyn PageCache>,
                         steps: usize|
     -> Result<ProviderRegistry, ProviderError> {
        let mut reg = ProviderRegistry::new().with_cache(cache, "ns-rec")?;
        let mut p = ScriptedProvider::new(
            valid_manifest("rec-p"),
            ProviderMode::Fixture,
            None,
            vec![ScriptOutcome::Page(empty_page(None))],
        );
        p.subrequest_steps = steps;
        reg.register(std::sync::Arc::new(p))?;
        Ok(reg)
    };

    // Default trait reserve_recovery returns Err
    let def_reg = make_registry(std::sync::Arc::new(DefaultRecoveryCache), 1)?;
    assert!(matches!(
        def_reg
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::Cache(_))
    ));

    // Hanging begin_recovery times out
    let hang_begin = make_registry(std::sync::Arc::new(BeginRecoveryCache { elapsed: None }), 1)?;
    assert!(matches!(
        hang_begin
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::Timeout { .. })
    ));

    // Huge elapsed underflows Instant::checked_sub
    let huge_elapsed = make_registry(
        std::sync::Arc::new(BeginRecoveryCache {
            elapsed: Some(Duration::MAX),
        }),
        1,
    )?;
    assert!(matches!(
        huge_elapsed
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::Cache(_))
    ));

    // Elapsed >= total_timeout fails with total_timeout_seconds budget exceeded
    let exceed_total = make_registry(
        std::sync::Arc::new(BeginRecoveryCache {
            elapsed: Some(Duration::from_secs(61)),
        }),
        1,
    )?;
    assert!(matches!(
        exceed_total
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::BudgetExceeded {
            kind: "total_timeout_seconds",
            ..
        })
    ));

    // Hanging reserve_recovery times out
    let hang_res = make_registry(
        std::sync::Arc::new(ReserveRecoveryCache {
            page_attempt_count: None,
            subrequest_count: 0,
        }),
        1,
    )?;
    assert!(matches!(
        hang_res
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::Timeout { .. })
    ));

    // reserve_recovery returning count > max_retries fails page_attempts
    let over_attempts = make_registry(
        std::sync::Arc::new(ReserveRecoveryCache {
            page_attempt_count: Some(5),
            subrequest_count: 0,
        }),
        1,
    )?;
    assert!(matches!(
        over_attempts
            .execute("rec-p", test_request(cache_policy.clone()), "Fixture")
            .await,
        Err(ProviderError::BudgetExceeded {
            kind: "page_attempts",
            ..
        })
    ));

    // reserve_recovery returning 32 on Subrequest step fails subrequests_per_page
    let sub_exhaust = make_registry(
        std::sync::Arc::new(ReserveRecoveryCache {
            page_attempt_count: Some(0),
            subrequest_count: 32,
        }),
        2,
    )?;
    assert!(matches!(
        sub_exhaust
            .execute("rec-p", test_request(cache_policy), "Fixture")
            .await,
        Err(ProviderError::BudgetExceeded {
            kind: "subrequests_per_page",
            ..
        })
    ));

    Ok(())
}
