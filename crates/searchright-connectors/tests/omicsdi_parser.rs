//! Synthetic `OmicsDI` response tests; no live requests or patient metadata.
use evidence_search_contracts::{RecordKind, Validate};
use searchright_connectors::{OmicsDiRequest, parse_omicsdi_page};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn exact_query_and_offset_are_encoded_on_fixed_https_host() -> TestResult {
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
    assert_eq!(pairs.get("start").map(std::borrow::Cow::as_ref), Some("20"));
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
