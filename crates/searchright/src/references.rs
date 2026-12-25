//! Fixed public source queries for an operator-owned, metadata-only reference list.
//! No review store, generic execution permissions or network endpoints are supplied by the caller.

use std::{collections::BTreeSet, sync::Arc};

use evidence_search_core::{ExecutionResult, ProviderError, ProviderRegistry};
use searchright_connectors::FixtureProvider;
use searchright_contracts::{
    BibliographicRecord, COMPILED_STRATEGY_SCHEMA_VERSION, CompiledStrategy, ExecutionPolicy,
    RecordKind, SearchDialect, SearchRequest, TranslationFidelity, Validate,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::collection::{failure_code, invalid};

/// Separate preview, built-in empty-page qualification, and operator-approved public queries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReferenceMode {
    /// Validate the complete manifest without registering providers.
    #[default]
    Preview,
    /// Exercise each reviewed query with a single empty synthetic page.
    Fixture,
    /// Requires the live build and explicit permission in the manifest.
    Live,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceCollectionManifest {
    schema_version: String,
    profile_id: String,
    protocol_sha256: String,
    source_revision: String,
    page_size: u32,
    policy: ExecutionPolicy,
    requests: Vec<Query>,
}

#[derive(Serialize)]
struct ReferenceCollection<'a> {
    schema_version: &'static str,
    manifest_sha256: String,
    protocol_sha256: String,
    producer_revision: &'a str,
    source_revision: String,
    mode: &'static str,
    outcomes: Vec<Value>,
    finished_at: String,
    scientific_admission: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    request_id: String,
    provider_id: String,
    native_query: String,
    counts_only: bool,
}

fn sha(raw: &[u8]) -> String {
    Sha256::digest(raw)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn valid_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && value.bytes().any(|b| b != b'0')
}

fn valid_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

impl ReferenceCollectionManifest {
    fn check(&self, revision: &str) -> Result<(), ProviderError> {
        let policy = &self.policy;
        if self.schema_version != "org.searchright.reference-collection-manifest.v1"
            || !valid_id(&self.profile_id)
            || !valid_hex(&self.source_revision, 40)
            || !valid_hex(&self.protocol_sha256, 64)
            || !valid_hex(revision, 40)
            || !(1..=32).contains(&self.requests.len())
            || !(1..=50).contains(&self.page_size)
            || policy.validate().is_err()
            || !(1..=300).contains(&policy.max_records)
            || !(1..=6).contains(&policy.max_pages)
            || !(1..=15).contains(&policy.timeout_seconds)
            || !matches!(policy.total_timeout_seconds, Some(1..=30))
            || !matches!(policy.max_response_bytes, Some(1..=2_097_152))
            || policy.max_retries > 1
            || !(1_000..=30_000).contains(&policy.min_interval_ms)
            || policy
                .retry_base_delay_ms
                .is_some_and(|v| !(1..=5_000).contains(&v))
            || policy
                .retry_max_delay_ms
                .is_some_and(|v| !(1..=5_000).contains(&v))
            || policy.cache_write_enabled
            || policy.replay_enabled
        {
            return Err(invalid(
                "invalid public reference identity or collection budget",
            ));
        }
        let mut seen = BTreeSet::new();
        for query in &self.requests {
            if !matches!(
                query.provider_id.as_str(),
                "geo" | "omicsdi" | "datacite" | "pubmed" | "europe-pmc"
            ) || !valid_id(&query.request_id)
                || !seen.insert(&query.request_id)
                || query.native_query.trim().is_empty()
                || query.native_query.len() > 1024
                || query.native_query.chars().any(char::is_control)
            {
                return Err(invalid("unsupported or repeated public reference request"));
            }
        }
        Ok(())
    }

