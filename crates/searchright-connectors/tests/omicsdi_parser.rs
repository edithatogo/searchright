//! Synthetic `OmicsDI` response tests; no live requests or patient metadata.
use evidence_search_contracts::{RecordKind, Validate};
use evidence_search_core::ProviderError;
use searchright_connectors::{OmicsDiRequest, parse_omicsdi_page};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn exact_query_and_page_index_are_encoded_on_fixed_https_host() -> TestResult {
    let endpoint = OmicsDiRequest {
        query: "Fabry AND methylation & other".to_owned(),
        offset: 20,
        page_size: 10,
    }
    .endpoint()?;
    assert_eq!(endpoint.scheme(), "https");
    assert_eq!(endpoint.host_str(), Some("www.omicsdi.org"));
    assert_eq!(endpoint.path(), "/ws/dataset/search");
    let pairs = endpoint
        .query_pairs()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        pairs.get("query").map(std::borrow::Cow::as_ref),
        Some("Fabry AND methylation & other")
    );
    assert_eq!(pairs.get("start").map(std::borrow::Cow::as_ref), Some("2"));
    assert_eq!(pairs.get("size").map(std::borrow::Cow::as_ref), Some("10"));
    assert!(
        OmicsDiRequest {
            query: "x".to_owned(),
            offset: 0,
            page_size: 101
        }
        .endpoint()
        .is_err()
    );
    Ok(())
}

#[test]
fn page_indices_follow_aligned_logical_offsets() -> TestResult {
    for (offset, expected) in [(0, "0"), (2, "1"), (4, "2")] {
        let request = OmicsDiRequest {
            query: "synthetic".to_owned(),
            offset,
            page_size: 2,
        };
        let endpoint = request.endpoint()?;
        assert_eq!(
            endpoint
                .query_pairs()
                .find(|(name, _)| name == "start")
                .map(|(_, value)| value.into_owned()),
            Some(expected.to_owned())
        );
    }
    assert!(
        OmicsDiRequest {
            query: "synthetic".to_owned(),
            offset: 1,
            page_size: 2,
        }
        .endpoint()
        .is_err()
    );
    Ok(())
}

#[test]
fn preserves_source_qualified_dataset_identity_and_only_allowlisted_metadata() -> TestResult {
    let page = parse_omicsdi_page(
        &json!({"count": 2, "datasets": [
            {"source": "geo", "id": "SYNTH1", "title": "Synthetic A", "organisms": [{"acc": "9606", "name": "Homo sapiens"}],
             "description": "private-shaped field", "keywords": ["not retained"], "url": "https://invalid.example/secret"},
            {"source": "pride", "id": "SYNTH1", "title": "Synthetic B"}
        ]}),
        0,
        2,
    )?;
    page.validate()?;
    let mut records = page.records.iter();
    let a = records.next().ok_or("missing A")?;
    let b = records.next().ok_or("missing B")?;
    assert_ne!(a.record_id, b.record_id);
    assert_eq!(a.kind, RecordKind::Dataset);
    assert_eq!(a.native_id, "SYNTH1");
    assert_eq!(a.provider_metadata.get("source"), Some(&json!("geo")));
    assert_eq!(
        a.provider_metadata.get("taxonomy_ids"),
        Some(&json!(["9606"]))
    );
    assert_eq!(b.provider_metadata.get("taxonomy_ids"), Some(&json!([])));
    assert!(a.abstract_text.is_none() && a.urls.is_empty() && a.authors.is_empty());
    assert!(!a.provider_metadata.to_string().contains("private-shaped"));
    assert!(!a.provider_metadata.to_string().contains("invalid.example"));
    assert_eq!(page.next_cursor, None);
    Ok(())
}

#[test]
fn rejects_duplicate_identity_incomplete_pages_and_bad_counts() -> TestResult {
    let row = json!({"source": "geo", "id": "SYNTH1", "title": "Synthetic"});
    for fixture in [
        json!({"count": 2, "datasets": [row, row]}),
        json!({"count": 3, "datasets": [row]}),
        json!({"count": "1", "datasets": [row]}),
        json!({"count": 1, "datasets": [{"source": "", "id": "SYNTH1", "title": "Synthetic"}]}),
        json!({"count": 1, "datasets": [{"source": "geo", "id": "", "title": "Synthetic"}]}),
        json!({"count": 1, "datasets": [{"source": "geo", "id": "SYNTH1"}]}),
    ] {
        assert!(parse_omicsdi_page(&fixture, 0, 2).is_err());
    }
    assert!(parse_omicsdi_page(&json!({"count": 0, "datasets": []}), 1, 2).is_err());
    assert!(parse_omicsdi_page(&json!({"count": 0, "datasets": []}), 0, 0).is_err());
    Ok(())
}

