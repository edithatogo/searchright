//! Offline two-source pagination, retry/failure-mode, and redaction tests for
//! PubMed and Europe PMC.
//!
//! Async runtime execution tests require `feature = "live"` (which supplies
//! `tokio`), while parser, endpoint, retained-request, and header-redaction
//! tests run under both default features and `--all-features`.

use std::collections::BTreeMap;

use evidence_search_contracts::Validate;
use searchright_connectors::{
    EuropePmcRequest, PubMedSearchRequest, PubMedSummaryRequest, parse_europe_pmc_page,
    parse_pubmed_summary_page, redact_request_headers,
};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn redact_request_headers_masks_sensitive_values_case_insensitively() {
    let headers = BTreeMap::from([
        ("Authorization".to_owned(), "Bearer top-secret".to_owned()),
        (
            "Proxy-Authorization".to_owned(),
            "Basic c2VjcmV0OnBhc3M=".to_owned(),
        ),
        ("X-API-Key".to_owned(), "ncbi-secret-key".to_owned()),
        ("api-key".to_owned(), "alt-secret-key".to_owned()),
        ("Cookie".to_owned(), "session=cookie-secret".to_owned()),
        (
            "SET-COOKIE".to_owned(),
            "session=set-cookie-secret; HttpOnly".to_owned(),
        ),
        ("Accept".to_owned(), "application/json".to_owned()),
        ("User-Agent".to_owned(), "searchright/0.1".to_owned()),
    ]);

    let redacted = redact_request_headers(&headers);

    for sensitive in [
        "Authorization",
        "Proxy-Authorization",
        "X-API-Key",
        "api-key",
        "Cookie",
        "SET-COOKIE",
    ] {
        assert_eq!(
            redacted.get(sensitive).map(String::as_str),
            Some("[REDACTED]")
        );
    }
    assert_eq!(
        redacted.get("Accept").map(String::as_str),
        Some("application/json")
    );
    assert_eq!(
        redacted.get("User-Agent").map(String::as_str),
        Some("searchright/0.1")
    );
    for secret in [
        "top-secret",
        "c2VjcmV0OnBhc3M=",
        "ncbi-secret-key",
        "alt-secret-key",
        "cookie-secret",
        "set-cookie-secret",
    ] {
        assert!(
            redacted.values().all(|value| !value.contains(secret)),
            "secret `{secret}` leaked in redacted headers"
        );
    }
}

#[test]
fn pubmed_canonical_retained_requests_omit_email_and_api_key() -> TestResult {
    let search = PubMedSearchRequest {
        query: "asthma AND biologic".to_owned(),
        page_size: 2,
        offset: 0,
        tool: Some("searchright".to_owned()),
        email: Some("reviewer@example.org".to_owned()),
    };
    let search_url = search.endpoint()?;
    assert!(search_url.as_str().contains("email=reviewer%40example.org"));
    let search_retained = search.canonical_retained_request()?;
    assert!(search_retained.starts_with("GET /entrez/eutils/esearch.fcgi?"));
    assert!(search_retained.ends_with(" HTTP/1.1\r\nHost: eutils.ncbi.nlm.nih.gov\r\n\r\n"));
    assert!(search_retained.contains("retstart=0"));
    assert!(search_retained.contains("tool=searchright"));
    assert!(!search_retained.contains("reviewer@example.org"));
    assert!(!search_retained.contains("reviewer%40example.org"));
    assert!(!search_retained.contains("email="));
    assert!(!search_retained.contains("api_key="));

    let summary = PubMedSummaryRequest {
        pmids: vec!["1001".to_owned(), "1002".to_owned()],
        tool: Some("searchright".to_owned()),
        email: Some("reviewer@example.org".to_owned()),
    };
    let summary_url = summary.endpoint()?;
    assert!(
        summary_url
            .as_str()
            .contains("email=reviewer%40example.org")
    );
    let summary_retained = summary.canonical_retained_request()?;
    assert!(summary_retained.starts_with("GET /entrez/eutils/esummary.fcgi?"));
    assert!(summary_retained.ends_with(" HTTP/1.1\r\nHost: eutils.ncbi.nlm.nih.gov\r\n\r\n"));
    assert!(summary_retained.contains("id=1001%2C1002"));
    assert!(summary_retained.contains("tool=searchright"));
    assert!(!summary_retained.contains("reviewer@example.org"));
    assert!(!summary_retained.contains("reviewer%40example.org"));
    assert!(!summary_retained.contains("email="));
    assert!(!summary_retained.contains("api_key="));
    Ok(())
}

