//! Dataset parser boundaries, source identity and scientific-claim separation.
#![allow(
    clippy::indexing_slicing,
    reason = "fixed synthetic JSON fixtures deliberately fail the test on shape drift"
)]
use evidence_search_contracts::RecordKind;
use searchright_connectors::{
    DataCiteRequest, GeoSearchRequest, geo_summary_endpoint, parse_datacite_page,
    parse_geo_search_page, parse_geo_summary_page,
};
use serde_json::{Value, json};

fn datacite() -> Value {
    json!({"data":[{"id":"10.1234/dataset.1","type":"dois","attributes":{
        "doi":"10.1234/dataset.1","state":"findable","types":{"resourceTypeGeneral":"Dataset"},
        "titles":[{"title":"Methylation dataset"}],"version":"1",
        "relatedIdentifiers":[{"relationType":"IsSupplementTo","relatedIdentifierType":"DOI","relatedIdentifier":"10.1234/paper"},
            {"relationType":"IsPreviousVersionOf","relatedIdentifierType":"DOI","relatedIdentifier":"10.1234/dataset.2"}],
        "creators":[{"name":"excluded contact"}],"descriptions":[{"description":"excluded payload"}]
    }}],"meta":{"total":3},"links":{"next":"https://api.datacite.org/dois?query=methylation&resource-type-id=dataset&page%5Bsize%5D=1&page%5Bcursor%5D=opaque-token"}})
}

fn request() -> DataCiteRequest {
    DataCiteRequest {
        query: "methylation".to_owned(),
        cursor: None,
        page_size: 1,
    }
}

#[test]
fn datacite_preserves_dataset_identity_and_version_relations_without_paper_dedup()
-> Result<(), Box<dyn std::error::Error>> {
    let page = parse_datacite_page(&datacite(), &request())?;
    assert_eq!(page.next_cursor.as_deref(), Some("opaque-token"));
    let record = page.records.first().ok_or("missing record")?;
    assert_eq!(record.identifiers.doi.as_deref(), Some("10.1234/dataset.1"));
    assert_eq!(record.kind, RecordKind::Dataset);
    assert_eq!(
        record.provider_metadata["related_identifiers"][0]["identifier"],
        "10.1234/paper"
    );
    assert_eq!(
        record.provider_metadata["related_identifiers"][1]["relation_type"],
        "IsPreviousVersionOf"
    );
    assert!(record.abstract_text.is_none());
    assert!(record.authors.is_empty());
    assert!(record.provider_metadata.get("creators").is_none());
    assert_eq!(record.provider_metadata["rights_status"], "unverified");
    assert_eq!(record.provider_metadata["assay_labels"], json!([]));
    Ok(())
}

#[test]
fn datacite_rejects_changed_cursor_authority_query_filter_and_repeat() {
    for next in [
        "https://other.example/dois?query=methylation&resource-type-id=dataset&page[size]=1&page[cursor]=opaque-token",
        "https://api.datacite.org/dois?query=changed&resource-type-id=dataset&page[size]=1&page[cursor]=opaque-token",
        "https://api.datacite.org/dois?query=methylation&resource-type-id=journal-article&page[size]=1&page[cursor]=opaque-token",
        "https://api.datacite.org/dois?query=methylation&resource-type-id=dataset&page[size]=1&page[cursor]=1",
        "https://api.datacite.org/dois?query=methylation&resource-type-id=dataset&page[size]=1&page[cursor]=token&page[cursor]=other",
    ] {
        let mut payload = datacite();
        payload["links"]["next"] = json!(next);
        assert!(parse_datacite_page(&payload, &request()).is_err());
    }
}

#[test]
fn datacite_fails_closed_on_invalid_rows_and_empty_progress() {
    for (pointer, value) in [
        ("/data/0/attributes/state", json!("registered")),
        ("/data/0/attributes/doi", json!("10.1234/other")),
        (
            "/data/0/attributes/types/resourceTypeGeneral",
            json!("Text"),
        ),
        ("/data", json!([])),
        ("/meta/total", json!("3")),
    ] {
        let mut payload = datacite();
        if let Some(target) = payload.pointer_mut(pointer) {
            *target = value;
        }
        assert!(parse_datacite_page(&payload, &request()).is_err());
    }
}

