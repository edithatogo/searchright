//! Network-free request, response and normalized-record binding regressions.

use std::{collections::BTreeMap, sync::Arc};

use searchright::{
    RETAINED_SOURCE_EVIDENCE_VERSION, RetainedSourceEvidence, RetainedSourceExchange,
    SearchrightEngine, TWO_SOURCE_RETAINED_REPLAY_VERSION, TwoSourceRetainedReplay,
    connectors::{
        EuropePmcRequest, FixtureProvider, PROVIDER_PARSER_VERSION, PubMedSummaryRequest,
        parse_europe_pmc_page, parse_pubmed_summary_page,
    },
    contracts::{
        SearchDialect, SearchRequest, SearchStrategy, SourceReceipt,
        TLS_TRANSCRIPT_COMMITMENT_VERSION, TlsTranscriptCommitment, compute_response_merkle_root,
    },
    core::{ProviderRegistry, canonical_record_digest},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn exchange_for_server(
    server_name: &str,
    request: String,
    response: String,
) -> RetainedSourceExchange {
    let commitment = TlsTranscriptCommitment {
        protocol_version: TLS_TRANSCRIPT_COMMITMENT_VERSION.to_owned(),
        server_name: server_name.to_owned(),
        cipher_suite: "TLS_AES_128_GCM_SHA256".to_owned(),
        cert_chain_sha256: vec!["a".repeat(64)],
        request_commitment_sha256: sha256_hex(request.as_bytes()),
        response_merkle_root_sha256: compute_response_merkle_root(response.as_bytes()),
        timestamp_utc: "2026-12-16T00:00:00Z".to_owned(),
        notary_signature_hex: None,
        redacted_byte_ranges: Vec::new(),
    };
    RetainedSourceExchange {
        request,
        response,
        commitment,
    }
}

fn exchange(request: String, response: String) -> RetainedSourceExchange {
    exchange_for_server("www.ebi.ac.uk", request, response)
}

async fn fixture(max_records: u64) -> TestResult<RetainedSourceEvidence> {
    let strategy: SearchStrategy = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/search-strategy.yaml"
    ))?;
    let receipt: SourceReceipt = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    let mut original = SearchRequest {
        review_id: receipt.review_id,
        run_id: receipt.run_id,
        strategy: SearchrightEngine::compile_strategy(&strategy, SearchDialect::EuropePmc)?,
        cursor: None,
        page_size: 1,
        policy: receipt.policy,
    };
    original.policy.max_records = max_records;
    original.policy.max_pages = 2;
    original.policy.min_interval_ms = 0;
    let responses = [
        json!({
            "hitCount": 2,
            "nextCursorMark": "after-1",
            "resultList": {"result": [{
                "source": "MED", "id": "101", "pmid": "101",
                "title": "Synthetic metabolic study one", "pubYear": "2026"
            }]}
        }),
        json!({
            "hitCount": 2,
            "resultList": {"result": [{
                "source": "MED", "id": "102", "pmid": "102",
                "title": "Synthetic metabolic study two", "pubYear": "2026"
            }]}
        }),
    ];
    let mut pages = BTreeMap::new();
    let mut exchanges = Vec::new();
    let mut cursor = None;
    for payload in responses
        .into_iter()
        .take(if max_records == 1 { 1 } else { 2 })
    {
        let page = parse_europe_pmc_page(&payload)?;
        let request = EuropePmcRequest {
            query: original.strategy.query.clone(),
            page_size: original.page_size,
            cursor_mark: cursor.clone(),
        }
        .canonical_retained_request()?;
        exchanges.push(exchange(request, serde_json::to_string(&payload)?));
        let next = page.next_cursor.clone();
        pages.insert(cursor, page);
        cursor = next;
    }
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(
        FixtureProvider::new("europe-pmc", "Synthetic Europe PMC", pages)
            .with_version(PROVIDER_PARSER_VERSION),
    ))?;
    let result = registry
        .execute("europe-pmc", original.clone(), "Synthetic Europe PMC")
        .await?;
    Ok(RetainedSourceEvidence {
        schema_version: RETAINED_SOURCE_EVIDENCE_VERSION.to_owned(),
        original,
        receipt: result.receipt,
        records: result.records,
        exchanges,
    })
}

#[tokio::test]
async fn replays_all_pages_and_preserves_original_record_budget() -> TestResult {
    for max_records in [1, 2] {
        let evidence = fixture(max_records).await?;
        SearchrightEngine::verify_retained_europe_pmc_source(&evidence).await?;
        assert_eq!(u64::try_from(evidence.records.len())?, max_records);
        let decoded: RetainedSourceEvidence =
            serde_json::from_slice(&serde_json::to_vec(&evidence)?)?;
        SearchrightEngine::verify_retained_europe_pmc_source(&decoded).await?;
    }
    Ok(())
}

