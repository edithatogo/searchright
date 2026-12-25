//! Explicit local metadata collection. The generic review/MCP execution authority is unchanged.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use evidence_search_core::{ProviderError, ProviderRegistry};
use searchright_contracts::{
    BibliographicRecord, COMPILED_STRATEGY_SCHEMA_VERSION, CompiledStrategy,
    DATASET_COLLECTION_SCHEMA_VERSION, DatasetCollection, DatasetCollectionManifest,
    DatasetCollectionRequest, DatasetCollectionSource, DatasetCollectionStatus, ProviderPage,
    SearchDialect, SearchRequest, StrategyWarning, TranslationFidelity, Validate,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// Deterministic normalized pages for one manifest request; no network or stored credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetSourceFixture {
    /// Unique manifest request identity.
    pub request_id: String,
    /// Ordered pages. Each preceding `next_cursor` selects the next page.
    pub pages: Vec<ProviderPage>,
}

/// Explicit fixture input for the same collection operation and shared provider runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetCollectionFixtures {
    /// Exactly one fixture entry for each manifest request.
    pub requests: Vec<DatasetSourceFixture>,
}

pub(crate) fn invalid(message: &str) -> ProviderError {
    ProviderError::InvalidRequest(message.to_owned())
}

fn validate_inputs(
    manifest: &DatasetCollectionManifest,
    revision: &str,
) -> Result<(), ProviderError> {
    manifest
        .validate()
        .map_err(|_| invalid("invalid dataset collection manifest"))?;
    if revision.len() != 40
        || !revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid(
            "producer revision must be a full lowercase Git SHA",
        ));
    }
    Ok(())
}

/// Construct the exact shared-runtime native request without executing it.
pub fn dataset_search_request(
    manifest: &DatasetCollectionManifest,
    source: &DatasetCollectionRequest,
) -> Result<SearchRequest, ProviderError> {
    manifest
        .validate()
        .map_err(|_| invalid("invalid dataset collection manifest"))?;
    source
        .validate()
        .map_err(|_| invalid("invalid dataset collection request"))?;
    let declaration = serde_json::to_vec(source)?;
    let digest = Sha256::digest(&declaration)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(SearchRequest {
        review_id: manifest.profile_id.clone(), run_id: manifest.collection_id.clone(),
        strategy: CompiledStrategy {
            schema_version: COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
            strategy_id: source.request_id.clone(),
            dialect: SearchDialect::Custom(format!("{}.native", source.provider_id)),
            query: source.native_query.clone(),
            warnings: vec![StrategyWarning { code: "native_query_passthrough".to_owned(),
                message: "Exact means unchanged source-native input, not cross-source equivalence; DataCite uses the explicit Dataset resource filter".to_owned(), review_required: false }],
            fidelity: TranslationFidelity::Exact, review_required: false, loss_codes: Vec::new(),
            compilation_hash: digest, compiler_version: "dataset-native-v1".to_owned(),
        },
        cursor: None, page_size: source.page_size, policy: manifest.policy.clone(),
    })
}

fn empty_collection(
    manifest: &DatasetCollectionManifest,
    revision: &str,
) -> Result<DatasetCollection, ProviderError> {
    validate_inputs(manifest, revision)?;
    Ok(DatasetCollection {
        schema_version: DATASET_COLLECTION_SCHEMA_VERSION.to_owned(),
        collection_id: manifest.collection_id.clone(),
        profile_id: manifest.profile_id.clone(),
        producer_revision: revision.to_owned(),
        generated_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
        scientific_admission: false,
        sources: Vec::new(),
        records: Vec::new(),
    })
}

fn safe_text(value: &serde_json::Value, maximum: usize) -> bool {
    value
        .as_str()
        .is_some_and(|text| text.len() <= maximum && !text.contains('\0'))
}