fn geo_summary() -> Value {
    json!({"result":{"uids":["200000001"],"200000001":{
    "uid":"200000001","accession":"GSE1","entrytype":"GSE","title":"RNA sequencing study",
    "gdstype":"Expression profiling by high throughput sequencing","taxon":"Homo sapiens","gpl":"34290",
    "n_samples":8,"pubmedids":[12345],"summary":"excluded clinical contact description",
    "ftplink":"ftp://example.invalid/molecular-files"}}})
}

#[test]
fn geo_reconciles_source_uids_and_keeps_assay_and_publication_relationships()
-> Result<(), Box<dyn std::error::Error>> {
    let query = GeoSearchRequest {
        query: "methylation AND gse[Entry Type]".to_owned(),
        offset: 0,
        page_size: 1,
    };
    let search = json!({"esearchresult":{"count":"2","idlist":["200000001"],"querytranslation":"source translation"}});
    let (count, ids, translation) = parse_geo_search_page(&search, &query)?;
    assert_eq!(count, 2);
    assert_eq!(translation.as_deref(), Some("source translation"));
    let endpoint = query.endpoint()?;
    assert!(
        endpoint
            .query_pairs()
            .any(|(key, value)| key == "term" && value == query.query)
    );
    assert!(
        geo_summary_endpoint(&ids)?
            .query_pairs()
            .any(|(key, value)| key == "db" && value == "gds")
    );
    let page = parse_geo_summary_page(&geo_summary(), &ids, translation.as_deref())?;
    let record = page.records.first().ok_or("missing record")?;
    assert_eq!(record.native_id, "GSE1");
    assert!(record.identifiers.pmid.is_none());
    assert_eq!(
        record.provider_metadata["related_identifiers"][0]["identifier"],
        "12345"
    );
    assert_eq!(
        record.provider_metadata["assay_type"],
        "Expression profiling by high throughput sequencing"
    );
    assert_eq!(
        record.provider_metadata["assay_labels"],
        json!(["Expression profiling by high throughput sequencing"])
    );
    assert_eq!(
        record.provider_metadata["sample_count_unit"],
        "source_samples"
    );
    assert_eq!(record.provider_metadata["taxonomy_ids"], json!([]));
    assert!(record.urls.is_empty());
    assert!(record.abstract_text.is_none());
    assert!(parse_geo_summary_page(&geo_summary(), &["2".to_owned()], None).is_err());
    Ok(())
}

#[test]
fn geo_rejects_truncated_search_and_separates_non_series_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let query = GeoSearchRequest {
        query: "methylation".to_owned(),
        offset: 0,
        page_size: 2,
    };
    assert!(
        parse_geo_search_page(
            &json!({"esearchresult":{"count":"3","idlist":["1"]}}),
            &query
        )
        .is_err()
    );
    let mut payload = geo_summary();
    payload["result"]["200000001"]["entrytype"] = json!("GDS");
    let page = parse_geo_summary_page(&payload, &["200000001".to_owned()], None)?;
    assert_eq!(
        page.records.first().ok_or("missing record")?.kind,
        RecordKind::Other("geo_non_series".to_owned())
    );
    Ok(())
}

#[test]
fn omicsdi_declared_modality_labels_are_bounded_and_never_inferred_from_title()
-> Result<(), Box<dyn std::error::Error>> {
    let payload = json!({"count":1,"datasets":[{"source":"geo","id":"GSE1","title":"Generic study",
        "omicsType":["Methylation profiling","Transcriptomics","Methylation profiling"]}]});
    let page = searchright_connectors::parse_omicsdi_page(&payload, 0, 1)?;
    assert_eq!(
        page.records
            .first()
            .ok_or("record missing")?
            .provider_metadata["assay_labels"],
        json!([
            "Methylation profiling",
            "Transcriptomics",
            "Methylation profiling"
        ])
    );
    let unknown = json!({"count":1,"datasets":[{"source":"geo","id":"GSE1","title":"Methylation word in title","omicsType":null}]});
    let page = searchright_connectors::parse_omicsdi_page(&unknown, 0, 1)?;
    assert_eq!(
        page.records
            .first()
            .ok_or("record missing")?
            .provider_metadata["assay_labels"],
        json!([])
    );
    let mut malformed = payload;
    malformed["datasets"][0]["omicsType"] = json!([{"contact":"excluded"}]);
    assert!(searchright_connectors::parse_omicsdi_page(&malformed, 0, 1).is_err());
    Ok(())
}