    fn registry(&self, mode: ReferenceMode) -> Result<ProviderRegistry, ProviderError> {
        let mut registry = ProviderRegistry::new();
        match mode {
            ReferenceMode::Fixture if !self.policy.live_enabled => {
                let mut registered = BTreeSet::new();
                for query in &self.requests {
                    let provider = query.provider_id.as_str();
                    if registered.insert(provider) {
                        registry.register(Arc::new(FixtureProvider::one_page(
                            provider,
                            provider,
                            vec![],
                        )))?;
                    }
                }
            }
            #[cfg(feature = "live")]
            ReferenceMode::Live if self.policy.live_enabled => {
                searchright_connectors::register_dataset_live_providers(&mut registry)?;
                searchright_connectors::register_mvp_live_providers(
                    &mut registry,
                    searchright_connectors::LiveProviderConfig::default(),
                )?;
            }
            _ => {
                return Err(invalid(
                    "reference mode, manifest permission and build must agree",
                ));
            }
        }
        Ok(registry)
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 12 && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

// Preserve one slot per observation. References are review leads, never download URLs.
// Unprojectable identifiers remain explicit nulls. No source text leaves this process.
fn reference(provider: &str, record: &BibliographicRecord) -> Option<String> {
    match provider {
        "pubmed" | "europe-pmc" => {
            let med = provider == "europe-pmc"
                && record
                    .provider_metadata
                    .get("source")
                    .and_then(Value::as_str)
                    == Some("MED");
            if let Some(id) = record.identifiers.pmid.as_deref().filter(|v| digits(v)) {
                if (provider == "pubmed" || med) && record.native_id != id {
                    return None;
                }
                return Some(format!("pmid:{id}"));
            }
            if provider != "europe-pmc" {
                return None;
            }
            // A numeric native ID alone is ambiguous across Europe PMC sources.
            if record.identifiers.pmid.is_none()
                && med
                && record.provider_metadata.get("id").and_then(Value::as_str)
                    == Some(record.native_id.as_str())
                && digits(&record.native_id)
            {
                return Some(format!("pmid:{}", record.native_id));
            }
            let id = record.identifiers.pmcid.as_deref()?.strip_prefix("PMC")?;
            digits(id).then(|| format!("pmcid:PMC{id}"))
        }
        "geo" | "omicsdi" if record.kind == RecordKind::Dataset => {
            let meta = &record.provider_metadata;
            let id = record.native_id.strip_prefix("GSE")?;
            (meta.get("source").and_then(Value::as_str) == Some("geo")
                && meta.get("accession").and_then(Value::as_str) == Some(record.native_id.as_str())
                && digits(id))
            .then(|| format!("geo:GSE{id}"))
        }
        "datacite" if record.kind == RecordKind::Dataset => {
            let doi = record.identifiers.doi.as_deref()?;
            let (prefix, suffix) = doi.strip_prefix("10.")?.split_once('/')?;
            (record.native_id == doi
                && (4..=9).contains(&prefix.len())
                && prefix.bytes().all(|b| b.is_ascii_digit())
                && (1..=128).contains(&suffix.len())
                && suffix
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._/()".contains(&b)))
            .then(|| format!("doi:{}", doi.to_ascii_lowercase()))
        }
        _ => None,
    }
}

fn projection(provider: &str, counts_only: bool, outcome: ExecutionResult) -> Value {
    let r = outcome.receipt;
    let references = if counts_only {
        Vec::new()
    } else {
        outcome
            .records
            .iter()
            .map(|row| reference(provider, row))
            .collect()
    };
    json!({
        "status": if outcome.complete { "complete" } else { "partial" },
        "receipt_id": r.receipt_id, "executed_at": r.executed_at, "mode": r.execution_mode,
        "provider_id": r.provider_id, "strategy_id": r.strategy_id,
        "review_id": r.review_id, "run_id": r.run_id,
        "records": r.records_retrieved, "pages": r.pages_retrieved, "warnings": r.warnings.len(),
        "provider_version": r.provider_version, "query_hash": r.query_hash,
        "result_digest": r.result_digest, "references": references
    })
}

fn now() -> Result<String, ProviderError> {
    Ok(OffsetDateTime::now_utc().format(&Rfc3339)?)
}

/// Validate or execute a local, explicit manifest of public metadata requests.
///
/// Every request receives one result. Only public reference identifiers, counts
/// and bounded evidence leave the process. Raw provider fields are discarded.
/// The generic review execution and MCP network boundaries remain unchanged.
pub async fn collect_public_references(
    raw: &[u8],
    producer_revision: &str,
    mode: ReferenceMode,
) -> Result<Value, ProviderError> {
    if raw.len() > 1_048_576 {
        return Err(invalid("reference manifest exceeds byte budget"));
    }
    let manifest: ReferenceCollectionManifest =
        serde_json::from_slice(raw).map_err(|_| invalid("invalid reference manifest"))?;
    manifest.check(producer_revision)?;
    // ExecutionPolicy is shared with older clients. This manifest disallows
    // unknown overrides and requires an explicit cache-write decision.
    let document: Value = serde_json::from_slice(raw)?;
    let supplied = document
        .get("policy")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("missing reference policy"))?;
    let known = serde_json::to_value(&manifest.policy)?;
    if !supplied.contains_key("cache_write_enabled")
        || supplied.keys().any(|key| known.get(key).is_none())
    {
        return Err(invalid("unrecognised or implicit reference policy"));
    }
    let manifest_sha256 = sha(raw);
    if mode == ReferenceMode::Preview {
        return Ok(json!({
            "mode":"preview", "requests":manifest.requests.len(),
            "producer_revision":producer_revision, "manifest_sha256":manifest_sha256,
            "scientific_admission":false
        }));
    }
    let registry = manifest.registry(mode)?;
    let source_revision = manifest.source_revision.clone();
    let protocol_sha256 = manifest.protocol_sha256.clone();
    let outcomes = execute(manifest, &registry, mode).await?;
    Ok(serde_json::to_value(ReferenceCollection {
        schema_version: "org.searchright.reference-collection.v1",
        manifest_sha256,
        protocol_sha256,
        producer_revision,
        source_revision,
        mode: if mode == ReferenceMode::Fixture {
            "fixture"
        } else {
            "live"
        },
        outcomes,
        finished_at: now()?,
        scientific_admission: false,
    })?)
}

async fn execute(
    manifest: ReferenceCollectionManifest,
    registry: &ProviderRegistry,
    mode: ReferenceMode,
) -> Result<Vec<Value>, ProviderError> {
    let mut outcomes = Vec::with_capacity(manifest.requests.len());
    let mut policy = manifest.policy;
    if mode == ReferenceMode::Fixture {
        policy.min_interval_ms = 0;
    }
    for query in manifest.requests {
        let provider = &query.provider_id;
        let hash = sha(query.native_query.as_bytes());
        let request = SearchRequest {
            review_id: manifest.profile_id.clone(),
            run_id: manifest.source_revision.clone(),
            strategy: CompiledStrategy {
                schema_version: COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
                strategy_id: query.request_id.clone(),
                dialect: SearchDialect::Custom(format!("{provider}.native")),
                query: query.native_query,
                warnings: vec![],
                fidelity: TranslationFidelity::Exact,
                review_required: false,
                loss_codes: vec![],
                compilation_hash: hash.clone(),
                compiler_version: "reference-native-v1".to_owned(),
            },
            cursor: None,
            page_size: manifest.page_size,
            policy: policy.clone(),
        };
        let started = now()?;
        let result = match registry.execute(provider, request, provider).await {
            Ok(outcome) => projection(provider, query.counts_only, outcome),
            Err(error) => json!({"status":"failed","error":failure_code(&error)}),
        };
        outcomes.push(json!({
            "id": query.request_id, "query_sha256": hash, "started_at": started, "result": result
        }));
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::indexing_slicing,
        reason = "fixed synthetic fixture shapes must fail on drift"
    )]
    use super::*;
    type TestResult = Result<(), Box<dyn std::error::Error>>;
    const EXAMPLE: &[u8] =
        include_bytes!("../../../contracts/examples/reference-collection-manifest.v1.json");
    const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
    use searchright_connectors::{parse_europe_pmc_page, parse_pubmed_summary_page};

    #[tokio::test]
    async fn retain_partial_references_and_isolate_failed_sources() -> TestResult {
        let records = parse_pubmed_summary_page(&json!({
            "result":{"uids":["123","456"], "123":{"uid":"123","title":"Private title"},
                      "456":{"uid":"456","title":"Other title"}}
        }))?
        .records;
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(FixtureProvider::one_page(
            "pubmed", "pubmed", records,
        )))?;
        for counts_only in [true, false] {
            let mut manifest: ReferenceCollectionManifest = serde_json::from_slice(EXAMPLE)?;
            manifest.policy.max_records = 1;
            manifest.requests[0].counts_only = counts_only;
            manifest.requests.swap(0, 1);
            let rows = execute(manifest, &registry, ReferenceMode::Fixture).await?;
            assert_eq!(rows.len(), 5);
            assert_eq!(
                rows[0]["result"],
                json!({"status":"failed", "error":"not_registered"})
            );
            let item = &rows[1]["result"];
            assert_eq!(item["status"], "partial");
            assert_eq!(item["records"], 1);
            assert_eq!(
                item["references"],
                if counts_only {
                    json!([])
                } else {
                    json!(["pmid:123"])
                }
            );
            assert!(!item.to_string().contains("Private title"));
        }
        Ok(())
    }