fn public_metadata(record: &BibliographicRecord, provider: &str) -> bool {
    if record.title.len() > 16_384
        || record.abstract_text.is_some()
        || !record.authors.is_empty()
        || record.container_title.is_some()
        || !record.languages.is_empty()
        || !record.subjects.is_empty()
        || !record.urls.is_empty()
        || record.publication_year.is_some()
        || record.publication_date.is_some()
        || record.native_id.len() > 2_048
        || record.record_id.len() > 4_096
        || record.identifiers.other.len() != 1
        || record.identifiers.pmid.is_some()
        || record.identifiers.pmcid.is_some()
        || record.identifiers.openalex.is_some()
        || record.identifiers.trial_registration.is_some()
        || record.identifiers.isbn.is_some()
    {
        return false;
    }
    let Some(metadata) = record.provider_metadata.as_object() else {
        return false;
    };
    let Some(source) = metadata.get("source").and_then(serde_json::Value::as_str) else {
        return false;
    };
    if source.is_empty()
        || source.len() > 128
        || !source
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
        || metadata
            .get("accession")
            .and_then(serde_json::Value::as_str)
            != Some(record.native_id.as_str())
        || record
            .identifiers
            .other
            .get(&format!("{provider}:{source}"))
            != Some(&record.native_id)
        || record.identifiers.doi.as_deref()
            != (provider == "datacite").then_some(record.native_id.as_str())
    {
        return false;
    }
    match (&record.kind, provider) {
        (searchright_contracts::RecordKind::Dataset, _) => {}
        (searchright_contracts::RecordKind::Other(kind), "omicsdi")
            if kind == "omicsdi_literature_mirror" => {}
        (searchright_contracts::RecordKind::Other(kind), "geo") if kind == "geo_non_series" => {}
        _ => return false,
    }
    if ![
        "source",
        "accession",
        "taxonomy_ids",
        "rights_status",
        "file_availability",
    ]
    .iter()
    .all(|key| metadata.contains_key(*key))
    {
        return false;
    }
    // Relation projection is independent of dataset-query exhaustion. Legacy
    // exports omit both fields; new markers must be paired and source-specific.
    match (
        metadata.get("related_identifiers_total"),
        metadata.get("related_identifiers_truncated"),
    ) {
        (None, None) => {}
        (Some(total), Some(truncated)) if provider == "datacite" => {
            let (Some(total), Some(truncated), Some(relations)) = (
                total.as_u64(),
                truncated.as_bool(),
                metadata
                    .get("related_identifiers")
                    .and_then(serde_json::Value::as_array),
            ) else {
                return false;
            };
            if relations.len() as u64 != total.min(128) || truncated != (total > 128) {
                return false;
            }
        }
        _ => return false,
    }
    metadata.iter().all(|(key, value)| match key.as_str() {
        "source" | "accession" => safe_text(value, 2_048),
        "rights_status" | "file_availability" => value.as_str() == Some("unverified"),
        "taxonomy_ids" => value.as_array().is_some_and(|values| {
            values.len() <= 128
                && values.iter().all(|value| {
                    value.as_str().is_some_and(|text| {
                        !text.is_empty()
                            && text.len() <= 16
                            && text.bytes().all(|byte| byte.is_ascii_digit())
                    })
                })
        }),
        "assay_labels" => value.as_array().is_some_and(|labels| {
            labels.len() <= 32 && labels.iter().all(|label| safe_text(label, 4_096))
        }),
        "version" | "metadata_updated_at" | "metadata_created_at" | "entry_type" => {
            safe_text(value, 256)
        }
        "assay_type" | "organism_label" | "reported_platform_ids" => safe_text(value, 4_096),
        "source_query_translation" => safe_text(value, 16_384),
        "reported_sample_count" | "related_identifiers_total" => value.as_u64().is_some(),
        "related_identifiers_truncated" => value.as_bool().is_some(),
        "sample_count_unit" => value.as_str() == Some("source_samples"),
        "related_identifiers" => value.as_array().is_some_and(|relations| {
            relations.len() <= 128
                && relations.iter().all(|relation| {
                    relation.as_object().is_some_and(|relation| {
                        relation.len() == 3
                            && relation
                                .get("relation_type")
                                .is_some_and(|value| safe_text(value, 128))
                            && relation
                                .get("identifier_type")
                                .is_some_and(|value| safe_text(value, 128))
                            && relation
                                .get("identifier")
                                .is_some_and(|value| safe_text(value, 2_048))
                    })
                })
        }),
        _ => false,
    })
}

