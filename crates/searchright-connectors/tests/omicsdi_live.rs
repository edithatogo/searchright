//! Explicitly authorised, bounded live provider evidence; ignored by normal suites.
#![cfg(feature = "live")]

use std::collections::BTreeSet;
use std::io::Write;

use evidence_search_contracts::{
    CompiledStrategy, ExecutionPolicy, RecordKind, SearchDialect, SearchRequest,
    TranslationFidelity, Validate,
};
use evidence_search_core::ProviderRegistry;
use searchright_connectors::register_omicsdi_candidate;
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
#[ignore = "requires explicit public-source live qualification"]
async fn bounded_registry_fabry_search() -> TestResult {
    if std::env::var("SEARCHRIGHT_OMICS_LIVE").as_deref() != Ok("1") {
        return Err("explicit live authorisation required".into());
    }
    let receipt_path = std::env::var_os("SEARCHRIGHT_OMICS_RECEIPT_PATH")
        .filter(|value| !value.is_empty())
        .ok_or("explicit live receipt path required")?;
    // Reserve a fresh destination before making any live request. Never
    // overwrite a prior receipt or send the evidence through test stdout.
    let mut receipt_file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(receipt_path)?;
    let query = r#""cancer" AND methylation"#;
    let mut registry = ProviderRegistry::new();
    register_omicsdi_candidate(&mut registry)?;
    let result = registry
        .execute(
            "omicsdi",
            SearchRequest {
                review_id: "source-qualification".to_owned(),
                run_id: "omicsdi-fabry-bounded".to_owned(),
                strategy: CompiledStrategy {
                    schema_version: evidence_search_contracts::COMPILED_STRATEGY_SCHEMA_VERSION
                        .to_owned(),
                    strategy_id: "fabry-methylation-native".to_owned(),
                    dialect: SearchDialect::GenericBoolean,
                    query: query.to_owned(),
                    warnings: Vec::new(),
                    fidelity: TranslationFidelity::Exact,
                    review_required: false,
                    loss_codes: Vec::new(),
                    compilation_hash: blake3::hash(query.as_bytes()).to_hex().to_string(),
                    compiler_version: "native-query-qualification".to_owned(),
                },
                cursor: None,
                page_size: 2,
                policy: ExecutionPolicy {
                    live_enabled: true,
                    max_records: 4,
                    max_pages: 2,
                    timeout_seconds: 20,
                    total_timeout_seconds: Some(60),
                    max_retries: 0,
                    min_interval_ms: 1_000,
                    retry_base_delay_ms: Some(100),
                    retry_max_delay_ms: Some(1_000),
                    max_response_bytes: Some(2_000_000),
                    replay_enabled: false,
                    cache_write_enabled: false,
                },
            },
            "OmicsDI public metadata qualification",
        )
        .await?;
    result.receipt.validate()?;
    assert_eq!(result.receipt.execution_mode, "live");
    assert_eq!(result.receipt.pages_retrieved, 2);
    assert_eq!(result.receipt.records_retrieved, 4);
    assert_eq!(result.receipt.cache_writes, 0);
    assert_eq!(result.receipt.cache_hits, 0);
    let mut keys = BTreeSet::new();
    let mut identities = Vec::new();
    for record in &result.records {
        let source = record
            .provider_metadata
            .get("source")
            .and_then(Value::as_str)
            .ok_or("missing source")?;
        assert!(keys.insert((source, record.native_id.as_str())));
        assert!(record.authors.is_empty() && record.abstract_text.is_none());
        assert!(record.urls.is_empty());
        assert_eq!(record.source_receipt_id, result.receipt.receipt_id);
        assert_eq!(
            record.provider_metadata.get("rights_status"),
            Some(&json!("unverified"))
        );
        if source == "biostudies-literature" {
            assert_eq!(
                record.kind,
                RecordKind::Other("omicsdi_literature_mirror".to_owned())
            );
        }
        identities.push(json!({
            "source": source, "accession": record.native_id, "kind": record.kind
        }));
    }
    serde_json::to_writer_pretty(
        &mut receipt_file,
        &json!({
            "native_query": query,
            "receipt": result.receipt,
            "source_identities": identities,
            "scientific_admission": false
        }),
    )?;
    receipt_file.write_all(b"\n")?;
    Ok(())
}