#[test]
fn two_source_page_parsers_and_endpoints_handle_cursors_offline() -> TestResult {
    let first_pubmed_ep = PubMedSearchRequest {
        query: "asthma".to_owned(),
        page_size: 2,
        offset: 0,
        tool: None,
        email: None,
    }
    .endpoint()?;
    let second_pubmed_ep = PubMedSearchRequest {
        query: "asthma".to_owned(),
        page_size: 2,
        offset: 2,
        tool: None,
        email: None,
    }
    .endpoint()?;
    assert!(first_pubmed_ep.as_str().contains("retstart=0"));
    assert!(second_pubmed_ep.as_str().contains("retstart=2"));

    let pubmed_page_1 = parse_pubmed_summary_page(&json!({
        "result": {
            "uids": ["1001", "1002"],
            "1001": {"uid": "1001", "title": "PubMed Page 1 Record A"},
            "1002": {"uid": "1002", "title": "PubMed Page 1 Record B"}
        }
    }))?;
    pubmed_page_1.validate()?;
    assert_eq!(pubmed_page_1.records.len(), 2);

    let first_epmc_ep = EuropePmcRequest {
        query: "asthma".to_owned(),
        page_size: 2,
        cursor_mark: None,
    }
    .endpoint()?;
    let second_epmc_ep = EuropePmcRequest {
        query: "asthma".to_owned(),
        page_size: 2,
        cursor_mark: Some("AoIIPage2".to_owned()),
    }
    .endpoint()?;
    assert!(!first_epmc_ep.as_str().contains("cursorMark="));
    assert!(second_epmc_ep.as_str().contains("cursorMark=AoIIPage2"));

    let epmc_page_1 = parse_europe_pmc_page(&json!({
        "hitCount": 3,
        "nextCursorMark": "AoIIPage2",
        "resultList": {
            "result": [
                {"source": "MED", "id": "2001", "pmid": "2001", "title": "Europe PMC Page 1 A"},
                {"source": "MED", "id": "2002", "pmid": "2002", "title": "Europe PMC Page 1 B"}
            ]
        }
    }))?;
    epmc_page_1.validate()?;
    assert_eq!(epmc_page_1.next_cursor.as_deref(), Some("AoIIPage2"));
    assert_eq!(epmc_page_1.records.len(), 2);
    Ok(())
}