fn malformed_failure_code(provider: &str, message: &str) -> &'static str {
    // Export fixed rule identifiers, never diagnostic messages or response text.
    match (provider, message) {
        ("omicsdi" | "datacite" | "geo", "invalid JSON response; body redacted") => {
            "invalid_response.json_decode"
        }
        ("omicsdi", message)
            if message.starts_with("OmicsDI count and requested page are inconsistent ") =>
        {
            "invalid_response.omicsdi.page_count"
        }
        (
            "omicsdi",
            "OmicsDI reports an error"
            | "missing or malformed OmicsDI count"
            | "missing or malformed OmicsDI datasets",
        ) => "invalid_response.omicsdi.envelope",
        (
            "omicsdi",
            "record identity is missing or malformed"
            | "duplicate record identity in page"
            | "invalid source-qualified dataset identity",
        ) => "invalid_response.omicsdi.identity",
        ("omicsdi", "organisms must be an array") => "invalid_response.omicsdi.taxonomy_shape",
        ("omicsdi", "organism must be an object") => "invalid_response.omicsdi.taxonomy_object",
        ("omicsdi", "missing organism accession") => "invalid_response.omicsdi.taxonomy_missing",
        ("omicsdi", "organism accession is a JSON number") => {
            "invalid_response.omicsdi.taxonomy_number"
        }
        ("omicsdi", "organism accession is not text") => "invalid_response.omicsdi.taxonomy_type",
        ("omicsdi", "organism accession exceeds metadata budget") => {
            "invalid_response.omicsdi.taxonomy_budget"
        }
        ("omicsdi", "organism accession is not decimal text") => {
            "invalid_response.omicsdi.taxonomy_format"
        }
        ("omicsdi", "invalid declared omics labels" | "invalid declared omics label") => {
            "invalid_response.omicsdi.assay"
        }
        ("omicsdi", "missing or malformed OmicsDI source") => {
            "invalid_response.omicsdi.source_missing"
        }
        ("omicsdi", "missing or malformed OmicsDI accession") => {
            "invalid_response.omicsdi.accession_missing"
        }
        ("omicsdi", "invalid OmicsDI source format") => "invalid_response.omicsdi.source_format",
        ("omicsdi", "invalid OmicsDI accession format") => {
            "invalid_response.omicsdi.accession_format"
        }
        ("omicsdi", "record is not an object or reports an error") => {
            "invalid_response.omicsdi.row"
        }
        (
            "omicsdi",
            "dataset title exceeds metadata budget" | "missing or malformed OmicsDI title",
        ) => "invalid_response.omicsdi.title",
        (
            "datacite",
            "missing cursor links"
            | "invalid next cursor link"
            | "next cursor link changed the fixed endpoint"
            | "next cursor link changed query or filters"
            | "missing next cursor"
            | "DataCite cursor did not advance",
        ) => "invalid_response.datacite.cursor",
        (
            "datacite",
            "DataCite reports an error" | "missing DataCite total" | "missing DataCite records",
        ) => "invalid_response.datacite.envelope",
        (
            "datacite",
            "DataCite page exceeds declared count or budget"
            | "first DataCite page ended before its reported total"
            | "empty DataCite page before exhaustion",
        ) => "invalid_response.datacite.page_count",
        ("datacite", "missing or malformed DataCite record ID") => {
            "invalid_response.datacite.identity.id"
        }
        ("datacite", "missing DOI attributes") => "invalid_response.datacite.identity.attributes",
        ("datacite", "invalid DataCite row type") => "invalid_response.datacite.identity.row_type",
        ("datacite", "DataCite DOI does not match record ID") => {
            "invalid_response.datacite.identity.doi_binding"
        }
        ("datacite", "invalid DataCite DOI shape") => {
            "invalid_response.datacite.identity.doi_format"
        }
        ("datacite", "duplicate DataCite DOI within page") => {
            "invalid_response.datacite.identity.duplicate"
        }
        ("datacite", "DataCite resource is not a Dataset") => {
            "invalid_response.datacite.identity.resource_type"
        }
        ("datacite", "DataCite record is not Findable") => {
            "invalid_response.datacite.identity.state"
        }
        (
            "datacite",
            "invalid, duplicate or non-Findable dataset DOI"
            | "record identity is missing or malformed",
        ) => "invalid_response.datacite.identity",
        ("datacite", "missing dataset title" | "missing or malformed DataCite title") => {
            "invalid_response.datacite.title"
        }
        ("datacite", "missing or malformed DataCite relation type") => {
            "invalid_response.datacite.related_identifier.relation_type"
        }
        ("datacite", "missing or malformed DataCite related identifier type") => {
            "invalid_response.datacite.related_identifier.identifier_type"
        }
        ("datacite", "missing or malformed DataCite related identifier") => {
            "invalid_response.datacite.related_identifier.identifier"
        }
        ("datacite", "invalid related identifier collection") => {
            "invalid_response.datacite.related_identifier"
        }
        ("datacite", "related identifier collection exceeds metadata budget") => {
            "invalid_response.datacite.related_identifier_budget"
        }
        ("datacite", "metadata text exceeds allowed shape or budget") => {
            "invalid_response.datacite.metadata_text"
        }
        ("datacite", "invalid version or metadata timestamp") => {
            "invalid_response.datacite.version_timestamp"
        }
        _ => "invalid_response",
    }
}