#[test]
fn pagination_advances_by_observed_rows_and_ends_exactly() -> TestResult {
    let a = json!({"source": "geo", "id": "SYNTH1", "title": "Synthetic A"});
    let b = json!({"source": "geo", "id": "SYNTH2", "title": "Synthetic B"});
    let c = json!({"source": "geo", "id": "SYNTH3", "title": "Synthetic C"});
    let first = parse_omicsdi_page(&json!({"count": 3, "datasets": [a, b]}), 0, 2)?;
    assert_eq!(first.next_cursor.as_deref(), Some("2"));
    assert_eq!(first.total_available, Some(3));
    let last = parse_omicsdi_page(&json!({"count": 3, "datasets": [c]}), 2, 2)?;
    assert_eq!(last.next_cursor, None);
    let empty = parse_omicsdi_page(&json!({"count": 0, "datasets": []}), 0, 2)?;
    assert_eq!(empty.total_available, Some(0));
    assert_eq!(empty.next_cursor, None);
    Ok(())
}

#[test]
fn literature_mirror_is_not_an_independent_dataset() -> TestResult {
    let page = parse_omicsdi_page(
        &json!({"count": 1, "datasets": [
            {"source": "biostudies-literature", "id": "S-EPMC12345", "title": "Synthetic mirror"}
        ]}),
        0,
        2,
    )?;
    page.validate()?;
    let record = page.records.first().ok_or("missing literature mirror")?;
    assert_eq!(
        record.kind,
        RecordKind::Other("omicsdi_literature_mirror".to_owned())
    );
    assert_eq!(
        record.provider_metadata.get("rights_status"),
        Some(&json!("unverified"))
    );
    Ok(())
}