#[cfg(feature = "live")]
mod runtime_paging {
    use std::{
        collections::{BTreeMap, VecDeque},
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use async_trait::async_trait;
    use evidence_search_contracts::{
        CompiledStrategy, ExecutionPolicy, ProviderCapability, ProviderManifest, ProviderPage,
        ProviderSupportLevel, SearchDialect, SearchRequest, TranslationFidelity, Validate,
    };
    use evidence_search_core::{
        ProviderError, ProviderMode, ProviderRegistry, SearchProvider, canonical_record_digest,
    };
    use searchright_connectors::{
        FixtureProvider, PROVIDER_PARSER_VERSION, parse_europe_pmc_page, parse_pubmed_summary_page,
    };
    use serde_json::json;
    use tokio::sync::Mutex;

    use super::TestResult;

    fn search_request(dialect: SearchDialect, max_retries: u8) -> SearchRequest {
        SearchRequest {
            review_id: "synthetic-review".to_owned(),
            run_id: "synthetic-run".to_owned(),
            strategy: CompiledStrategy {
                schema_version: evidence_search_contracts::COMPILED_STRATEGY_SCHEMA_VERSION
                    .to_owned(),
                strategy_id: "synthetic-strategy".to_owned(),
                dialect,
                query: "asthma AND biologic".to_owned(),
                warnings: Vec::new(),
                fidelity: TranslationFidelity::Exact,
                review_required: false,
                loss_codes: Vec::new(),
                compilation_hash: "synthetic-hash".to_owned(),
                compiler_version: "two-source-paging-test".to_owned(),
            },
            cursor: None,
            page_size: 2,
            policy: ExecutionPolicy {
                live_enabled: false,
                max_records: 20,
                max_pages: 5,
                timeout_seconds: 10,
                total_timeout_seconds: Some(30),
                max_retries,
                min_interval_ms: 0,
                retry_base_delay_ms: Some(10),
                retry_max_delay_ms: Some(1_000),
                max_response_bytes: Some(1_048_576),
                replay_enabled: false,
                cache_write_enabled: false,
            },
        }
    }

    struct ScriptedStepProvider {
        manifest: ProviderManifest,
        steps: Mutex<VecDeque<Result<ProviderPage, ProviderError>>>,
        calls: AtomicUsize,
    }

    impl ScriptedStepProvider {
        fn new(provider_id: &str, steps: Vec<Result<ProviderPage, ProviderError>>) -> Self {
            Self {
                manifest: ProviderManifest {
                    provider_id: provider_id.to_owned(),
                    display_name: "Scripted Fixture Provider".to_owned(),
                    version: PROVIDER_PARSER_VERSION.to_owned(),
                    support_level: ProviderSupportLevel::FixtureBacked,
                    capabilities: vec![ProviderCapability::Search, ProviderCapability::Pagination],
                    allowed_hosts: Vec::new(),
                    authentication_required: false,
                    licensed: false,
                    default_min_interval_ms: 0,
                    policy_notes: vec!["synthetic scripted paging test".to_owned()],
                },
                steps: Mutex::new(steps.into()),
                calls: AtomicUsize::new(0),
            }
        }
    }

    #[async_trait]
    impl SearchProvider for ScriptedStepProvider {
        fn manifest(&self) -> ProviderManifest {
            self.manifest.clone()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.steps
                .lock()
                .await
                .pop_front()
                .ok_or_else(|| ProviderError::Upstream {
                    provider: self.manifest.provider_id.clone(),
                    message: "no remaining scripted pages".to_owned(),
                })?
        }
    }

    #[tokio::test(start_paused = true)]
    async fn pubmed_multipage_fixture_paging_completes_with_verified_digest() -> TestResult {
        let mut page1 = parse_pubmed_summary_page(&json!({
            "result": {
                "uids": ["1001", "1002"],
                "1001": {
                    "uid": "1001",
                    "title": "PubMed synthetic study 1",
                    "pubdate": "2026 Jan",
                    "articleids": [{"idtype": "doi", "value": "10.1000/pm.1"}]
                },
                "1002": {
                    "uid": "1002",
                    "title": "PubMed synthetic study 2",
                    "pubdate": "2026 Feb",
                    "articleids": [{"idtype": "doi", "value": "10.1000/pm.2"}]
                }
            }
        }))?;
        page1.next_cursor = Some("2".to_owned());
        page1.total_available = Some(3);

        let mut page2 = parse_pubmed_summary_page(&json!({
            "result": {
                "uids": ["1003"],
                "1003": {
                    "uid": "1003",
                    "title": "PubMed synthetic study 3",
                    "pubdate": "2026 Mar",
                    "articleids": [{"idtype": "doi", "value": "10.1000/pm.3"}]
                }
            }
        }))?;
        page2.total_available = Some(3);

        let fixture_pages = BTreeMap::from([(None, page1), (Some("2".to_owned()), page2)]);
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(
            FixtureProvider::new("pubmed-fixture", "PubMed fixture", fixture_pages)
                .with_version(PROVIDER_PARSER_VERSION),
        ))?;

        let result = registry
            .execute(
                "pubmed-fixture",
                search_request(SearchDialect::PubMed, 0),
                "PubMed",
            )
            .await?;

        assert!(result.complete);
        assert_eq!(result.receipt.pages_retrieved, 2);
        assert_eq!(result.receipt.records_retrieved, 3);
        assert_eq!(
            result
                .records
                .iter()
                .map(|record| record.record_id.as_str())
                .collect::<Vec<_>>(),
            ["pubmed-1001", "pubmed-1002", "pubmed-1003"]
        );
        result.receipt.validate()?;
        assert_eq!(
            result.receipt.result_digest,
            canonical_record_digest(&result.records)?
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn europe_pmc_multipage_fixture_paging_completes_with_verified_digest() -> TestResult {
        let page1 = parse_europe_pmc_page(&json!({
            "hitCount": 3,
            "nextCursorMark": "AoIIPage2",
            "resultList": {
                "result": [
                    {
                        "source": "MED",
                        "id": "2001",
                        "pmid": "2001",
                        "doi": "10.1000/epmc.1",
                        "title": "Europe PMC synthetic study 1"
                    },
                    {
                        "source": "MED",
                        "id": "2002",
                        "pmid": "2002",
                        "doi": "10.1000/epmc.2",
                        "title": "Europe PMC synthetic study 2"
                    }
                ]
            }
        }))?;
        let page2 = parse_europe_pmc_page(&json!({
            "hitCount": 3,
            "resultList": {
                "result": [
                    {
                        "source": "MED",
                        "id": "2003",
                        "pmid": "2003",
                        "doi": "10.1000/epmc.3",
                        "title": "Europe PMC synthetic study 3"
                    }
                ]
            }
        }))?;

        let fixture_pages = BTreeMap::from([(None, page1), (Some("AoIIPage2".to_owned()), page2)]);
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(
            FixtureProvider::new("europe-pmc-fixture", "Europe PMC fixture", fixture_pages)
                .with_version(PROVIDER_PARSER_VERSION),
        ))?;

        let result = registry
            .execute(
                "europe-pmc-fixture",
                search_request(SearchDialect::EuropePmc, 0),
                "Europe PMC",
            )
            .await?;

        assert!(result.complete);
        assert_eq!(result.receipt.pages_retrieved, 2);
        assert_eq!(result.receipt.records_retrieved, 3);
        assert_eq!(
            result
                .records
                .iter()
                .map(|record| record.native_id.as_str())
                .collect::<Vec<_>>(),
            ["2001", "2002", "2003"]
        );
        result.receipt.validate()?;
        assert_eq!(
            result.receipt.result_digest,
            canonical_record_digest(&result.records)?
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn http_429_retries_and_succeeds_across_multipage_execution() -> TestResult {
        let page1 = parse_europe_pmc_page(&json!({
            "hitCount": 2,
            "nextCursorMark": "AoIIPage2",
            "resultList": {
                "result": [{"source": "MED", "id": "3001", "title": "Retry Page 1"}]
            }
        }))?;
        let page2 = parse_europe_pmc_page(&json!({
            "hitCount": 2,
            "resultList": {
                "result": [{"source": "MED", "id": "3002", "title": "Retry Page 2"}]
            }
        }))?;

        let provider = Arc::new(ScriptedStepProvider::new(
            "europe-pmc-retry",
            vec![
                Err(ProviderError::HttpStatus {
                    provider: "europe-pmc-retry".to_owned(),
                    status: 429,
                    retry_after_ms: Some(25),
                    message: "429 Too Many Requests".to_owned(),
                }),
                Ok(page1),
                Ok(page2),
            ],
        ));
        let mut registry = ProviderRegistry::new();
        registry.register(provider.clone())?;

        let result = registry
            .execute(
                "europe-pmc-retry",
                search_request(SearchDialect::EuropePmc, 1),
                "Europe PMC",
            )
            .await?;

        assert!(result.complete);
        assert_eq!(result.receipt.pages_retrieved, 2);
        assert_eq!(result.receipt.records_retrieved, 2);
        assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
        assert!(
            result
                .receipt
                .warnings
                .iter()
                .any(|warning| warning.contains("429"))
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn failed_second_page_returns_error_without_silent_partial_success() -> TestResult {
        let mut page1 = parse_pubmed_summary_page(&json!({
            "result": {
                "uids": ["4001"],
                "4001": {"uid": "4001", "title": "Page 1 before failure"}
            }
        }))?;
        page1.next_cursor = Some("1".to_owned());
        page1.total_available = Some(2);

        let provider = Arc::new(ScriptedStepProvider::new(
            "pubmed-partial-fail",
            vec![
                Ok(page1),
                Err(ProviderError::HttpStatus {
                    provider: "pubmed-partial-fail".to_owned(),
                    status: 503,
                    retry_after_ms: None,
                    message: "503 Service Unavailable".to_owned(),
                }),
            ],
        ));
        let mut registry = ProviderRegistry::new();
        registry.register(provider.clone())?;

        let err = registry
            .execute(
                "pubmed-partial-fail",
                search_request(SearchDialect::PubMed, 0),
                "PubMed",
            )
            .await
            .err()
            .ok_or("failed second page must fail closed")?;
        assert!(matches!(err, ProviderError::HttpStatus { status: 503, .. }));
        assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn duplicate_cursor_fails_closed() -> TestResult {
        let page1 = parse_europe_pmc_page(&json!({
            "hitCount": 3,
            "nextCursorMark": "AoIIPage2",
            "resultList": {
                "result": [{"source": "MED", "id": "5001", "title": "First page"}]
            }
        }))?;
        let page2_looping_cursor = parse_europe_pmc_page(&json!({
            "hitCount": 3,
            "nextCursorMark": "AoIIPage2",
            "resultList": {
                "result": [{"source": "MED", "id": "5002", "title": "Second page repeating cursor"}]
            }
        }))?;

        let provider = Arc::new(ScriptedStepProvider::new(
            "europe-pmc-dup-cursor",
            vec![Ok(page1), Ok(page2_looping_cursor)],
        ));
        let mut registry = ProviderRegistry::new();
        registry.register(provider)?;

        let err = registry
            .execute(
                "europe-pmc-dup-cursor",
                search_request(SearchDialect::EuropePmc, 0),
                "Europe PMC",
            )
            .await
            .err()
            .ok_or("duplicate cursor must fail closed")?;
        assert!(matches!(
            err,
            ProviderError::Upstream { message, .. } if message.contains("cursor")
        ));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn overlapping_record_id_across_pages_fails_closed() -> TestResult {
        let mut page1 = parse_pubmed_summary_page(&json!({
            "result": {
                "uids": ["6001"],
                "6001": {"uid": "6001", "title": "Overlap record"}
            }
        }))?;
        page1.next_cursor = Some("1".to_owned());
        page1.total_available = Some(2);

        let mut page2 = parse_pubmed_summary_page(&json!({
            "result": {
                "uids": ["6001"],
                "6001": {"uid": "6001", "title": "Overlap record"}
            }
        }))?;
        page2.total_available = Some(2);

        let fixture_pages = BTreeMap::from([(None, page1), (Some("1".to_owned()), page2)]);
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(
            FixtureProvider::new("pubmed-overlap", "PubMed overlap fixture", fixture_pages)
                .with_version(PROVIDER_PARSER_VERSION),
        ))?;

        let err = registry
            .execute(
                "pubmed-overlap",
                search_request(SearchDialect::PubMed, 0),
                "PubMed",
            )
            .await
            .err()
            .ok_or("overlapping record_id across pages must fail closed")?;
        assert!(matches!(
            err,
            ProviderError::Upstream { message, .. } if message.contains("record identity")
        ));
        Ok(())
    }
}