pub(crate) fn failure_code(error: &ProviderError) -> String {
    match error {
        ProviderError::HttpStatus { status, .. } => format!("http_status_{status}"),
        ProviderError::Timeout { .. } => "timeout".to_owned(),
        ProviderError::RateLimited { .. } => "rate_limited".to_owned(),
        ProviderError::BudgetExceeded {
            kind: "response_bytes",
            ..
        } => "budget_exceeded.response_bytes".to_owned(),
        ProviderError::BudgetExceeded {
            kind: "total_timeout_seconds",
            ..
        } => "budget_exceeded.total_timeout_seconds".to_owned(),
        ProviderError::BudgetExceeded {
            kind: "subrequests_per_page",
            ..
        } => "budget_exceeded.subrequests_per_page".to_owned(),
        ProviderError::BudgetExceeded { .. } => "budget_exceeded".to_owned(),
        ProviderError::LiveDisabled(_) => "live_disabled".to_owned(),
        ProviderError::NotRegistered(_) => "not_registered".to_owned(),
        ProviderError::MalformedResponse {
            provider, message, ..
        } => malformed_failure_code(provider, message).to_owned(),
        ProviderError::InvalidRecord { .. } => "invalid_response.record_contract".to_owned(),
        ProviderError::PolicyViolation { .. } => "policy_violation".to_owned(),
        _ => "provider_failed".to_owned(),
    }
}

async fn append_source(
    export: &mut DatasetCollection,
    manifest: &DatasetCollectionManifest,
    source: &DatasetCollectionRequest,
    registry: &ProviderRegistry,
) -> Result<(), ProviderError> {
    let request = dataset_search_request(manifest, source)?;
    let outcome = registry
        .execute(&source.provider_id, request.clone(), &source.source_label)
        .await;
    let mut result = DatasetCollectionSource {
        request_id: source.request_id.clone(),
        provider_id: source.provider_id.clone(),
        source_label: source.source_label.clone(),
        native_query: source.native_query.clone(),
        request,
        status: DatasetCollectionStatus::Failed,
        receipt: None,
        error_code: None,
    };
    match outcome {
        Ok(outcome) => {
            let mut ids = BTreeSet::new();
            if outcome.records.iter().any(|record| {
                !ids.insert(&record.record_id) || !public_metadata(record, &source.provider_id)
            }) {
                result.error_code = Some("invalid_metadata_sequence".to_owned());
            } else {
                result.status = if outcome.complete {
                    DatasetCollectionStatus::Complete
                } else {
                    DatasetCollectionStatus::Partial
                };
                result.receipt = Some(outcome.receipt);
                export.records.extend(outcome.records);
            }
        }
        Err(error) => result.error_code = Some(failure_code(&error)),
    }
    export.sources.push(result);
    Ok(())
}