#[test]
fn request_limits_reject_invalid_queries_without_changing_valid_text() -> TestResult {
    for query in [
        String::new(),
        " \t ".to_owned(),
        "synthetic\nquery".to_owned(),
        "x".repeat(16_385),
    ] {
        let request = OmicsDiRequest {
            query,
            offset: 0,
            page_size: 1,
        };
        assert!(matches!(
            request.endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
    }
    let query = "x".repeat(16_384);
    for page_size in [1, 100] {
        let endpoint = OmicsDiRequest {
            query: query.clone(),
            offset: 0,
            page_size,
        }
        .endpoint()?;
        assert_eq!(
            endpoint
                .query_pairs()
                .find(|(name, _)| name == "query")
                .map(|(_, value)| value.into_owned()),
            Some(query.clone())
        );
    }
    for page_size in [0, 101] {
        assert!(matches!(
            OmicsDiRequest {
                query: "synthetic".to_owned(),
                offset: 0,
                page_size
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
    }
    Ok(())
}

#[test]
fn malformed_envelopes_never_produce_a_successful_empty_page() {
    for payload in [
        json!(null),
        json!([]),
        json!({}),
        json!({"count": null, "datasets": []}),
        json!({"count": -1, "datasets": []}),
        json!({"count": 1.5, "datasets": []}),
        json!({"count": 0}),
        json!({"count": 0, "datasets": {}}),
        json!({"count": 0, "datasets": null}),
        json!({"count": 0, "datasets": [], "error": "synthetic"}),
        json!({"count": 1, "datasets": [null]}),
    ] {
        assert!(matches!(
            parse_omicsdi_page(&payload, 0, 2),
            Err(ProviderError::MalformedResponse { .. })
        ));
    }
}

#[test]
fn page_mismatch_diagnostics_expose_counters_without_response_text() -> TestResult {
    let payload = json!({"count": 3, "datasets": [
        {"source": "synthetic-private-marker", "id": "PRIVATE", "title": "private title marker"}
    ]});
    let Err(ProviderError::MalformedResponse {
        provider,
        format,
        message,
    }) = parse_omicsdi_page(&payload, 0, 2)
    else {
        return Err("incomplete page was accepted or misclassified".into());
    };
    assert_eq!(provider, "omicsdi");
    assert_eq!(format, "JSON");
    assert!(message.contains("count=3, offset=0, requested=2, returned=1"));
    assert!(!message.contains("private") && !message.contains("PRIVATE"));
    Ok(())
}

#[test]
fn terminal_pages_and_large_offsets_do_not_overflow_or_invent_a_cursor() -> TestResult {
    let row = json!({"source": "geo", "id": "SYNTH", "title": "Synthetic"});
    let page = parse_omicsdi_page(
        &json!({"count": u64::MAX, "datasets": [row]}),
        u64::MAX - 1,
        2,
    )?;
    assert_eq!(page.next_cursor, None);
    assert_eq!(page.total_available, Some(u64::MAX));
    let terminal = parse_omicsdi_page(&json!({"count": 2, "datasets": []}), 2, 2)?;
    assert_eq!(terminal.next_cursor, None);
    assert!(parse_omicsdi_page(&json!({"count": 0, "datasets": []}), u64::MAX, 2).is_err());
    assert!(parse_omicsdi_page(&json!({"count": 1, "datasets": [row, row]}), 0, 2).is_err());
    Ok(())
}

#[test]
fn source_qualified_identity_and_title_budgets_are_enforced() -> TestResult {
    for field in ["source", "id"] {
        for value in [
            json!(null),
            json!(42),
            json!(""),
            json!("invalid value"),
            json!("nonascii-é"),
            json!("x".repeat(129)),
        ] {
            let mut row = json!({"source": "geo", "id": "SYNTH", "title": "Synthetic"});
            *row.get_mut(field)
                .ok_or("synthetic identity field missing")? = value;
            assert!(parse_omicsdi_page(&json!({"count": 1, "datasets": [row]}), 0, 1).is_err());
        }
    }
    let page = parse_omicsdi_page(
        &json!({"count": 1, "datasets": [
            {"source": "x".repeat(128), "id": "SYNTH-_:.1", "title": "x".repeat(16_384)}
        ]}),
        0,
        1,
    )?;
    assert_eq!(page.records.len(), 1);
    assert!(
        parse_omicsdi_page(
            &json!({"count": 1, "datasets": [
                {"source": "geo", "id": "SYNTH", "title": "x".repeat(16_385)}
            ]}),
            0,
            1
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn taxonomy_is_allowlisted_sorted_and_deduplicated() -> TestResult {
    let page = parse_omicsdi_page(
        &json!({"count": 2, "datasets": [
            {"source": "geo", "id": "SYNTH1", "title": "Synthetic A", "organisms": [
                {"acc": "9606", "name": "not retained"}, {"acc": "10090"}, {"acc": "9606"}
            ]},
            {"source": "geo", "id": "SYNTH2", "title": "Synthetic B", "organisms": null}
        ]}),
        0,
        2,
    )?;
    let a = page.records.first().ok_or("missing first record")?;
    let b = page.records.get(1).ok_or("missing second record")?;
    assert_eq!(
        a.provider_metadata.get("taxonomy_ids"),
        Some(&json!(["10090", "9606"]))
    );
    assert_eq!(b.provider_metadata.get("taxonomy_ids"), Some(&json!([])));
    assert!(!a.provider_metadata.to_string().contains("not retained"));
    Ok(())
}

#[test]
fn blank_taxonomy_stays_unknown_without_label_or_title_inference() -> TestResult {
    for organisms in [
        json!([{"acc": "", "name": "Homo sapiens"}]),
        json!([{"acc": " \t", "name": "Homo sapiens"}]),
        json!([{"acc": "9606"}, {"acc": ""}]),
        json!([{"acc": ""}, {"acc": "9606"}]),
    ] {
        let page = parse_omicsdi_page(
            &json!({"count": 1, "datasets": [{
                "source": "geo", "id": "SYNTH", "title": "Human DNA methylation",
                "organisms": organisms
            }]}),
            0,
            1,
        )?;
        page.validate()?;
        let record = page.records.first().ok_or("missing record")?;
        assert_eq!(
            record.provider_metadata.get("taxonomy_ids"),
            Some(&json!([]))
        );
        assert!(record.provider_metadata.get("organism_label").is_none());
        assert!(
            !record
                .provider_metadata
                .to_string()
                .contains("Homo sapiens")
        );
        assert_eq!(
            record.provider_metadata.get("rights_status"),
            Some(&json!("unverified"))
        );
    }
    Ok(())
}

#[test]
fn missing_or_null_organism_field_remains_unknown() -> TestResult {
    for row in [
        json!({"source": "geo", "id": "SYNTH", "title": "Human methylation"}),
        json!({"source": "geo", "id": "SYNTH", "title": "Human methylation",
               "organisms": null}),
    ] {
        let page = parse_omicsdi_page(&json!({"count": 1, "datasets": [row]}), 0, 1)?;
        let record = page.records.first().ok_or("missing record")?;
        assert_eq!(
            record.provider_metadata.get("taxonomy_ids"),
            Some(&json!([]))
        );
        assert!(record.provider_metadata.get("organism_label").is_none());
    }
    Ok(())
}

#[test]
fn blank_accession_never_hides_a_malformed_other_organism() {
    for invalid in [
        json!({}),
        json!({"acc": null}),
        json!({"acc": 9606}),
        json!({"acc": "human"}),
        json!({"acc": "9606;10090"}),
        json!({"acc": "1".repeat(17)}),
    ] {
        for organisms in [json!([{"acc": ""}, invalid]), json!([invalid, {"acc": ""}])] {
            let payload = json!({"count": 1, "datasets": [{
                "source": "geo", "id": "SYNTH", "title": "Synthetic",
                "organisms": organisms
            }]});
            assert!(matches!(
                parse_omicsdi_page(&payload, 0, 1),
                Err(ProviderError::MalformedResponse { .. })
            ));
        }
    }
}

#[test]
fn malformed_taxonomy_cannot_be_normalized_into_valid_records() {
    for organisms in [
        json!({}),
        json!([{}]),
        json!([{"acc": 9606}]),
        json!([{"acc": "human"}]),
        json!([{"acc": "1".repeat(17)}]),
    ] {
        let payload = json!({"count": 1, "datasets": [
            {"source": "geo", "id": "SYNTH", "title": "Synthetic", "organisms": organisms}
        ]});
        assert!(matches!(
            parse_omicsdi_page(&payload, 0, 1),
            Err(ProviderError::MalformedResponse { .. })
        ));
    }
}

#[cfg(feature = "live")]
mod live_guards {
    use super::TestResult;
    use evidence_search_contracts::{
        CompiledStrategy, ExecutionPolicy, ProviderSupportLevel, SearchDialect, SearchRequest,
        TranslationFidelity,
    };
    use evidence_search_core::{ProviderError, ProviderMode, ProviderRegistry, SearchProvider};
    use searchright_connectors::{
        LiveProviderConfig, OMICSDI_ENDPOINT, OmicsDiProvider, register_mvp_live_providers,
        register_omicsdi_candidate,
    };

    fn request() -> SearchRequest {
        SearchRequest {
            review_id: "synthetic-review".to_owned(),
            run_id: "synthetic-run".to_owned(),
            strategy: CompiledStrategy {
                schema_version: evidence_search_contracts::COMPILED_STRATEGY_SCHEMA_VERSION
                    .to_owned(),
                strategy_id: "synthetic-strategy".to_owned(),
                dialect: SearchDialect::GenericBoolean,
                query: "synthetic".to_owned(),
                warnings: Vec::new(),
                fidelity: TranslationFidelity::Exact,
                review_required: false,
                loss_codes: Vec::new(),
                compilation_hash: "synthetic".to_owned(),
                compiler_version: "fixture".to_owned(),
            },
            cursor: None,
            page_size: 1,
            policy: ExecutionPolicy {
                live_enabled: false,
                max_records: 1,
                max_pages: 1,
                timeout_seconds: 5,
                total_timeout_seconds: Some(10),
                max_retries: 0,
                min_interval_ms: 0,
                retry_base_delay_ms: Some(100),
                retry_max_delay_ms: Some(1_000),
                max_response_bytes: Some(10_000),
                replay_enabled: false,
                cache_write_enabled: false,
            },
        }
    }

    #[test]
    fn candidate_requires_explicit_registration_and_remains_planned() -> TestResult {
        let mut registry = ProviderRegistry::new();
        register_mvp_live_providers(&mut registry, LiveProviderConfig::default())?;
        assert!(
            registry
                .manifests()
                .iter()
                .all(|manifest| manifest.provider_id != "omicsdi")
        );
        register_omicsdi_candidate(&mut registry)?;
        let manifest = OmicsDiProvider.manifest();
        assert_eq!(manifest.support_level, ProviderSupportLevel::Planned);
        assert_eq!(OmicsDiProvider.mode(), ProviderMode::Live);
        assert_eq!(
            OmicsDiProvider.endpoint_label().as_deref(),
            Some(OMICSDI_ENDPOINT)
        );
        assert!(
            matches!(register_omicsdi_candidate(&mut registry), Err(ProviderError::AlreadyRegistered(id)) if id == "omicsdi")
        );
        Ok(())
    }

    #[tokio::test]
    async fn disabled_live_access_is_rejected_before_request_parsing() {
        let mut request = request();
        request.cursor = Some("not-a-number".to_owned());
        assert!(
            matches!(OmicsDiProvider.execute_page(&request).await, Err(ProviderError::LiveDisabled(id)) if id == "omicsdi")
        );
    }

    #[tokio::test]
    async fn invalid_cursor_query_or_size_is_rejected_before_transport() {
        let mut request = request();
        request.policy.live_enabled = true;
        for cursor in ["invalid", "18446744073709551616"] {
            request.cursor = Some(cursor.to_owned());
            assert!(matches!(
                OmicsDiProvider.execute_page(&request).await,
                Err(ProviderError::InvalidRequest(_))
            ));
        }
        request.cursor = None;
        request.strategy.query = " ".to_owned();
        assert!(matches!(
            OmicsDiProvider.execute_page(&request).await,
            Err(ProviderError::InvalidRequest(_))
        ));
        request.strategy.query = "synthetic".to_owned();
        request.page_size = 0;
        assert!(matches!(
            OmicsDiProvider.execute_page(&request).await,
            Err(ProviderError::InvalidRequest(_))
        ));
    }
}
