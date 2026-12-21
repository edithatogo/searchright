//! Collection completion, source isolation, record binding and projection boundaries.
#![allow(
    clippy::indexing_slicing,
    reason = "fixed synthetic JSON fixtures deliberately fail the test on shape drift"
)]
use searchright::collection::{DatasetCollectionFixtures, collect_dataset_fixtures};
use searchright::contracts::{DatasetCollectionManifest, DatasetCollectionStatus, Validate};

const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

fn inputs() -> Result<(DatasetCollectionManifest, DatasetCollectionFixtures), serde_json::Error> {
    Ok((
        serde_json::from_str(include_str!(
            "../../../contracts/examples/dataset-collection-manifest.v1.json"
        ))?,
        serde_json::from_str(include_str!(
            "../../../tests/fixtures/dataset-collection-pages.json"
        ))?,
    ))
}

#[tokio::test]
async fn live_collection_rejects_manifest_without_permission()
-> Result<(), Box<dyn std::error::Error>> {
    let (manifest, _) = inputs()?;
    let result = searchright::collection::collect_live_dataset_metadata(&manifest, REVISION).await;
    assert!(matches!(
        result,
        Err(evidence_search_core::ProviderError::InvalidRequest(message))
            if message == "live collection requires manifest live_enabled=true"
    ));
    Ok(())
}

#[cfg(not(feature = "live"))]
#[tokio::test]
async fn live_collection_rejects_enabled_manifest_without_compiled_feature()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut manifest, _) = inputs()?;
    manifest.policy.live_enabled = true;
    let result = searchright::collection::collect_live_dataset_metadata(&manifest, REVISION).await;
    assert!(matches!(
        result,
        Err(evidence_search_core::ProviderError::InvalidRequest(message))
            if message == "live collection requires the compiled searchright/live feature"
    ));
    Ok(())
}

#[tokio::test]
async fn fixture_export_is_metadata_only_and_every_record_binds_to_exact_receipt()
-> Result<(), Box<dyn std::error::Error>> {
    let (manifest, fixtures) = inputs()?;
    let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    export.validate()?;
    assert!(!export.scientific_admission);
    assert_eq!(export.records.len(), 3);
    assert_eq!(export.sources.len(), 3);
    for (source, expected) in export.sources.iter().zip(&manifest.requests) {
        assert_eq!(source.status, DatasetCollectionStatus::Complete);
        assert_eq!(source.native_query, expected.native_query);
        let receipt = source.receipt.as_ref().ok_or("receipt missing")?;
        assert_eq!(receipt.records_retrieved, 1);
        assert_eq!(receipt.execution_mode, "fixture");
        assert_eq!(receipt.policy, manifest.policy);
        assert_eq!(
            export
                .records
                .iter()
                .filter(|record| record.source_receipt_id == receipt.receipt_id)
                .count(),
            1
        );
    }
    let mut corrupted = export;
    corrupted.records.pop();
    assert!(corrupted.validate().is_err());
    Ok(())
}

#[tokio::test]
async fn budget_truncation_and_failure_remain_distinct_and_isolated()
-> Result<(), Box<dyn std::error::Error>> {
    let (manifest, mut fixtures) = inputs()?;
    fixtures
        .requests
        .first_mut()
        .ok_or("fixture missing")?
        .pages
        .first_mut()
        .ok_or("page missing")?
        .next_cursor = Some("more".to_owned());
    fixtures
        .requests
        .get_mut(1)
        .ok_or("fixture missing")?
        .pages
        .clear();
    let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    assert_eq!(
        export.sources.first().ok_or("source missing")?.status,
        DatasetCollectionStatus::Partial
    );
    let failed = export.sources.get(1).ok_or("source missing")?;
    assert_eq!(failed.status, DatasetCollectionStatus::Failed);
    assert!(failed.receipt.is_none());
    assert!(failed.error_code.is_some());
    assert_eq!(
        export.sources.get(2).ok_or("source missing")?.status,
        DatasetCollectionStatus::Complete
    );
    assert_eq!(export.records.len(), 2);
    export.validate()?;
    Ok(())
}

