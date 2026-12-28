//! Independent, synthetic known-answer checks for the Track 40.1 CSL identity boundary.
//!
//! Intentionally does not change the implementation or claim CSL schema,
//! source-rights, live-provider or downstream-consumer conformance.
//! Pinned digest inputs are tiny and independently calculated from the
//! documented domain prefix and canonical ASCII/UTF-8 payload bytes.

use std::collections::BTreeMap;

use searchright_contracts::{
    AffiliationSidecarEntry, BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION, BibliographicRecord,
    CSL_CORPUS_SIDECARS_SCHEMA_VERSION, CitationEdgeSidecarEntry, CitationEdgeStatus,
    ContractError, CslCorpusSidecars, ExecutionPolicy, FieldLossDisposition,
    IdentityReconciliationStatus, IdentitySidecarEntry, LineageSidecarEntry, RecordIdentifiers,
    RecordKind, RightsRedistributionStatus, RightsSidecarEntry, SOURCE_RECEIPT_SCHEMA_VERSION,
    SourceReceipt, SourceRecordSidecarEntry, Validate,
};
use searchright_interchange::InterchangeError;
use searchright_interchange::csl_corpus::{
    CslCorpusError, canonical_csl_bibliography, export_search_records_to_csl_corpus,
    verify_csl_corpus_sidecars,
};

#[test]
fn empty_bibliography_matches_independent_blake3_known_answer() -> Result<(), CslCorpusError> {
    let output = canonical_csl_bibliography("[]")?;
    assert!(output.references.is_empty());
    assert_eq!(
        output.revision,
        "blake3:bf238d126a29605d14feea5c9c4e7a572e349723defe8101cfc7df6c537247e5"
    );
    Ok(())
}

#[test]
fn minimal_bibliography_matches_independent_blake3_known_answer() -> Result<(), CslCorpusError> {
    // Hashed bytes: b"searchright/csl-bibliography/v1\n" followed by
    // b'[{"id":"a","type":"report"}]' (no terminator).
    let output = canonical_csl_bibliography(r#"[{"type":"report","id":"a"}]"#)?;
    assert_eq!(
        output.revision,
        "blake3:298900b34fce5da126e622698ac294be6041c535220e1bfc676f626d69510962"
    );
    assert_eq!(
        output.references,
        vec![serde_json::json!({"id": "a", "type": "report"})]
    );
    Ok(())
}

#[test]
fn unicode_and_control_escapes_have_stable_distinct_revisions() -> Result<(), CslCorpusError> {
    let escaped = canonical_csl_bibliography(
        r#"[{"type":"report","title":"Caf\u00e9\n\"review\"","id":"unicode"}]"#,
    )?;
    let literal = canonical_csl_bibliography(
        r#"[{"id":"unicode","title":"Café\n\"review\"","type":"report"}]"#,
    )?;
    assert_eq!(escaped, literal);
    assert_eq!(
        escaped.revision,
        "blake3:17823b33cd008aaa329f9c14eee4a02eb7f6748336aacc1ada7356f06550517e"
    );
    assert_eq!(
        escaped.references,
        vec![serde_json::json!({"id":"unicode","title":"Caf\u{e9}\n\"review\"","type":"report"})]
    );

    // Preserve decomposed Unicode; the identity boundary does not normalise text.
    let decomposed = canonical_csl_bibliography(
        r#"[{"id":"unicode","title":"Cafe\u0301\n\"review\"","type":"report"}]"#,
    )?;
    assert_eq!(
        decomposed.revision,
        "blake3:eec6ef72a9188fc50aacc1ceeeec9ae2618cf21781abb61ce935b158471f2301"
    );
    assert_ne!(escaped.revision, decomposed.revision);
    assert_eq!(
        decomposed.references,
        vec![serde_json::json!({"id":"unicode","title":"Cafe\u{301}\n\"review\"","type":"report"})]
    );
    Ok(())
}

#[test]
fn nested_order_invariance_preserves_fields() -> Result<(), CslCorpusError> {
    let first = r#"[{"type":"report","id":"z","custom":{"beta":2,"alpha":1},"author":[{"given":"Ana","family":"Lee"},{"literal":"Collective"}]},{"id":"a","type":"article-journal","issued":{"date-parts":[[2025,3,7]]}}]"#;
    let second = r#"[{"issued":{"date-parts":[[2025,3,7]]},"type":"article-journal","id":"a"},{"author":[{"family":"Lee","given":"Ana"},{"literal":"Collective"}],"custom":{"alpha":1,"beta":2},"id":"z","type":"report"}]"#;
    let a = canonical_csl_bibliography(first)?;
    let b = canonical_csl_bibliography(second)?;
    assert_eq!(a.revision, b.revision);
    assert_eq!(a.references, b.references);
    assert_eq!(
        a.references,
        vec![
            serde_json::json!({"id":"a","type":"article-journal","issued":{"date-parts":[[2025,3,7]]}}),
            serde_json::json!({"id":"z","type":"report","custom":{"alpha":1,"beta":2},"author":[{"family":"Lee","given":"Ana"},{"literal":"Collective"}]})
        ]
    );
    Ok(())
}

#[test]
fn nested_array_order_is_part_of_bibliography_revision() -> Result<(), CslCorpusError> {
    let one = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","author":[{"family":"Lee"},{"family":"Doe"}]}]"#,
    )?;
    let reversed = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","author":[{"family":"Doe"},{"family":"Lee"}]}]"#,
    )?;
    assert_ne!(one.revision, reversed.revision);
    Ok(())
}

