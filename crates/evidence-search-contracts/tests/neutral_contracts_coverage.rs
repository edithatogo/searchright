//! Coverage tests for neutral contract validation invariants.

use evidence_search_contracts::{
    BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord, COMPILED_STRATEGY_SCHEMA_VERSION,
    CompiledStrategy, ContractError, DATASET_COLLECTION_MANIFEST_SCHEMA_VERSION,
    DATASET_COLLECTION_SCHEMA_VERSION, DatasetCollection, DatasetCollectionManifest,
    DatasetCollectionRequest, DatasetCollectionSource, DatasetCollectionStatus,
    DeclaredModelComparisonReport, DeclaredSemanticsAssumptions, ExecutionPolicy, FieldSubsumption,
    FilterApplicability, FilterChecksum, FilterRights, FilterSourceCitation, FilterValidation,
    FilterValidationState, LiteralFieldModelProof, LiteralFieldPredicate, LiteralMembershipField,
    NAMED_FILTER_PACK_SCHEMA_VERSION, NATIVE_SEARCH_STRATEGY_SCHEMA_VERSION, NamedFilterPack,
    NamedFilterRecord, NativeNormalisationState, NativeParseDiagnostic, NativeParseSeverity,
    NativeQueryLine, NativeQueryLineKind, NativeSearchStrategy, NativeSourceSpan,
    QueryEquivalenceModel, QueryEquivalenceUsage, QueryExpr, QueryModelCounterassignment,
    RealizableDocumentWitness, RecordIdentifiers, RecordKind, RedistributionDecision,
    SEARCH_RUN_SCHEMA_VERSION, SEARCH_STRATEGY_SCHEMA_VERSION, SOURCE_RECEIPT_SCHEMA_VERSION,
    SearchDialect, SearchField, SearchLimit, SearchRequest, SearchRun, SearchStrategy, SearchTerm,
    SemanticClassification, SemanticRelation, SourceReceipt, StrategyWarning,
    TLS_TRANSCRIPT_COMMITMENT_VERSION, TlsTranscriptCommitment, TranslationFidelity,
    UnknownClassificationReason, Validate, compute_response_merkle_root,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const fn valid_policy() -> ExecutionPolicy {
    ExecutionPolicy {
        live_enabled: false,
        max_records: 100,
        max_pages: 5,
        timeout_seconds: 30,
        total_timeout_seconds: Some(300),
        max_retries: 2,
        min_interval_ms: 100,
        retry_base_delay_ms: Some(100),
        retry_max_delay_ms: Some(1000),
        max_response_bytes: Some(1024),
        replay_enabled: false,
        cache_write_enabled: false,
    }
}

fn valid_compiled(query: &str) -> CompiledStrategy {
    CompiledStrategy {
        schema_version: COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "req-1".to_owned(),
        dialect: SearchDialect::GenericBoolean,
        query: query.to_owned(),
        warnings: Vec::new(),
        fidelity: TranslationFidelity::Exact,
        review_required: false,
        loss_codes: Vec::new(),
        compilation_hash: "a".repeat(64),
        compiler_version: "compiler/1".to_owned(),
    }
}

fn valid_receipt() -> SourceReceipt {
    SourceReceipt {
        schema_version: SOURCE_RECEIPT_SCHEMA_VERSION.to_owned(),
        receipt_id: "rcpt-1".to_owned(),
        review_id: "prof-1".to_owned(),
        run_id: "coll-1".to_owned(),
        provider_id: "geo".to_owned(),
        source_label: "GEO Public".to_owned(),
        strategy_id: "req-1".to_owned(),
        query_hash: "a".repeat(64),
        executed_at: "2026-04-30T00:00:00Z".to_owned(),
        records_retrieved: 1,
        pages_retrieved: 1,
        execution_mode: "fixture".to_owned(),
        endpoint: Some("example.test".to_owned()),
        policy: valid_policy(),
        provider_version: "1.0.0".to_owned(),
        compiler_version: "compiler/1".to_owned(),
        result_digest: "b".repeat(64),
        cache_hits: 0,
        cache_writes: 0,
        warnings: Vec::new(),
    }
}

fn valid_record() -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: "rec-1".to_owned(),
        source_receipt_id: "rcpt-1".to_owned(),
        native_id: "GSE1".to_owned(),
        kind: RecordKind::Dataset,
        identifiers: RecordIdentifiers::default(),
        title: "Synthetic dataset title".to_owned(),
        abstract_text: None,
        authors: vec!["Author One".to_owned()],
        container_title: None,
        publication_year: Some(2025),
        publication_date: Some("2025-02-28".to_owned()),
        languages: vec!["en".to_owned()],
        subjects: vec!["Genomics".to_owned()],
        urls: vec!["https://example.test/dataset/1".to_owned()],
        provider_metadata: Value::Null,
    }
}