#[tokio::test]
async fn rejects_another_query_even_with_a_fresh_local_request_hash() -> TestResult {
    let mut evidence = fixture(2).await?;
    let retained = evidence.exchanges.first_mut().ok_or("missing page")?;
    retained.request = EuropePmcRequest {
        query: "unrelated_query".to_owned(),
        page_size: 1,
        cursor_mark: None,
    }
    .canonical_retained_request()?;
    retained.commitment.request_commitment_sha256 = sha256_hex(retained.request.as_bytes());
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&evidence)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn rejects_changed_records_even_with_a_fresh_result_digest() -> TestResult {
    let mut evidence = fixture(2).await?;
    "A different claim"
        .clone_into(&mut evidence.records.first_mut().ok_or("missing record")?.title);
    evidence.receipt.result_digest = canonical_record_digest(&evidence.records)?;
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&evidence)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn rejects_another_response_even_with_a_fresh_merkle_commitment() -> TestResult {
    let mut evidence = fixture(2).await?;
    let retained = evidence.exchanges.first_mut().ok_or("missing page")?;
    let mut payload: Value = serde_json::from_str(&retained.response)?;
    *payload
        .pointer_mut("/resultList/result/0/title")
        .ok_or("missing title")? = json!("Changed source title");
    retained.response = serde_json::to_string(&payload)?;
    retained.commitment.response_merkle_root_sha256 =
        compute_response_merkle_root(retained.response.as_bytes());
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&evidence)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn rejects_missing_reordered_and_unused_pages() -> TestResult {
    let original = fixture(2).await?;
    let mut missing = original.clone();
    missing.exchanges.pop();
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&missing)
            .await
            .is_err()
    );
    let mut reordered = original.clone();
    reordered.exchanges.reverse();
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&reordered)
            .await
            .is_err()
    );
    let mut unused = original;
    unused.original.policy.max_records = 1;
    unused.receipt.policy.max_records = 1;
    unused.records.truncate(1);
    unused.receipt.records_retrieved = 1;
    unused.receipt.query_hash = searchright::core::source_request_digest(
        "europe-pmc",
        PROVIDER_PARSER_VERSION,
        &unused.original,
    )?;
    unused.receipt.result_digest = canonical_record_digest(&unused.records)?;
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&unused)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn rejects_unqualified_parser_versions_and_cross_run_inputs() -> TestResult {
    let original = fixture(2).await?;
    let mut version = original.clone();
    "unknown-parser".clone_into(&mut version.receipt.provider_version);
    version.receipt.query_hash = searchright::core::source_request_digest(
        "europe-pmc",
        "unknown-parser",
        &version.original,
    )?;
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&version)
            .await
            .is_err()
    );
    let mut cross_run = original;
    "another-run".clone_into(&mut cross_run.original.run_id);
    assert!(
        SearchrightEngine::verify_retained_europe_pmc_source(&cross_run)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn enforces_configured_response_limit_and_accepts_its_absence() -> TestResult {
    let mut evidence = fixture(2).await?;
    for (limit, accepted) in [(None, true), (Some(1), false)] {
        evidence.original.policy.max_response_bytes = limit;
        evidence.receipt.policy.max_response_bytes = limit;
        evidence.receipt.query_hash = searchright::core::source_request_digest(
            "europe-pmc",
            PROVIDER_PARSER_VERSION,
            &evidence.original,
        )?;
        assert_eq!(
            SearchrightEngine::verify_retained_europe_pmc_source(&evidence)
                .await
                .is_ok(),
            accepted
        );
    }
    Ok(())
}

async fn pubmed_fixture(
    max_records: u64,
    review_id_override: Option<&str>,
) -> TestResult<RetainedSourceEvidence> {
    let strategy: SearchStrategy = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/search-strategy.yaml"
    ))?;
    let receipt: SourceReceipt = searchright::parse_yaml(include_str!(
        "../../../contracts/examples/source-receipt.yaml"
    ))?;
    let mut original = SearchRequest {
        review_id: review_id_override.unwrap_or(&receipt.review_id).to_owned(),
        run_id: receipt.run_id,
        strategy: SearchrightEngine::compile_strategy(&strategy, SearchDialect::PubMed)?,
        cursor: None,
        page_size: 2,
        policy: receipt.policy,
    };
    original.policy.max_records = max_records;
    original.policy.max_pages = 1;
    original.policy.min_interval_ms = 0;

    let payload = json!({
        "result": {
            "uids": ["1001", "1002"],
            "1001": {
                "uid": "1001",
                "title": "Synthetic PubMed study one",
                "pubdate": "2026 Jan",
                "articleids": [{"idtype": "doi", "value": "10.1000/pm.1"}]
            },
            "1002": {
                "uid": "1002",
                "title": "Synthetic PubMed study two",
                "pubdate": "2026 Feb",
                "articleids": [{"idtype": "doi", "value": "10.1000/pm.2"}]
            }
        }
    });
    let page = parse_pubmed_summary_page(&payload)?;
    let request = PubMedSummaryRequest {
        pmids: vec!["1001".to_owned(), "1002".to_owned()],
        tool: None,
        email: None,
    }
    .canonical_retained_request()?;
    let response = serde_json::to_string(&payload)?;
    let exchanges = vec![exchange_for_server(
        "eutils.ncbi.nlm.nih.gov",
        request,
        response,
    )];

    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(
        FixtureProvider::new("pubmed", "Synthetic PubMed", BTreeMap::from([(None, page)]))
            .with_version(PROVIDER_PARSER_VERSION),
    ))?;
    let result = registry
        .execute("pubmed", original.clone(), "Synthetic PubMed")
        .await?;
    Ok(RetainedSourceEvidence {
        schema_version: RETAINED_SOURCE_EVIDENCE_VERSION.to_owned(),
        original,
        receipt: result.receipt,
        records: result.records,
        exchanges,
    })
}