/// Collect explicitly registered providers through the shared bounded runtime.
/// Failed sources are retained as failures; unrelated successful records remain available.
pub async fn collect_dataset_metadata(
    manifest: &DatasetCollectionManifest,
    revision: &str,
    registry: &ProviderRegistry,
) -> Result<DatasetCollection, ProviderError> {
    let mut export = empty_collection(manifest, revision)?;
    for source in &manifest.requests {
        append_source(&mut export, manifest, source, registry).await?;
    }
    export
        .validate()
        .map_err(|_| invalid("dataset collection failed final binding validation"))?;
    Ok(export)
}

/// Execute normalized fixture pages through the same runtime; refuses a live-enabled manifest.
pub async fn collect_dataset_fixtures(
    manifest: &DatasetCollectionManifest,
    revision: &str,
    fixtures: &DatasetCollectionFixtures,
) -> Result<DatasetCollection, ProviderError> {
    let mut export = empty_collection(manifest, revision)?;
    if manifest.policy.live_enabled {
        return Err(invalid("fixture collection requires live_enabled=false"));
    }
    let fixture_map: BTreeMap<_, _> = fixtures
        .requests
        .iter()
        .map(|fixture| (&fixture.request_id, fixture))
        .collect();
    if fixture_map.len() != fixtures.requests.len()
        || fixture_map.len() != manifest.requests.len()
        || manifest
            .requests
            .iter()
            .any(|request| !fixture_map.contains_key(&request.request_id))
    {
        return Err(invalid(
            "fixtures must bind exactly once to every manifest request",
        ));
    }
    for source in &manifest.requests {
        let fixture = fixture_map
            .get(&source.request_id)
            .ok_or_else(|| invalid("missing source fixture"))?;
        if fixture.pages.len() > 1_000 {
            return Err(invalid("too many fixture pages"));
        }
        let mut pages = BTreeMap::new();
        let mut cursor = None;
        for page in &fixture.pages {
            if page.records.len() > 100 || pages.insert(cursor, page.clone()).is_some() {
                return Err(invalid("invalid fixture page sequence or record budget"));
            }
            cursor = page.next_cursor.clone();
        }
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(searchright_connectors::FixtureProvider::new(
            &source.provider_id,
            &source.source_label,
            pages,
        )))?;
        append_source(&mut export, manifest, source, &registry).await?;
    }
    export
        .validate()
        .map_err(|_| invalid("dataset fixture collection failed final binding validation"))?;
    Ok(export)
}

/// Explicit local live execution. The opt-in feature and manifest permission are both required.
pub async fn collect_live_dataset_metadata(
    manifest: &DatasetCollectionManifest,
    revision: &str,
) -> Result<DatasetCollection, ProviderError> {
    validate_inputs(manifest, revision)?;
    if !manifest.policy.live_enabled {
        return Err(invalid(
            "live collection requires manifest live_enabled=true",
        ));
    }
    #[cfg(feature = "live")]
    {
        let mut registry = ProviderRegistry::new();
        searchright_connectors::register_dataset_live_providers(&mut registry)?;
        collect_dataset_metadata(manifest, revision, &registry).await
    }
    #[cfg(not(feature = "live"))]
    {
        Err(invalid(
            "live collection requires the compiled searchright/live feature",
        ))
    }
}

#[cfg(test)]
mod failure_tests {
    use super::{ProviderError, failure_code, public_metadata};
    use searchright_connectors::{DataCiteRequest, parse_datacite_page, parse_omicsdi_page};
    use serde_json::json;