fn sha256_hex(input: &[u8]) -> String {
    Sha256::digest(input)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn valid_filter_record() -> NamedFilterRecord {
    let expr = "randomized[pt]".to_owned();
    let digest = sha256_hex(expr.as_bytes());
    NamedFilterRecord {
        filter_id: "f-1".to_owned(),
        version: "1.0.0".to_owned(),
        name: "RCT filter".to_owned(),
        dialect: SearchDialect::PubMed,
        expression: expr,
        checksum: FilterChecksum {
            algorithm: "sha256".to_owned(),
            digest,
        },
        source: FilterSourceCitation {
            title: "Filter Guide".to_owned(),
            citation: "Guide 2025".to_owned(),
            source_version: "1.0".to_owned(),
            source_uri: Some("https://example.test/filter".to_owned()),
        },
        applicability: FilterApplicability {
            source_ids: vec!["pubmed".to_owned()],
            platform_versions: vec!["2025".to_owned()],
            intended_use: "sensitivity".to_owned(),
            limitations: vec!["english only".to_owned()],
        },
        validation: FilterValidation {
            state: FilterValidationState::StructuralOnly,
            reviewer_id: "rev-1".to_owned(),
            reviewer_role: "information_specialist".to_owned(),
            method: "checklist".to_owned(),
            evidence_reference: "ev-1".to_owned(),
            evidence_sha256: "c".repeat(64),
        },
        rights: FilterRights {
            basis: "CC-BY-4.0".to_owned(),
            redistribution: RedistributionDecision::Permitted,
            decided_by: "owner".to_owned(),
            evidence_reference: "lic-1".to_owned(),
        },
        effective_from: "2025-02-28".to_owned(),
        expires_on: "2026-04-30".to_owned(),
    }
}

fn valid_filter_pack() -> NamedFilterPack {
    NamedFilterPack {
        schema_version: NAMED_FILTER_PACK_SCHEMA_VERSION.to_owned(),
        pack_id: "pack-1".to_owned(),
        version: "1.0.0".to_owned(),
        title: "Pack".to_owned(),
        validated_on: "2025-04-30".to_owned(),
        expires_on: "2026-04-30".to_owned(),
        filters: vec![valid_filter_record()],
    }
}

fn valid_strategy() -> SearchStrategy {
    SearchStrategy {
        schema_version: SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "strat-1".to_owned(),
        review_id: "rev-1".to_owned(),
        source_id: "pubmed".to_owned(),
        dialect: SearchDialect::PubMed,
        query: QueryExpr::Term {
            term: SearchTerm {
                text: "asthma".to_owned(),
                fields: vec![SearchField::Title],
                vocabulary: None,
                explode: false,
                phrase: false,
                truncation: false,
            },
        },
        limits: SearchLimit::default(),
        translated_from: None,
        notes: Vec::new(),
    }
}

fn valid_native_strategy() -> NativeSearchStrategy {
    let raw_text = "asthma[Title]".to_owned();
    NativeSearchStrategy {
        schema_version: NATIVE_SEARCH_STRATEGY_SCHEMA_VERSION.to_owned(),
        strategy_id: "strat-1".to_owned(),
        dialect: SearchDialect::PubMed,
        raw_text: raw_text.clone(),
        lines: vec![NativeQueryLine {
            line_id: "line-1".to_owned(),
            native_set_id: Some("1".to_owned()),
            text: raw_text,
            kind: NativeQueryLineKind::Expression,
            span: NativeSourceSpan {
                start_byte: 0,
                end_byte: 13,
            },
        }],
        semantic_strategy: Some(valid_strategy()),
        normalisation_state: NativeNormalisationState::Complete,
        diagnostics: vec![NativeParseDiagnostic {
            code: "native.info".to_owned(),
            severity: NativeParseSeverity::Info,
            message: "ok".to_owned(),
            span: Some(NativeSourceSpan {
                start_byte: 0,
                end_byte: 13,
            }),
            review_required: false,
        }],
        parser_version: "1.0.0".to_owned(),
    }
}

fn valid_proof() -> LiteralFieldModelProof {
    LiteralFieldModelProof {
        model: QueryEquivalenceModel::LiteralFieldMembershipV1,
        relation: SemanticRelation::BroadenedSuperset,
        variable_order: vec![
            LiteralFieldPredicate {
                text: "alpha".to_owned(),
                field: LiteralMembershipField::Title,
            },
            LiteralFieldPredicate {
                text: "beta".to_owned(),
                field: LiteralMembershipField::Abstract,
            },
        ],
        source_root_hash: format!("blake3:{}", "1".repeat(64)),
        target_root_hash: format!("blake3:{}", "2".repeat(64)),
        lost_assignment: None,
        added_assignment: Some(QueryModelCounterassignment {
            values: vec![false, true],
            matched_source: false,
            matched_target: true,
        }),
        usage: QueryEquivalenceUsage {
            input_nodes: 3,
            input_text_bytes: 9,
            variables: 2,
            bdd_nodes: 4,
            work_units: 12,
        },
    }
}

fn valid_witness(matched_source: bool, matched_target: bool) -> RealizableDocumentWitness {
    RealizableDocumentWitness {
        title_tokens: vec!["alpha".to_owned()],
        abstract_tokens: vec!["beta".to_owned()],
        keyword_tokens: Vec::new(),
        subject_headings: Vec::new(),
        matched_source,
        matched_target,
        realizability_verified: true,
        claim_boundary: "Declared model only.".to_owned(),
    }
}

fn valid_collection() -> DatasetCollection {
    let mut policy = valid_policy();
    policy.replay_enabled = false;
    policy.cache_write_enabled = false;
    let receipt = valid_receipt();
    let record = valid_record();
    DatasetCollection {
        schema_version: DATASET_COLLECTION_SCHEMA_VERSION.to_owned(),
        collection_id: "coll-1".to_owned(),
        profile_id: "prof-1".to_owned(),
        producer_revision: "a".repeat(40),
        generated_at: "2026-04-30T00:00:00Z".to_owned(),
        scientific_admission: false,
        sources: vec![DatasetCollectionSource {
            request_id: "req-1".to_owned(),
            provider_id: "geo".to_owned(),
            source_label: "GEO Public".to_owned(),
            native_query: "asthma".to_owned(),
            request: SearchRequest {
                review_id: "prof-1".to_owned(),
                run_id: "coll-1".to_owned(),
                strategy: valid_compiled("asthma"),
                cursor: None,
                page_size: 20,
                policy,
            },
            status: DatasetCollectionStatus::Complete,
            receipt: Some(receipt),
            error_code: None,
        }],
        records: vec![record],
    }
}

#[test]
fn query_and_named_filter_validation_edge_cases() -> TestResult {
    assert!(valid_filter_pack().validate().is_ok());

    let empty_limit = SearchLimit {
        languages: vec!["   ".to_owned()],
        ..SearchLimit::default()
    };
    assert!(empty_limit.validate().is_err());

    let mut bad_source = valid_filter_record().source;
    bad_source.source_uri = Some("  ".to_owned());
    assert!(bad_source.validate().is_err());

    let mut bad_app = valid_filter_record().applicability;
    bad_app.source_ids.clear();
    assert_eq!(
        bad_app.validate(),
        Err(ContractError::EmptyCollection(
            "named_filter.applicability.source_ids"
        ))
    );

    let mut dup_app = valid_filter_record().applicability;
    dup_app.source_ids.push("pubmed".to_owned());
    assert!(dup_app.validate().is_err());

    let mut empty_plat = valid_filter_record().applicability;
    empty_plat.platform_versions.clear();
    assert!(empty_plat.validate().is_err());

    let mut empty_use = valid_filter_record().applicability;
    empty_use.intended_use = "  ".to_owned();
    assert!(empty_use.validate().is_err());

    let mut bad_val = valid_filter_record().validation;
    bad_val.evidence_reference = String::new();
    assert!(bad_val.validate().is_err());

    let mut bad_sha = valid_filter_record().validation;
    bad_sha.evidence_sha256 = "A".repeat(64);
    assert!(bad_sha.validate().is_err());

    let mut ctrl_filter = valid_filter_record();
    ctrl_filter.expression = "asthma\n".to_owned();
    ctrl_filter.checksum.digest = sha256_hex(ctrl_filter.expression.as_bytes());
    assert!(ctrl_filter.validate().is_err());

    let mut custom_dialect_filter = valid_filter_record();
    custom_dialect_filter.dialect = SearchDialect::Custom("  ".to_owned());
    assert!(custom_dialect_filter.validate().is_err());

    let mut bad_date_format = valid_filter_record();
    bad_date_format.effective_from = "2025/02/28".to_owned();
    assert!(bad_date_format.validate().is_err());

    let mut bad_month = valid_filter_record();
    bad_month.effective_from = "2025-13-01".to_owned();
    assert!(bad_month.validate().is_err());

    let mut bad_non_leap = valid_filter_record();
    bad_non_leap.effective_from = "2025-02-29".to_owned();
    assert!(bad_non_leap.validate().is_err());

    let mut bad_april = valid_filter_record();
    bad_april.effective_from = "2025-04-31".to_owned();
    assert!(bad_april.validate().is_err());

    let mut bad_pack_schema = valid_filter_pack();
    bad_pack_schema.schema_version = "wrong".to_owned();
    assert!(bad_pack_schema.validate().is_err());

    let mut inverted_pack = valid_filter_pack();
    inverted_pack.validated_on = "2026-05-01".to_owned();
    assert!(inverted_pack.validate().is_err());

    let mut empty_pack = valid_filter_pack();
    empty_pack.filters.clear();
    assert_eq!(
        empty_pack.validate(),
        Err(ContractError::EmptyCollection("named_filter_pack.filters"))
    );

    let mut stale_filter_pack = valid_filter_pack();
    stale_filter_pack.validated_on = "2025-01-01".to_owned();
    assert!(stale_filter_pack.validate().is_err());

    let mut bad_strat = valid_strategy();
    bad_strat.schema_version = "wrong".to_owned();
    assert!(bad_strat.validate().is_err());

    let mut empty_trans = valid_strategy();
    empty_trans.translated_from = Some("   ".to_owned());
    assert!(empty_trans.validate().is_err());

    Ok(())
}

#[test]
fn native_and_compiled_strategy_validation_edge_cases() -> TestResult {
    assert!(valid_native_strategy().validate().is_ok());

    let mut wrong_schema = valid_native_strategy();
    wrong_schema.schema_version = "bad".to_owned();
    assert!(wrong_schema.validate().is_err());

    let mut empty_parser = valid_native_strategy();
    empty_parser.parser_version = "  ".to_owned();
    assert!(empty_parser.validate().is_err());

    let mut empty_lines = valid_native_strategy();
    empty_lines.lines.clear();
    assert_eq!(
        empty_lines.validate(),
        Err(ContractError::EmptyCollection(
            "native_search_strategy.lines"
        ))
    );

    let mut dup_line = valid_native_strategy();
    dup_line.raw_text = "asthma[Title]\nasthma[Title]".to_owned();
    dup_line.lines.push(NativeQueryLine {
        line_id: "line-1".to_owned(),
        native_set_id: None,
        text: "asthma[Title]".to_owned(),
        kind: NativeQueryLineKind::Expression,
        span: NativeSourceSpan {
            start_byte: 14,
            end_byte: 27,
        },
    });
    assert!(dup_line.validate().is_err());

    let mut bad_span = valid_native_strategy();
    if let Some(line) = bad_span.lines.first_mut() {
        line.span = NativeSourceSpan {
            start_byte: 5,
            end_byte: 99,
        };
    }
    assert!(bad_span.validate().is_err());

    let mut bad_diag_msg = valid_native_strategy();
    if let Some(diag) = bad_diag_msg.diagnostics.first_mut() {
        diag.message = " ".to_owned();
    }
    assert!(bad_diag_msg.validate().is_err());

    let mut bad_diag_span = valid_native_strategy();
    if let Some(diag) = bad_diag_span.diagnostics.first_mut() {
        diag.span = Some(NativeSourceSpan {
            start_byte: 10,
            end_byte: 5,
        });
    }
    assert!(bad_diag_span.validate().is_err());

    let mut mismatched_id = valid_native_strategy();
    if let Some(strat) = mismatched_id.semantic_strategy.as_mut() {
        strat.strategy_id = "other".to_owned();
    }
    assert!(mismatched_id.validate().is_err());

    let mut missing_semantic = valid_native_strategy();
    missing_semantic.semantic_strategy = None;
    assert!(missing_semantic.validate().is_err());

    let mut bad_compiled_schema = valid_compiled("asthma");
    bad_compiled_schema.schema_version = "wrong".to_owned();
    assert!(bad_compiled_schema.validate().is_err());

    let mut review_no_warn = valid_compiled("asthma");
    review_no_warn.review_required = true;
    review_no_warn.warnings.push(StrategyWarning {
        code: "info".to_owned(),
        message: "note".to_owned(),
        review_required: false,
    });
    assert!(review_no_warn.validate().is_err());

    let mut empty_loss = valid_compiled("asthma");
    empty_loss.loss_codes.push("  ".to_owned());
    assert!(empty_loss.validate().is_err());

    Ok(())
}

#[test]
fn equivalence_contract_validation_edge_cases() -> TestResult {
    assert!(valid_proof().validate().is_ok());

    let mut ctrl_pred = valid_proof();
    if let Some(pred) = ctrl_pred.variable_order.first_mut() {
        pred.text = "alpha\n".to_owned();
    }
    assert!(ctrl_pred.validate().is_err());

    let mut bad_hash = valid_proof();
    bad_hash.source_root_hash = format!("blake3:{}", "Z".repeat(64));
    assert!(bad_hash.validate().is_err());

    let mut bad_custom = DeclaredSemanticsAssumptions::default();
    bad_custom.field_subsumptions.push(FieldSubsumption {
        narrower: SearchField::Custom("bad field!".to_owned()),
        broader: SearchField::Title,
    });
    assert!(bad_custom.validate().is_err());

    let mut too_many_edges = DeclaredSemanticsAssumptions::default();
    for idx in 0..65 {
        too_many_edges.field_subsumptions.push(FieldSubsumption {
            narrower: SearchField::Custom(format!("f_{idx}")),
            broader: SearchField::Title,
        });
    }
    assert!(too_many_edges.validate().is_err());

    let mut too_many_vocab = DeclaredSemanticsAssumptions::default();
    for idx in 0..65 {
        too_many_vocab
            .vocabulary_expansions
            .insert(format!("MeSH:T{idx}"), vec!["MeSH:T0".to_owned()]);
    }
    assert!(too_many_vocab.validate().is_err());

    let mut too_many_trunc_values = DeclaredSemanticsAssumptions::default();
    let values = (0..33).map(|i| format!("term{i}")).collect();
    too_many_trunc_values
        .truncation_expansions
        .insert("term".to_owned(), values);
    assert!(too_many_trunc_values.validate().is_err());

    let mut ctrl_trunc = DeclaredSemanticsAssumptions::default();
    ctrl_trunc
        .truncation_expansions
        .insert("term\r".to_owned(), vec!["term1".to_owned()]);
    assert!(ctrl_trunc.validate().is_err());

    let mut long_witness = valid_witness(true, false);
    long_witness.title_tokens = (0..129).map(|i| format!("tok{i}")).collect();
    assert!(long_witness.validate().is_err());

    let report_bad_lost = DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: DeclaredSemanticsAssumptions::default(),
        classification: SemanticClassification::NarrowedSubset,
        proof: None,
        lost_witness: Some(valid_witness(false, true)),
        added_witness: None,
        usage: None,
        claim_boundary: "Declared model only.".to_owned(),
    };
    assert!(report_bad_lost.validate().is_err());

    let report_bad_added = DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: DeclaredSemanticsAssumptions::default(),
        classification: SemanticClassification::BroadenedSuperset,
        proof: None,
        lost_witness: None,
        added_witness: Some(valid_witness(true, false)),
        usage: None,
        claim_boundary: "Declared model only.".to_owned(),
    };
    assert!(report_bad_added.validate().is_err());

    let report_unknown_with_proof = DeclaredModelComparisonReport {
        model: QueryEquivalenceModel::DeclaredDialectPredicateV1,
        assumptions: DeclaredSemanticsAssumptions::default(),
        classification: SemanticClassification::Unknown {
            reason: UnknownClassificationReason::UnsupportedConstruct,
            detail: "unsupported".to_owned(),
        },
        proof: Some(valid_proof()),
        lost_witness: None,
        added_witness: None,
        usage: None,
        claim_boundary: "Declared model only.".to_owned(),
    };
    assert!(report_unknown_with_proof.validate().is_err());

    Ok(())
}