#[tokio::test]
async fn pubmed_retained_replay_accepts_valid_and_rejects_tampered_bytes() -> TestResult {
    for max_records in [1, 2] {
        let evidence = pubmed_fixture(max_records, None).await?;
        searchright::verify_retained_source(&evidence).await?;
        assert!(
            SearchrightEngine::verify_retained_europe_pmc_source(&evidence)
                .await
                .is_err()
        );
        assert_eq!(u64::try_from(evidence.records.len())?, max_records);
    }

    let mut tampered_bytes = pubmed_fixture(2, None).await?;
    tampered_bytes
        .exchanges
        .first_mut()
        .ok_or("missing exchange")?
        .response
        .push(' ');
    assert!(
        searchright::verify_retained_source(&tampered_bytes)
            .await
            .is_err()
    );

    let mut rehashed_response = pubmed_fixture(2, None).await?;
    let retained = rehashed_response
        .exchanges
        .first_mut()
        .ok_or("missing exchange")?;
    let mut payload: Value = serde_json::from_str(&retained.response)?;
    *payload
        .pointer_mut("/result/1001/title")
        .ok_or("missing title")? = json!("Tampered PubMed title");
    retained.response = serde_json::to_string(&payload)?;
    retained.commitment.response_merkle_root_sha256 =
        compute_response_merkle_root(retained.response.as_bytes());
    assert!(
        searchright::verify_retained_source(&rehashed_response)
            .await
            .is_err()
    );

    let mut rehashed_request = pubmed_fixture(2, None).await?;
    let retained_req = rehashed_request
        .exchanges
        .first_mut()
        .ok_or("missing exchange")?;
    retained_req.request = PubMedSummaryRequest {
        pmids: vec!["1002".to_owned(), "1001".to_owned()],
        tool: None,
        email: None,
    }
    .canonical_retained_request()?;
    retained_req.commitment.request_commitment_sha256 = sha256_hex(retained_req.request.as_bytes());
    assert!(
        searchright::verify_retained_source(&rehashed_request)
            .await
            .is_err()
    );

    Ok(())
}

#[tokio::test]
async fn two_source_retained_replay_verifies_and_rejects_swapped_or_mismatched_review() -> TestResult
{
    let pubmed = pubmed_fixture(2, None).await?;
    let europe_pmc = fixture(2).await?;
    let replay = TwoSourceRetainedReplay {
        schema_version: TWO_SOURCE_RETAINED_REPLAY_VERSION.to_owned(),
        pubmed: pubmed.clone(),
        europe_pmc: europe_pmc.clone(),
    };
    searchright::verify_two_source_retained_replay(&replay).await?;

    let swapped = TwoSourceRetainedReplay {
        schema_version: TWO_SOURCE_RETAINED_REPLAY_VERSION.to_owned(),
        pubmed: europe_pmc.clone(),
        europe_pmc: pubmed,
    };
    assert!(
        searchright::verify_two_source_retained_replay(&swapped)
            .await
            .is_err()
    );

    let mismatched_review = TwoSourceRetainedReplay {
        schema_version: TWO_SOURCE_RETAINED_REPLAY_VERSION.to_owned(),
        pubmed: pubmed_fixture(2, Some("different-review")).await?,
        europe_pmc,
    };
    assert!(
        searchright::verify_two_source_retained_replay(&mismatched_review)
            .await
            .is_err()
    );

    let mut wrong_version = replay;
    "org.searchright.two-source-retained-replay.invalid.v1"
        .clone_into(&mut wrong_version.schema_version);
    assert!(
        searchright::verify_two_source_retained_replay(&wrong_version)
            .await
            .is_err()
    );
    Ok(())
}