    #[test]
    fn references_are_strictly_typed() -> TestResult {
        let mut rec = parse_europe_pmc_page(&json!({
            "resultList":{"result":[{"source":"MED","id":"123","pmcid":"PMC234","title":"Example"}]}
        }))?
        .records
        .remove(0);
        assert_eq!(reference("europe-pmc", &rec).as_deref(), Some("pmid:123"));
        assert_eq!(reference("pubmed", &rec), None);
        let conflict = parse_europe_pmc_page(&json!({
            "resultList":{"result":[{"source":"MED","id":"123","pmid":"456"}]}
        }))?
        .records
        .remove(0);
        assert_eq!(reference("europe-pmc", &conflict), None);
        rec.provider_metadata["source"] = json!("PMC");
        assert_eq!(
            reference("europe-pmc", &rec).as_deref(),
            Some("pmcid:PMC234")
        );
        rec.identifiers.pmid = Some("https://invalid.example".into());
        rec.identifiers.pmcid = None;
        assert_eq!(reference("pubmed", &rec), None);
        rec.native_id = "GSE123".into();
        rec.provider_metadata = json!({"source":"geo","accession":"GSE123"});
        assert_eq!(reference("geo", &rec), None);
        rec.kind = RecordKind::Dataset;
        assert_eq!(reference("geo", &rec).as_deref(), Some("geo:GSE123"));
        rec.provider_metadata["source"] = json!("other");
        assert_eq!(reference("omicsdi", &rec), None);
        for (doi, valid) in [
            ("10.1234/abc-D", true),
            ("10.1234/A?x=1", false),
            ("10.a/abc", false),
        ] {
            rec.native_id = doi.into();
            rec.identifiers.doi = Some(doi.into());
            assert_eq!(reference("datacite", &rec).is_some(), valid);
        }
        Ok(())
    }