#[tokio::test]
async fn exact_record_limit_at_end_is_complete_but_truncated_page_is_partial()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut manifest, mut fixtures) = inputs()?;
    manifest.policy.max_records = 1;
    let exact = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    assert!(
        exact
            .sources
            .iter()
            .all(|source| source.status == DatasetCollectionStatus::Complete)
    );
    let page = fixtures
        .requests
        .first_mut()
        .ok_or("fixture missing")?
        .pages
        .first_mut()
        .ok_or("page missing")?;
    let mut another = page.records.first().ok_or("record missing")?.clone();
    another.record_id.push_str("-second");
    another.native_id.push_str("-second");
    page.records.push(another);
    page.total_available = Some(2);
    let truncated = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    assert_eq!(
        truncated.sources.first().ok_or("source missing")?.status,
        DatasetCollectionStatus::Partial
    );
    assert_eq!(truncated.records.len(), 3);
    Ok(())
}

#[tokio::test]
async fn raw_contact_fields_and_duplicate_rows_fail_the_source_without_leaking()
-> Result<(), Box<dyn std::error::Error>> {
    let (manifest, mut fixtures) = inputs()?;
    let first = fixtures
        .requests
        .first_mut()
        .ok_or("fixture missing")?
        .pages
        .first_mut()
        .ok_or("page missing")?;
    first
        .records
        .first_mut()
        .ok_or("record missing")?
        .provider_metadata["contact_email"] = serde_json::json!("not-exported@example.invalid");
    let second = fixtures
        .requests
        .get_mut(1)
        .ok_or("fixture missing")?
        .pages
        .first_mut()
        .ok_or("page missing")?;
    second
        .records
        .push(second.records.first().ok_or("record missing")?.clone());
    let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    assert_eq!(export.records.len(), 1);
    assert!(
        export
            .sources
            .iter()
            .take(2)
            .all(|source| source.status == DatasetCollectionStatus::Failed)
    );
    assert!(!serde_json::to_string(&export)?.contains("not-exported"));
    Ok(())
}

#[tokio::test]
async fn same_dataset_in_independent_queries_keeps_both_receipt_bindings()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut manifest, mut fixtures) = inputs()?;
    let mut source = manifest.requests.first().ok_or("request missing")?.clone();
    source.request_id = "omicsdi-second-query".to_owned();
    let mut fixture = fixtures.requests.first().ok_or("fixture missing")?.clone();
    fixture.request_id.clone_from(&source.request_id);
    manifest.requests.push(source);
    fixtures.requests.push(fixture);
    let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
    assert_eq!(export.records.len(), 4);
    export.validate()?;
    assert_eq!(
        export.records.first().ok_or("record missing")?.record_id,
        export.records.last().ok_or("record missing")?.record_id
    );
    assert_ne!(
        export
            .records
            .first()
            .ok_or("record missing")?
            .source_receipt_id,
        export
            .records
            .last()
            .ok_or("record missing")?
            .source_receipt_id
    );
    Ok(())
}

#[tokio::test]
async fn fixture_mode_refuses_live_policy_and_manifest_requires_finite_budgets()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut manifest, fixtures) = inputs()?;
    manifest.policy.live_enabled = true;
    assert!(
        collect_dataset_fixtures(&manifest, REVISION, &fixtures)
            .await
            .is_err()
    );
    manifest.policy.live_enabled = false;
    manifest.policy.total_timeout_seconds = None;
    assert!(manifest.validate().is_err());
    Ok(())
}