    #[test]
    fn dataset_parser_failures_have_distinct_redacted_codes()
    -> Result<(), Box<dyn std::error::Error>> {
        let omics = json!({"count": 7, "datasets": []});
        let error = parse_omicsdi_page(&omics, 2, 2)
            .err()
            .ok_or("short page must fail")?;
        assert_eq!(failure_code(&error), "invalid_response.omicsdi.page_count");

        let omics = json!({"count": 1, "datasets": [{
            "source": "geo", "id": "GSE1", "title": "Example",
            "organisms": [{"acc": "unknown"}]
        }]});
        let error = parse_omicsdi_page(&omics, 0, 1)
            .err()
            .ok_or("invalid taxonomy must fail")?;
        assert_eq!(
            failure_code(&error),
            "invalid_response.omicsdi.taxonomy_format"
        );

        let request = DataCiteRequest {
            query: "Fabry".to_owned(),
            cursor: None,
            page_size: 50,
        };
        let payload = json!({
            "meta": {"total": 1},
            "data": [],
            "links": {"next": "https://example.invalid/dois"}
        });
        let error = parse_datacite_page(&payload, &request)
            .err()
            .ok_or("changed endpoint must fail")?;
        assert_eq!(failure_code(&error), "invalid_response.datacite.cursor");

        let payload = json!({
            "meta": {"total": 1},
            "data": [{"id": "10.1234/example", "type": "dois", "attributes": {
                "doi": "10.1234/example", "state": "findable",
                "types": {"resourceTypeGeneral": "Dataset"},
                "titles": [{"title": "Example"}], "relatedIdentifiers": "invalid"
            }}],
            "links": {"next": null}
        });
        let error = parse_datacite_page(&payload, &request)
            .err()
            .ok_or("bad relations must fail")?;
        assert_eq!(
            failure_code(&error),
            "invalid_response.datacite.related_identifier"
        );
        Ok(())
    }

    #[test]
    fn malformed_omicsdi_fields_have_distinct_codes() -> Result<(), Box<dyn std::error::Error>> {
        for (row, expected) in [
            (
                json!({"source":"geo","id":"SYNTH","title":""}),
                "invalid_response.omicsdi.title",
            ),
            (
                json!({"source":"geo","id":"10.1234/example","title":"Synthetic"}),
                "invalid_response.omicsdi.accession_format",
            ),
            (
                json!({"source":"geo","id":"SYNTH","title":"Synthetic",
                       "organisms":[{}]}),
                "invalid_response.omicsdi.taxonomy_missing",
            ),
            (
                json!({"source":"","id":"SYNTH","title":"Synthetic"}),
                "invalid_response.omicsdi.source_missing",
            ),
        ] {
            let error = parse_omicsdi_page(&json!({"count":1,"datasets":[row]}), 0, 1)
                .err()
                .ok_or("invalid field was accepted")?;
            assert_eq!(failure_code(&error), expected);
        }
        Ok(())
    }

    #[test]
    fn related_identifier_projection_markers_require_a_consistent_pair()
    -> Result<(), Box<dyn std::error::Error>> {
        let request = DataCiteRequest {
            query: "synthetic".to_owned(),
            cursor: None,
            page_size: 1,
        };
        let relation = json!({
            "relationType":"HasPart",
            "relatedIdentifierType":"DOI",
            "relatedIdentifier":"10.1234/example"
        });
        let payload = json!({
            "meta":{"total":1},
            "data":[{"id":"10.1234/dataset","type":"dois","attributes":{
                "doi":"10.1234/dataset","state":"findable",
                "types":{"resourceTypeGeneral":"Dataset"},
                "titles":[{"title":"Synthetic"}],
                "relatedIdentifiers":vec![relation;129]
            }}],
            "links":{"next":null}
        });
        let page = parse_datacite_page(&payload, &request)?;
        let record = page.records.first().ok_or("missing projected dataset")?;
        assert!(public_metadata(record, "datacite"));
        assert_eq!(
            record.provider_metadata.get("related_identifiers_total"),
            Some(&json!(129))
        );
        assert_eq!(
            record
                .provider_metadata
                .get("related_identifiers_truncated"),
            Some(&json!(true))
        );
        for (key, value) in [
            ("related_identifiers_total", json!(true)),
            ("related_identifiers_total", json!(-1)),
            ("related_identifiers_total", json!(128)),
            ("related_identifiers_total", json!("129")),
            ("related_identifiers_truncated", json!(false)),
            ("related_identifiers_truncated", json!("true")),
            ("related_identifiers", json!([])),
        ] {
            let mut invalid = record.clone();
            let metadata = invalid
                .provider_metadata
                .as_object_mut()
                .ok_or("metadata is not an object")?;
            metadata.insert(key.to_owned(), value);
            assert!(!public_metadata(&invalid, "datacite"));
        }
        for field in ["related_identifiers_total", "related_identifiers_truncated"] {
            let mut invalid = record.clone();
            invalid
                .provider_metadata
                .as_object_mut()
                .ok_or("metadata is not an object")?
                .remove(field);
            assert!(!public_metadata(&invalid, "datacite"));
        }
        let mut legacy = record.clone();
        let metadata = legacy
            .provider_metadata
            .as_object_mut()
            .ok_or("metadata is not an object")?;
        metadata.remove("related_identifiers_total");
        metadata.remove("related_identifiers_truncated");
        assert!(public_metadata(&legacy, "datacite"));

        let mut omics = parse_omicsdi_page(
            &json!({"count": 1, "datasets": [{
                "source": "geo", "id": "SYNTH", "title": "Synthetic"
            }]}),
            0,
            1,
        )?
        .records
        .pop()
        .ok_or("missing OmicsDI record")?;
        let metadata = omics
            .provider_metadata
            .as_object_mut()
            .ok_or("metadata is not an object")?;
        metadata.insert("related_identifiers".to_owned(), json!([]));
        metadata.insert("related_identifiers_total".to_owned(), json!(0));
        metadata.insert("related_identifiers_truncated".to_owned(), json!(false));
        assert!(!public_metadata(&omics, "omicsdi"));
        Ok(())
    }