#[test]
fn collection_provider_record_and_transcript_validation_edge_cases() -> TestResult {
    assert!(valid_collection().validate().is_ok());

    let bad_req = DatasetCollectionRequest {
        request_id: "req-1".to_owned(),
        provider_id: "unknown".to_owned(),
        source_label: "Unknown".to_owned(),
        native_query: "asthma".to_owned(),
        page_size: 0,
    };
    assert!(bad_req.validate().is_err());

    let mut bad_manifest = DatasetCollectionManifest {
        schema_version: "wrong".to_owned(),
        collection_id: "coll-1".to_owned(),
        profile_id: "prof-1".to_owned(),
        requests: vec![DatasetCollectionRequest {
            request_id: "req-1".to_owned(),
            provider_id: "geo".to_owned(),
            source_label: "GEO".to_owned(),
            native_query: "asthma".to_owned(),
            page_size: 10,
        }],
        policy: valid_policy(),
    };
    assert!(bad_manifest.validate().is_err());

    bad_manifest.schema_version = DATASET_COLLECTION_MANIFEST_SCHEMA_VERSION.to_owned();
    bad_manifest.collection_id = "bad id!".to_owned();
    assert!(bad_manifest.validate().is_err());

    bad_manifest.collection_id = "coll-1".to_owned();
    let first_req = bad_manifest
        .requests
        .first()
        .cloned()
        .ok_or("missing request")?;
    bad_manifest.requests.push(first_req);
    assert!(bad_manifest.validate().is_err());

    let mut bad_coll_schema = valid_collection();
    bad_coll_schema.schema_version = "wrong".to_owned();
    assert!(bad_coll_schema.validate().is_err());

    let mut bad_coll_rev = valid_collection();
    bad_coll_rev.producer_revision = "short".to_owned();
    assert!(bad_coll_rev.validate().is_err());

    let mut bad_coll_binding = valid_collection();
    if let Some(src) = bad_coll_binding.sources.first_mut() {
        src.request.review_id = "other".to_owned();
    }
    assert!(bad_coll_binding.validate().is_err());

    let mut bad_coll_receipt = valid_collection();
    if let Some(src) = bad_coll_receipt.sources.first_mut()
        && let Some(rcpt) = src.receipt.as_mut()
    {
        rcpt.provider_id = "datacite".to_owned();
    }
    assert!(bad_coll_receipt.validate().is_err());

    let mut bad_coll_state = valid_collection();
    if let Some(src) = bad_coll_state.sources.first_mut() {
        src.status = DatasetCollectionStatus::Failed;
    }
    assert!(bad_coll_state.validate().is_err());

    let mut dup_coll_rec = valid_collection();
    let rec_clone = dup_coll_rec
        .records
        .first()
        .cloned()
        .ok_or("missing record")?;
    dup_coll_rec.records.push(rec_clone);
    assert!(dup_coll_rec.validate().is_err());

    let mut orphan_coll_rec = valid_collection();
    if let Some(rec) = orphan_coll_rec.records.first_mut() {
        rec.source_receipt_id = "missing-rcpt".to_owned();
    }
    assert!(orphan_coll_rec.validate().is_err());

    let mut zero_bytes_policy = valid_policy();
    zero_bytes_policy.max_response_bytes = Some(0);
    assert!(zero_bytes_policy.validate().is_err());

    let mut bad_rcpt_schema = valid_receipt();
    bad_rcpt_schema.schema_version = "wrong".to_owned();
    assert!(bad_rcpt_schema.validate().is_err());

    let mut run = SearchRun {
        schema_version: "wrong".to_owned(),
        review_id: "prof-1".to_owned(),
        run_id: "coll-1".to_owned(),
        purpose: "initial".to_owned(),
        started_at: "2026-04-30T00:00:00Z".to_owned(),
        completed_at: Some("2026-04-30T00:01:00Z".to_owned()),
        receipts: vec![valid_receipt()],
        supersedes_run_id: None,
    };
    assert!(run.validate().is_err());

    run.schema_version = SEARCH_RUN_SCHEMA_VERSION.to_owned();
    run.supersedes_run_id = Some("coll-1".to_owned());
    assert!(run.validate().is_err());

    run.supersedes_run_id = Some("prior-0".to_owned());
    if let Some(rcpt) = run.receipts.first_mut() {
        rcpt.run_id = "other-run".to_owned();
    }
    assert!(run.validate().is_err());

    let mut bad_record = valid_record();
    bad_record.schema_version = "wrong".to_owned();
    assert!(bad_record.validate().is_err());

    let mut bad_year = valid_record();
    bad_year.publication_year = Some(30_001);
    assert!(bad_year.validate().is_err());

    let mut empty_author = valid_record();
    empty_author.authors.push("  ".to_owned());
    assert!(empty_author.validate().is_err());

    let mut empty_other = valid_record();
    empty_other
        .identifiers
        .other
        .insert("ns".to_owned(), "  ".to_owned());
    assert!(empty_other.validate().is_err());

    // Transcript validation and mask checks without real hostnames or sensitive identifiers
    let request_bytes = b"GET /search?email=*** HTTP/1.1\r\nCookie: ****\r\n\r\n";
    let first_start = request_bytes
        .windows(3)
        .position(|w| w == b"***")
        .ok_or("missing email mask")?;
    let second_start = request_bytes
        .windows(4)
        .position(|w| w == b"****")
        .ok_or("missing cookie mask")?;
    let mut commitment = TlsTranscriptCommitment {
        protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
        server_name: "example.test".to_owned(),
        cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
        cert_chain_sha256: vec!["a".repeat(64)],
        request_commitment_sha256: sha256_hex(request_bytes),
        response_merkle_root_sha256: compute_response_merkle_root(&[b'z'; 9000]),
        timestamp_utc: "2026-04-30T00:00:00Z".to_owned(),
        notary_signature_hex: Some("f".repeat(128)),
        redacted_byte_ranges: vec![
            (first_start, first_start + 3),
            (second_start, second_start + 4),
        ],
    };
    commitment.verify_retained_bytes(request_bytes, &[b'z'; 9000])?;

    let mut bad_proto = commitment.clone();
    bad_proto.protocol_version = "wrong".to_owned();
    assert!(bad_proto.validate_commitment().is_err());

    let mut bad_server = commitment.clone();
    bad_server.server_name = "-bad.example.test".to_owned();
    assert!(bad_server.validate_commitment().is_err());

    let mut bad_sig = commitment.clone();
    bad_sig.notary_signature_hex = Some("zz".to_owned());
    assert!(bad_sig.validate_commitment().is_err());

    commitment.redacted_byte_ranges.clear();
    assert!(
        commitment
            .verify_retained_bytes(b"GET /search\xff HTTP/1.1\r\n\r\n", b"")
            .is_err()
    );
    assert!(
        commitment
            .verify_retained_bytes(b"GET //search HTTP/1.1\r\n\r\n", b"")
            .is_err()
    );
    assert!(
        commitment
            .verify_retained_bytes(b"GET /search HTTP/1.1\r\nBad Header: val\r\n\r\n", b"")
            .is_err()
    );

    Ok(())
}