    #[tokio::test]
    async fn invalid_requests_fail_before_execution() -> TestResult {
        let valid: Value = serde_json::from_slice(EXAMPLE)?;
        for (pointer, replacement) in [
            ("/requests/1/provider_id", json!("private")),
            ("/requests/1/request_id", json!("survey.pubmed")),
            ("/requests/2/native_query", json!("first\nsecond")),
            ("/requests/0/counts_only", json!(null)),
            ("/requests", json!([])),
            ("/profile_id", json!("")),
            ("/protocol_sha256", json!("0".repeat(64))),
            ("/schema_version", json!("other")),
            ("/page_size", json!(200)),
            ("/policy/live_enabled", json!(true)),
            ("/policy/max_response_bytes", json!(2_097_153)),
            ("/policy/total_timeout_seconds", json!(null)),
            ("/policy/max_records", json!(301)),
            ("/policy/min_interval_ms", json!(100)),
            ("/policy/replay_enabled", json!(true)),
        ] {
            let mut doc = valid.clone();
            *doc.pointer_mut(pointer).ok_or("missing fixture input")? = replacement;
            let raw = serde_json::to_vec(&doc)?;
            assert!(
                collect_public_references(&raw, REVISION, ReferenceMode::Fixture)
                    .await
                    .is_err(),
                "{pointer}"
            );
        }
        for (base, max) in [(Some(0), None), (None, Some(0))] {
            let mut doc = valid.clone();
            doc["policy"]["retry_base_delay_ms"] = json!(base);
            doc["policy"]["retry_max_delay_ms"] = json!(max);
            assert!(
                collect_public_references(
                    &serde_json::to_vec(&doc)?,
                    REVISION,
                    ReferenceMode::Preview
                )
                .await
                .is_err()
            );
        }
        let mut extra = valid.clone();
        extra["policy"]["override"] = json!(true);
        for raw in [
            vec![0; 1_048_577],
            b"{}".to_vec(),
            serde_json::to_vec(&extra)?,
        ] {
            assert!(
                collect_public_references(&raw, REVISION, ReferenceMode::Preview)
                    .await
                    .is_err()
            );
        }
        assert!(
            collect_public_references(EXAMPLE, "main", ReferenceMode::Preview)
                .await
                .is_err()
        );
        Ok(())
    }

    #[cfg(not(feature = "live"))]
    #[tokio::test]
    async fn a_manifest_cannot_enable_live_transport_by_itself() -> TestResult {
        let mut doc: Value = serde_json::from_slice(EXAMPLE)?;
        doc["policy"]["live_enabled"] = json!(true);
        let raw = serde_json::to_vec(&doc)?;
        assert!(
            collect_public_references(&raw, REVISION, ReferenceMode::Live)
                .await
                .is_err()
        );
        Ok(())
    }
}