    #[test]
    fn datacite_identity_diagnostics_are_field_specific_and_redacted()
    -> Result<(), Box<dyn std::error::Error>> {
        let request = DataCiteRequest {
            query: "synthetic".to_owned(),
            cursor: None,
            page_size: 2,
        };
        let payload = json!({
            "meta": {"total": 1},
            "data": [{"id": "10.1234/private-marker", "type": "dois", "attributes": {
                "doi": "10.1234/private-marker", "state": "findable",
                "types": {"resourceTypeGeneral": "Dataset"},
                "titles": [{"title": "private-marker"}],
                "relatedIdentifiers": [{
                    "relationType": "HasPart", "relatedIdentifierType": "DOI",
                    "relatedIdentifier": "10.1234/private-marker-part"
                }]
            }}],
            "links": {"next": null}
        });
        let check =
            |value: &serde_json::Value, expected: &str| -> Result<(), Box<dyn std::error::Error>> {
                let error = parse_datacite_page(value, &request)
                    .err()
                    .ok_or("malformed synthetic source was accepted")?;
                assert_eq!(
                    failure_code(&error),
                    format!("invalid_response.datacite.{expected}")
                );
                assert!(!error.to_string().contains("private-marker"));
                assert!(!failure_code(&error).contains("private-marker"));
                Ok(())
            };
        for (pointer, value, expected) in [
            ("/data/0/id", json!(null), "identity.id"),
            ("/data/0/id", json!(true), "identity.id"),
            ("/data/0/id", json!(" "), "identity.id"),
            ("/data/0/attributes", json!(null), "identity.attributes"),
            ("/data/0/type", json!("unexpected"), "identity.row_type"),
            (
                "/data/0/attributes/doi",
                json!("10.1234/other"),
                "identity.doi_binding",
            ),
            (
                "/data/0/attributes/types/resourceTypeGeneral",
                json!("Text"),
                "identity.resource_type",
            ),
            (
                "/data/0/attributes/state",
                json!("registered"),
                "identity.state",
            ),
            ("/data/0/attributes/titles/0/title", json!(null), "title"),
            ("/data/0/attributes/titles/0/title", json!(" "), "title"),
            (
                "/data/0/attributes/relatedIdentifiers/0/relationType",
                json!(null),
                "related_identifier.relation_type",
            ),
            (
                "/data/0/attributes/relatedIdentifiers/0/relatedIdentifierType",
                json!(true),
                "related_identifier.identifier_type",
            ),
            (
                "/data/0/attributes/relatedIdentifiers/0/relatedIdentifier",
                json!(true),
                "related_identifier.identifier",
            ),
            (
                "/data/0/attributes/relatedIdentifiers/0/relatedIdentifier",
                json!(" "),
                "related_identifier.identifier",
            ),
            (
                "/data/0/attributes/titles/0/title",
                json!("x".repeat(16_385)),
                "metadata_text",
            ),
            (
                "/data/0/attributes/titles/0/title",
                json!("private-marker\u{0000}"),
                "metadata_text",
            ),
        ] {
            let mut invalid = payload.clone();
            *invalid
                .pointer_mut(pointer)
                .ok_or("missing fixture field")? = value;
            check(&invalid, expected)?;
        }

        let mut invalid = payload.clone();
        for pointer in ["/data/0/id", "/data/0/attributes/doi"] {
            *invalid
                .pointer_mut(pointer)
                .ok_or("missing fixture field")? = json!("private-marker");
        }
        check(&invalid, "identity.doi_format")?;

        let mut duplicate = payload.clone();
        let row = duplicate.pointer("/data/0").ok_or("missing row")?.clone();
        duplicate
            .get_mut("data")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("missing rows")?
            .push(row);
        *duplicate
            .pointer_mut("/meta/total")
            .ok_or("missing total")? = json!(2);
        check(&duplicate, "identity.duplicate")?;

        let mut beyond_limit = payload.clone();
        let relation = payload
            .pointer("/data/0/attributes/relatedIdentifiers/0")
            .ok_or("missing relation")?
            .clone();
        let mut relations = vec![relation; 128];
        relations.push(json!({
            "relationType": "HasPart", "relatedIdentifierType": "DOI",
            "relatedIdentifier": true
        }));
        *beyond_limit
            .pointer_mut("/data/0/attributes/relatedIdentifiers")
            .ok_or("missing relations")? = json!(relations);
        check(&beyond_limit, "related_identifier.identifier")?;

        let mut optional = payload;
        let attributes = optional
            .pointer_mut("/data/0/attributes")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or("missing attributes")?;
        for field in ["relatedIdentifiers", "version", "created", "updated"] {
            attributes.insert(field.to_owned(), json!(null));
        }
        assert!(parse_datacite_page(&optional, &request).is_ok());
        Ok(())
    }