#[tokio::test]
async fn datacite_later_cursor_end_below_reported_total_is_partial()
-> Result<(), Box<dyn std::error::Error>> {
    use searchright::connectors::{DataCiteRequest, parse_datacite_page};
    use serde_json::json;

    for (first_total, last_total, expected) in [
        (3, 3, DatasetCollectionStatus::Partial),
        (3, 2, DatasetCollectionStatus::Partial),
        (2, 3, DatasetCollectionStatus::Partial),
        (2, 2, DatasetCollectionStatus::Complete),
    ] {
        let (mut manifest, mut fixtures) = inputs()?;
        manifest.policy.max_records = 3;
        manifest.policy.max_pages = 2;
        let request = manifest
            .requests
            .iter_mut()
            .find(|request| request.provider_id == "datacite")
            .ok_or("DataCite manifest request missing")?;
        request.page_size = 1;
        let make_payload = |id: &str, total: u64, next| {
            json!({
                "data":[{"id":id,"type":"dois","attributes":{"doi":id,"state":"findable",
                    "types":{"resourceTypeGeneral":"Dataset"},"titles":[{"title":"Synthetic dataset"}]}}],
                "meta":{"total":total},"links":{"next":next}
            })
        };
        let native = DataCiteRequest {
            query: request.native_query.clone(),
            cursor: None,
            page_size: 1,
        };
        let first = parse_datacite_page(
            &make_payload(
                "10.1234/first",
                first_total,
                Some(
                    "https://api.datacite.org/dois?query=methylation&resource-type-id=dataset&page%5Bsize%5D=1&page%5Bcursor%5D=second",
                ),
            ),
            &native,
        )?;
        let subsequent = DataCiteRequest {
            cursor: first.next_cursor.clone(),
            ..native
        };
        let last = parse_datacite_page(
            &make_payload("10.1234/second", last_total, None),
            &subsequent,
        )?;
        fixtures
            .requests
            .iter_mut()
            .find(|fixture| fixture.request_id == request.request_id)
            .ok_or("DataCite fixture missing")?
            .pages = vec![first, last];

        let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
        export.validate()?;
        let source = export
            .sources
            .iter()
            .find(|source| source.provider_id == "datacite")
            .ok_or("DataCite result missing")?;
        assert_eq!(source.status, expected);
        let receipt = source.receipt.as_ref().ok_or("DataCite receipt missing")?;
        assert_eq!(receipt.records_retrieved, 2);
        assert_eq!(receipt.pages_retrieved, 2);
        assert_eq!(
            receipt
                .warnings
                .iter()
                .any(|warning| warning.starts_with("provider ended before reported total")),
            expected == DatasetCollectionStatus::Partial
        );
        assert!(
            export
                .sources
                .iter()
                .filter(|source| source.provider_id != "datacite")
                .all(|source| source.status == DatasetCollectionStatus::Complete)
        );
    }
    Ok(())
}

#[tokio::test]
async fn relationship_projection_does_not_change_query_completion()
-> Result<(), Box<dyn std::error::Error>> {
    use searchright::connectors::{DataCiteRequest, parse_datacite_page};
    use serde_json::json;

    for (total, more, expected) in [
        (129, false, DatasetCollectionStatus::Complete),
        (1, true, DatasetCollectionStatus::Partial),
    ] {
        let (mut manifest, mut fixtures) = inputs()?;
        manifest.policy.max_records = 1;
        let request = manifest
            .requests
            .iter_mut()
            .find(|request| request.provider_id == "datacite")
            .ok_or("DataCite request missing")?;
        request.page_size = 1;
        let native = DataCiteRequest {
            query: request.native_query.clone(),
            cursor: None,
            page_size: 1,
        };
        let next = DataCiteRequest {
            cursor: Some("second".to_owned()),
            ..native.clone()
        }
        .endpoint()?;
        let relation = json!({
            "relationType": "HasPart",
            "relatedIdentifierType": "DOI",
            "relatedIdentifier": "10.1234/part"
        });
        let page = parse_datacite_page(
            &json!({
                "data": [{"id": "10.1234/dataset", "type": "dois", "attributes": {
                    "doi": "10.1234/dataset", "state": "findable",
                    "types": {"resourceTypeGeneral": "Dataset"},
                    "titles": [{"title": "Synthetic dataset"}],
                    "relatedIdentifiers": vec![relation; total]
                }}],
                "meta": {"total": if more { 2 } else { 1 }},
                "links": {"next": more.then(|| next.to_string())}
            }),
            &native,
        )?;
        fixtures
            .requests
            .iter_mut()
            .find(|fixture| fixture.request_id == request.request_id)
            .ok_or("DataCite fixture missing")?
            .pages = vec![page];
        let export = collect_dataset_fixtures(&manifest, REVISION, &fixtures).await?;
        export.validate()?;
        let source = export
            .sources
            .iter()
            .find(|source| source.provider_id == "datacite")
            .ok_or("DataCite result missing")?;
        assert_eq!(source.status, expected);
        let receipt = source.receipt.as_ref().ok_or("DataCite receipt missing")?;
        assert_eq!(receipt.records_retrieved, 1);
        let record = export
            .records
            .iter()
            .find(|record| record.source_receipt_id == receipt.receipt_id)
            .ok_or("DataCite record missing")?;
        assert_eq!(record.provider_metadata["related_identifiers_total"], total);
        assert_eq!(
            record.provider_metadata["related_identifiers_truncated"],
            total > 128
        );
        assert!(!export.scientific_admission);
    }
    Ok(())
}