#[test]
fn malformed_identity_errors_have_precise_second_item_index() {
    assert!(matches!(
        canonical_csl_bibliography(r#"[{"id":"ok","type":"report"},{"id":7,"type":"report"}]"#),
        Err(CslCorpusError::InvalidId(1))
    ));
    assert!(matches!(
        canonical_csl_bibliography(r#"[{"id":"ok","type":"report"},{"id":"next","type":null}]"#),
        Err(CslCorpusError::InvalidType(1))
    ));
    assert!(matches!(
        canonical_csl_bibliography(r#"[{"id":"ok","type":"report"},{"id":"ok","type":"article-journal"}]"#),
        Err(CslCorpusError::DuplicateId(id)) if id == "ok"
    ));
    assert!(matches!(
        canonical_csl_bibliography(r#"[{"id":"ok","type":"report"},false]"#),
        Err(CslCorpusError::NotObject(1))
    ));
}

#[test]
fn full_schema_validation_is_not_claimed() -> Result<(), CslCorpusError> {
    let output = canonical_csl_bibliography(r#"[{"id":"a","type":"synthetic-unsupported-type"}]"#)?;
    assert_eq!(
        output.references,
        vec![serde_json::json!({"id": "a", "type": "synthetic-unsupported-type"})]
    );
    Ok(())
}

#[test]
fn duplicate_members_are_rejected_before_canonicalisation() {
    for input in [
        r#"[{"id":"a","id":"b","type":"report"}]"#,
        r#"[{"id":"a","type":"report","type":"article-journal"}]"#,
        r#"[{"id":"a","type":"report","title":"first","title":"second"}]"#,
        r#"[{"id":"a","type":"report","custom":{"source_id":"first","source_id":"second"}}]"#,
        r#"[{"id":"a","type":"report","author":[{"family":"first","family":"second"}]}]"#,
        r#"[{"id":"a","\u0069d":"b","type":"report"}]"#,
    ] {
        let result = canonical_csl_bibliography(input);
        assert!(
            matches!(result, Err(CslCorpusError::Json(ref error)) if error.to_string().contains("duplicate JSON member"))
        );
    }
}

#[test]
fn duplicate_member_errors_do_not_disclose_the_member_name() {
    let result = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","custom":{"private-person":"first","private-person":"second"}}]"#,
    );
    assert!(
        matches!(result, Err(CslCorpusError::Json(ref error)) if !error.to_string().contains("private-person"))
    );
}

#[test]
fn members_in_distinct_objects_remain_valid() -> Result<(), CslCorpusError> {
    let output = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","custom":{"x":1}},{"id":"b","type":"report","custom":{"x":2}}]"#,
    )?;
    assert_eq!(output.references.len(), 2);
    Ok(())
}

#[test]
fn numbers_outside_exact_integer_profile_are_rejected() {
    for token in [
        "1.0",
        "1e0",
        "0.123456789012345678901",
        "18446744073709551616",
        "-9223372036854775809",
        "-0",
        "-0.0",
    ] {
        let input = format!(r#"[{{"id":"a","type":"report","custom":{{"value":{token}}}}}]"#);
        assert!(matches!(
            canonical_csl_bibliography(&input),
            Err(CslCorpusError::Json(_))
        ));
    }
}

#[test]
fn exact_large_integer_metadata_is_preserved_without_f64_conversion() -> Result<(), CslCorpusError>
{
    let output = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","custom":{"low":-9223372036854775808,"high":18446744073709551615,"above_f64":9007199254740993}}]"#,
    )?;
    assert_eq!(
        serde_json::to_string(&output.references)?,
        r#"[{"custom":{"above_f64":9007199254740993,"high":18446744073709551615,"low":-9223372036854775808},"id":"a","type":"report"}]"#,
    );
    let neighbour = canonical_csl_bibliography(
        r#"[{"id":"a","type":"report","custom":{"low":-9223372036854775808,"high":18446744073709551615,"above_f64":9007199254740992}}]"#,
    )?;
    assert_ne!(output.revision, neighbour.revision);
    Ok(())
}

fn load_example_sidecars() -> Result<CslCorpusSidecars, CslCorpusError> {
    Ok(serde_json::from_str(include_str!(
        "../../../contracts/examples/csl-corpus-sidecars.json"
    ))?)
}

fn assert_blake3_digest(digest: &str) {
    assert!(
        digest.starts_with("blake3:"),
        "expected blake3 prefix, got {digest}"
    );
    assert_eq!(digest.len(), 71, "expected 71-char blake3 digest: {digest}");
}

#[test]
fn sidecar_example_fixture_verifies_with_deterministic_blake3_digests() -> Result<(), CslCorpusError>
{
    let bib = canonical_csl_bibliography(r#"[{"id":"a","type":"report"}]"#)?;
    let sidecars = load_example_sidecars()?;

    let bundle = verify_csl_corpus_sidecars(&bib, &sidecars)?;
    let repeated = verify_csl_corpus_sidecars(&bib, &sidecars)?;

    assert_eq!(bundle, repeated);
    assert_eq!(bundle.corpus_id, "corpus-synthetic-001");
    assert_eq!(bundle.bibliography_revision, bib.revision);
    assert_blake3_digest(&bundle.corpus_revision);
    assert_blake3_digest(&bundle.sidecar_digests.rights);
    assert_blake3_digest(&bundle.sidecar_digests.lineage);
    assert_blake3_digest(&bundle.sidecar_digests.source_records);
    assert_blake3_digest(&bundle.sidecar_digests.citation_edges);
    assert_blake3_digest(&bundle.sidecar_digests.affiliations);
    assert_blake3_digest(&bundle.sidecar_digests.identities);
    assert_eq!(
        bundle.corpus_revision,
        "blake3:c6b6b1e0a8a2340753cd3ce8201dba5bd296bbe82e923d9ba1c0a1eb2ff14cd6"
    );
    Ok(())
}

#[test]
fn sidecar_entry_permutation_does_not_change_digests_or_corpus_revision()
-> Result<(), CslCorpusError> {
    let bib =
        canonical_csl_bibliography(r#"[{"id":"a","type":"report"},{"id":"b","type":"report"}]"#)?;
    let mut forward = load_example_sidecars()?;
    forward.bibliography_revision.clone_from(&bib.revision);
    forward.rights.push(RightsSidecarEntry {
        csl_id: "b".to_owned(),
        source_observation_id: "obs-synthetic-002".to_owned(),
        redistribution_status: RightsRedistributionStatus::Restricted,
        licence_expression: None,
        access_partition: "restricted-synthetic".to_owned(),
        full_text_retained: false,
        policy_note: Some("Second fixture entry.".to_owned()),
    });
    forward.lineage.push(LineageSidecarEntry {
        csl_id: "b".to_owned(),
        field_path: "/id".to_owned(),
        source_observation_id: "obs-synthetic-002".to_owned(),
        run_id: "run-synthetic-001".to_owned(),
        attempt_id: "attempt-synthetic-002".to_owned(),
        provider_id: "synthetic-fixture".to_owned(),
        captured_at: "2026-12-27T01:00:00Z".to_owned(),
        transform_note: Some("copied id".to_owned()),
    });
    forward.source_records.push(SourceRecordSidecarEntry {
        csl_id: "b".to_owned(),
        source_observation_id: "obs-synthetic-002".to_owned(),
        source_receipt_id: "rcpt-synthetic-002".to_owned(),
        provider_id: "synthetic-fixture".to_owned(),
        native_id: "syn-0002".to_owned(),
        raw_payload_digest:
            "blake3:1111111111111111111111111111111111111111111111111111111111111111".to_owned(),
        media_type: "application/json".to_owned(),
        is_live_observation: false,
    });
    forward.citation_edges.push(CitationEdgeSidecarEntry {
        citing_csl_id: "b".to_owned(),
        cited_csl_id: Some("a".to_owned()),
        cited_external_id: None,
        source_observation_id: "obs-synthetic-002".to_owned(),
        status: CitationEdgeStatus::Observed,
    });
    forward.affiliations.push(AffiliationSidecarEntry {
        csl_id: "b".to_owned(),
        author_index: 0,
        author_surface: "Babbage, Charles".to_owned(),
        institution_name: "Difference Engine Lab".to_owned(),
        ror_id: None,
        orcid: None,
        country_code: Some("GB".to_owned()),
        source_observation_id: "obs-synthetic-002".to_owned(),
    });
    forward.identities.push(IdentitySidecarEntry {
        csl_id: "b".to_owned(),
        source_system: "synthetic-fixture".to_owned(),
        external_id: "syn-0002".to_owned(),
        reconciliation_owner: "searchright_local".to_owned(),
        status: IdentityReconciliationStatus::Exact,
    });

    let mut reversed = forward.clone();
    reversed.rights.reverse();
    reversed.lineage.reverse();
    reversed.source_records.reverse();
    reversed.citation_edges.reverse();
    reversed.affiliations.reverse();
    reversed.identities.reverse();

    let bundle_forward = verify_csl_corpus_sidecars(&bib, &forward)?;
    let bundle_reversed = verify_csl_corpus_sidecars(&bib, &reversed)?;
    assert_eq!(
        bundle_forward.sidecar_digests,
        bundle_reversed.sidecar_digests
    );
    assert_eq!(
        bundle_forward.corpus_revision,
        bundle_reversed.corpus_revision
    );
    Ok(())
}

#[test]
fn citation_edge_internal_target_must_exist_in_bibliography() -> Result<(), CslCorpusError> {
    let one_item_bib = canonical_csl_bibliography(r#"[{"id":"a","type":"report"}]"#)?;
    let two_item_bib =
        canonical_csl_bibliography(r#"[{"id":"a","type":"report"},{"id":"b","type":"report"}]"#)?;

    let mut sidecars = load_example_sidecars()?;
    sidecars
        .bibliography_revision
        .clone_from(&two_item_bib.revision);
    sidecars.citation_edges.push(CitationEdgeSidecarEntry {
        citing_csl_id: "a".to_owned(),
        cited_csl_id: Some("b".to_owned()),
        cited_external_id: None,
        source_observation_id: "obs-synthetic-001".to_owned(),
        status: CitationEdgeStatus::Observed,
    });
    assert!(verify_csl_corpus_sidecars(&two_item_bib, &sidecars).is_ok());

    let mut missing_from_one_item = sidecars.clone();
    missing_from_one_item
        .bibliography_revision
        .clone_from(&one_item_bib.revision);
    assert!(matches!(
        verify_csl_corpus_sidecars(&one_item_bib, &missing_from_one_item),
        Err(CslCorpusError::OrphanedSidecar {
            kind: "citation_edges"
        })
    ));

    let mut missing_target = sidecars;
    if let Some(edge) = missing_target.citation_edges.get_mut(1) {
        edge.cited_csl_id = Some("missing".to_owned());
    }
    let err = verify_csl_corpus_sidecars(&two_item_bib, &missing_target);
    assert!(matches!(
        err,
        Err(CslCorpusError::OrphanedSidecar {
            kind: "citation_edges"
        })
    ));
    Ok(())
}

#[test]
fn orphaned_sidecars_across_all_sections_are_rejected_and_redacted() -> Result<(), CslCorpusError> {
    let bib = canonical_csl_bibliography(r#"[{"id":"a","type":"report"}]"#)?;
    let base = load_example_sidecars()?;
    let secret_missing_id = "secret-missing-csl-id";

    let mut bad_rights = base.clone();
    if let Some(entry) = bad_rights.rights.first_mut() {
        entry.csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_rights)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar { kind: "rights" }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_lineage = base.clone();
    if let Some(entry) = bad_lineage.lineage.first_mut() {
        entry.csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_lineage)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar { kind: "lineage" }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_source_records = base.clone();
    if let Some(entry) = bad_source_records.source_records.first_mut() {
        entry.csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_source_records)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar {
            kind: "source_records"
        }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_citing = base.clone();
    if let Some(entry) = bad_citing.citation_edges.first_mut() {
        entry.citing_csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_citing)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar {
            kind: "citation_edges"
        }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_cited = base.clone();
    if let Some(entry) = bad_cited.citation_edges.first_mut() {
        entry.cited_csl_id = Some(secret_missing_id.to_owned());
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_cited)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar {
            kind: "citation_edges"
        }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_affiliations = base.clone();
    if let Some(entry) = bad_affiliations.affiliations.first_mut() {
        entry.csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_affiliations)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar {
            kind: "affiliations"
        }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    let mut bad_identities = base;
    if let Some(entry) = bad_identities.identities.first_mut() {
        entry.csl_id = secret_missing_id.to_owned();
    }
    let err = verify_csl_corpus_sidecars(&bib, &bad_identities)
        .err()
        .ok_or(CslCorpusError::NotArray)?;
    assert!(matches!(
        err,
        CslCorpusError::OrphanedSidecar { kind: "identities" }
    ));
    assert!(!err.to_string().contains(secret_missing_id));

    Ok(())
}

#[test]
fn sidecar_verification_rejects_revision_mismatch_and_canonical_writes()
-> Result<(), CslCorpusError> {
    let bib = canonical_csl_bibliography(r#"[{"id":"a","type":"report"}]"#)?;

    let mut mismatched = load_example_sidecars()?;
    mismatched.bibliography_revision =
        "blake3:0000000000000000000000000000000000000000000000000000000000000000".to_owned();
    assert!(matches!(
        verify_csl_corpus_sidecars(&bib, &mismatched),
        Err(CslCorpusError::BibliographyRevisionMismatch { expected, actual })
            if expected == bib.revision
                && actual == "blake3:0000000000000000000000000000000000000000000000000000000000000000"
    ));

    let mut canonical_write = load_example_sidecars()?;
    canonical_write.canonical_write_permitted = true;
    assert!(matches!(
        verify_csl_corpus_sidecars(&bib, &canonical_write),
        Err(CslCorpusError::Contract(ContractError::Invariant(_)))
    ));

    Ok(())
}

fn fixture_source_receipt(receipt_id: &str) -> SourceReceipt {
    SourceReceipt {
        schema_version: SOURCE_RECEIPT_SCHEMA_VERSION.to_owned(),
        receipt_id: receipt_id.to_owned(),
        review_id: "review-38-5".to_owned(),
        run_id: "run-38-5".to_owned(),
        provider_id: "pubmed".to_owned(),
        source_label: "PubMed".to_owned(),
        strategy_id: "strategy-38-5".to_owned(),
        query_hash: "blake3:2222222222222222222222222222222222222222222222222222222222222222"
            .to_owned(),
        executed_at: "2026-12-28T00:00:00Z".to_owned(),
        records_retrieved: 2,
        pages_retrieved: 1,
        execution_mode: "fixture".to_owned(),
        endpoint: Some("https://example.org/synthetic-source/search".to_owned()),
        policy: ExecutionPolicy {
            live_enabled: false,
            max_records: 100,
            max_pages: 5,
            timeout_seconds: 10,
            total_timeout_seconds: Some(30),
            max_retries: 1,
            min_interval_ms: 350,
            retry_base_delay_ms: Some(100),
            retry_max_delay_ms: Some(1000),
            max_response_bytes: Some(1_048_576),
            replay_enabled: true,
            cache_write_enabled: false,
        },
        provider_version: "1.0.0".to_owned(),
        compiler_version: "1.0.0".to_owned(),
        result_digest: "blake3:3333333333333333333333333333333333333333333333333333333333333333"
            .to_owned(),
        cache_hits: 0,
        cache_writes: 0,
        warnings: Vec::new(),
    }
}

fn fixture_bibliographic_record(
    record_id: &str,
    source_receipt_id: &str,
    native_id: &str,
    title: &str,
) -> BibliographicRecord {
    BibliographicRecord {
        schema_version: BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: record_id.to_owned(),
        source_receipt_id: source_receipt_id.to_owned(),
        native_id: native_id.to_owned(),
        kind: RecordKind::JournalArticle,
        identifiers: RecordIdentifiers {
            doi: Some(format!("10.1000/{native_id}")),
            pmid: Some("123456".to_owned()),
            ..RecordIdentifiers::default()
        },
        title: title.to_owned(),
        abstract_text: Some("Synthetic abstract for Track 38.5.".to_owned()),
        authors: vec!["Doe, Jane".to_owned()],
        container_title: Some("Journal of Evidence Synthesis".to_owned()),
        publication_year: Some(2026),
        publication_date: None,
        languages: Vec::new(),
        subjects: Vec::new(),
        urls: Vec::new(),
        provider_metadata: serde_json::Value::Null,
    }
}

#[test]
fn export_search_records_to_csl_corpus_preserves_every_record_and_emits_loss_receipts()
-> Result<(), CslCorpusError> {
    let receipt = fixture_source_receipt("rcpt-38-5");
    let clean_record = fixture_bibliographic_record(
        "rec-100",
        "rcpt-38-5",
        "pmid-100",
        "Minimal preserved record",
    );

    let mut lossy_record = fixture_bibliographic_record(
        "rec-200",
        "rcpt-38-5",
        "pmid-200",
        "Rich record with unprojected fields",
    );
    lossy_record.subjects = vec!["Systematic Reviews".to_owned()];
    lossy_record.identifiers.pmcid = Some("PMC200".to_owned());
    lossy_record.identifiers.openalex = Some("W200".to_owned());
    lossy_record.identifiers.trial_registration = Some("NCT00000200".to_owned());
    lossy_record.identifiers.other = BTreeMap::from([("embase".to_owned(), "EMB-200".to_owned())]);
    lossy_record.urls = vec![
        "https://example.org/200".to_owned(),
        "https://example.org/200.pdf".to_owned(),
    ];
    lossy_record.languages = vec!["eng".to_owned(), "fra".to_owned()];
    lossy_record.publication_date = Some("2026-04-15".to_owned());
    lossy_record.provider_metadata = serde_json::json!({"pmid": 200, "mesh_count": 3});

    let exported = export_search_records_to_csl_corpus(
        "corpus-38-5",
        &receipt,
        &[lossy_record.clone(), clean_record.clone()],
        "run-38-5",
        "attempt-1",
        false,
    )?;
    let reordered = export_search_records_to_csl_corpus(
        "corpus-38-5",
        &receipt,
        &[clean_record, lossy_record.clone()],
        "run-38-5",
        "attempt-1",
        false,
    )?;
    assert_eq!(exported, reordered);

    assert_eq!(exported.dropped_source_records, 0);
    assert_eq!(exported.bibliography.references.len(), 2);
    assert_eq!(
        exported
            .bibliography
            .references
            .first()
            .and_then(|item| item.get("id"))
            .and_then(serde_json::Value::as_str),
        Some("pmid-100")
    );
    assert_eq!(
        exported
            .bibliography
            .references
            .get(1)
            .and_then(|item| item.get("id"))
            .and_then(serde_json::Value::as_str),
        Some("pmid-200")
    );

    assert_eq!(
        exported.sidecars.schema_version,
        CSL_CORPUS_SIDECARS_SCHEMA_VERSION
    );
    assert_eq!(exported.sidecars.corpus_id, "corpus-38-5");
    assert_eq!(
        exported.sidecars.bibliography_revision,
        exported.bibliography.revision
    );
    assert!(!exported.sidecars.canonical_write_permitted);
    assert_eq!(exported.sidecars.source_records.len(), 2);
    assert_eq!(exported.sidecars.lineage.len(), 2);
    assert_eq!(exported.sidecars.rights.len(), 2);
    assert_eq!(exported.sidecars.identities.len(), 2);
    assert!(exported.sidecars.citation_edges.is_empty());
    assert!(exported.sidecars.affiliations.is_empty());

    for entry in &exported.sidecars.rights {
        assert_eq!(
            entry.redistribution_status,
            RightsRedistributionStatus::ReviewRequired
        );
        assert_eq!(entry.access_partition, "provider:pubmed");
        assert!(!entry.full_text_retained);
        assert!(entry.licence_expression.is_none());
    }
    for entry in &exported.sidecars.identities {
        assert_eq!(entry.source_system, "pubmed");
        assert_eq!(entry.reconciliation_owner, "searchright_local");
        assert_eq!(entry.status, IdentityReconciliationStatus::Unverified);
    }

    let mut sorted_lossy = serde_json::to_value(&lossy_record)?;
    sorted_lossy.sort_all_objects();
    let expected_digest = format!(
        "blake3:{}",
        blake3::hash(&serde_json::to_vec(&sorted_lossy)?).to_hex()
    );
    let lossy_source_entry = exported
        .sidecars
        .source_records
        .iter()
        .find(|entry| entry.csl_id == "pmid-200")
        .ok_or(CslCorpusError::DroppedSourceRecords)?;
    assert_eq!(
        lossy_source_entry.source_observation_id,
        "rcpt-38-5:rec-200"
    );
    assert_eq!(
        lossy_source_entry.media_type,
        "application/vnd.searchright.bibliographic-record+json"
    );
    assert!(!lossy_source_entry.is_live_observation);
    assert_eq!(lossy_source_entry.raw_payload_digest, expected_digest);

    assert_eq!(
        verify_csl_corpus_sidecars(&exported.bibliography, &exported.sidecars)?,
        exported.bundle_revision
    );

    assert!(exported.losses.iter().all(|loss| loss.csl_id == "pmid-200"));
    for loss in &exported.losses {
        loss.validate()?;
    }
    let actual_losses: Vec<(&str, &FieldLossDisposition)> = exported
        .losses
        .iter()
        .map(|loss| (loss.field_path.as_str(), &loss.disposition))
        .collect();
    assert_eq!(
        actual_losses,
        vec![
            ("/subjects", &FieldLossDisposition::Omitted),
            ("/identifiers/pmcid", &FieldLossDisposition::Omitted),
            ("/identifiers/openalex", &FieldLossDisposition::Omitted),
            (
                "/identifiers/trial_registration",
                &FieldLossDisposition::Omitted
            ),
            ("/identifiers/other", &FieldLossDisposition::Omitted),
            ("/urls", &FieldLossDisposition::Truncated),
            ("/languages", &FieldLossDisposition::Truncated),
            ("/publication_date", &FieldLossDisposition::Omitted),
            ("/provider_metadata", &FieldLossDisposition::Omitted),
        ]
    );

    let roundtrip: searchright_interchange::csl_corpus::SourceCslExportResult =
        serde_json::from_str(&serde_json::to_string(&exported)?)?;
    assert_eq!(roundtrip, exported);

    Ok(())
}

#[test]
fn export_search_records_to_csl_corpus_rejects_mismatched_source_receipt()
-> Result<(), CslCorpusError> {
    let secret_receipt_id = "secret-receipt-id-001";
    let secret_record_receipt_id = "secret-other-receipt-999";
    let receipt = fixture_source_receipt(secret_receipt_id);
    let record = fixture_bibliographic_record(
        "rec-mismatch",
        secret_record_receipt_id,
        "pmid-mismatch",
        "Mismatched receipt record",
    );

    let err = export_search_records_to_csl_corpus(
        "corpus-mismatch",
        &receipt,
        &[record],
        "run-38-5",
        "attempt-1",
        false,
    )
    .err()
    .ok_or(CslCorpusError::DroppedSourceRecords)?;

    assert!(matches!(err, CslCorpusError::SourceReceiptMismatch));
    assert!(!err.to_string().contains(secret_receipt_id));
    assert!(!err.to_string().contains(secret_record_receipt_id));
    Ok(())
}

#[test]
fn export_search_records_to_csl_corpus_rejects_duplicate_native_ids() -> Result<(), CslCorpusError>
{
    let receipt = fixture_source_receipt("rcpt-dup");
    let first = fixture_bibliographic_record(
        "rec-1",
        "rcpt-dup",
        "dup-native-1",
        "First duplicate native id record",
    );
    let second = fixture_bibliographic_record(
        "rec-2",
        "rcpt-dup",
        "dup-native-1",
        "Second duplicate native id record",
    );

    let err = export_search_records_to_csl_corpus(
        "corpus-dup",
        &receipt,
        &[first, second],
        "run-38-5",
        "attempt-1",
        false,
    )
    .err()
    .ok_or(CslCorpusError::DroppedSourceRecords)?;

    assert!(matches!(
        err,
        CslCorpusError::Interchange(InterchangeError::DuplicateCslId(id)) if id == "dup-native-1"
    ));
    Ok(())
}