    #[test]
    fn budget_categories_do_not_export_unknown_kinds_or_limits() {
        for (kind, expected) in [
            ("response_bytes", "budget_exceeded.response_bytes"),
            (
                "total_timeout_seconds",
                "budget_exceeded.total_timeout_seconds",
            ),
            (
                "subrequests_per_page",
                "budget_exceeded.subrequests_per_page",
            ),
            ("untrusted-secret-marker", "budget_exceeded"),
        ] {
            let error = ProviderError::BudgetExceeded {
                kind,
                limit: 123_456,
            };
            assert_eq!(failure_code(&error), expected);
            assert!(!failure_code(&error).contains("123456"));
            assert!(!failure_code(&error).contains("secret-marker"));
        }
    }

    #[test]
    fn taxonomy_shape_codes_remain_fixed_and_redacted() -> Result<(), Box<dyn std::error::Error>> {
        for (organisms, code) in [
            (json!({}), "taxonomy_shape"),
            (json!([null]), "taxonomy_object"),
            (json!([{}]), "taxonomy_missing"),
            (json!([{"acc": null}]), "taxonomy_missing"),
            (json!([{"acc": 9606}]), "taxonomy_number"),
            (json!([{"acc": true}]), "taxonomy_type"),
            (json!([{"acc": "1".repeat(17)}]), "taxonomy_budget"),
            (json!([{"acc": "secret-marker"}]), "taxonomy_format"),
        ] {
            let error = parse_omicsdi_page(
                &json!({"count": 1, "datasets": [{
                    "source": "geo", "id": "SYNTH", "title": "Synthetic",
                    "organisms": organisms
                }]}),
                0,
                1,
            )
            .err()
            .ok_or("malformed taxonomy was accepted")?;
            assert_eq!(
                failure_code(&error),
                format!("invalid_response.omicsdi.{code}")
            );
            assert!(!error.to_string().contains("secret-marker"));
        }
        Ok(())
    }

    #[test]
    fn arbitrary_error_text_and_record_identity_never_enter_codes() {
        let error = ProviderError::MalformedResponse {
            provider: "datacite".to_owned(),
            format: "JSON",
            message: "unrecognized response containing contact@example.invalid".to_owned(),
        };
        assert_eq!(failure_code(&error), "invalid_response");
        let error = ProviderError::InvalidRecord {
            provider: "omicsdi".to_owned(),
            record_id: "private-identity".to_owned(),
            message: "untrusted provider message".to_owned(),
        };
        assert_eq!(failure_code(&error), "invalid_response.record_contract");
    }
}
