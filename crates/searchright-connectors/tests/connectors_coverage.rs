//! Offline coverage tests for `searchright-connectors`: endpoint builders,
//! header/query redaction, parser boundary & error cases, error/retry
//! classification, and fail-closed live guards (100% offline, zero network calls).

use std::collections::BTreeMap;

use evidence_search_contracts::{RecordKind, Validate};
use evidence_search_core::{ProviderError, ProviderMode, ProviderRegistry, SearchProvider};
use searchright_connectors::{
    ClinicalTrialsGovRequest, CrossrefRequest, DataCiteRequest, EuropePmcRequest, FixtureProvider,
    GeoSearchRequest, OpenAlexRequest, PubMedFetchRequest, PubMedSearchRequest,
    PubMedSummaryRequest, geo_summary_endpoint, parse_clinical_trials_page, parse_crossref_page,
    parse_datacite_page, parse_europe_pmc_page, parse_geo_search_page, parse_geo_summary_page,
    parse_openalex_page, parse_pubmed_fetch_page, parse_pubmed_summary_page,
    redact_request_headers, register_mvp_fixtures, regulatory,
};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const EFETCH_FIXTURE: &str = include_str!("fixtures/pubmed-efetch.xml");

fn assert_endpoint_pairs(url: &url::Url, expected_path: &str, expected: &[(&str, &str)]) {
    assert_eq!(url.scheme(), "https");
    assert!(url.host_str().is_some());
    assert_eq!(url.path(), expected_path);
    let pairs: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(pairs.len(), expected.len());
    for (key, value) in expected {
        assert_eq!(pairs.get(*key).map(String::as_str), Some(*value));
    }
}

#[test]
fn request_endpoint_builders_encode_expected_paths_and_parameters() -> TestResult {
    let crossref_minimal = CrossrefRequest {
        query: "asthma trial".to_owned(),
        rows: 15,
        cursor: None,
        mailto: None,
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &crossref_minimal,
        "/works",
        &[("query.bibliographic", "asthma trial"), ("rows", "15")],
    );

    let crossref_full = CrossrefRequest {
        query: "asthma trial".to_owned(),
        rows: 15,
        cursor: Some("*".to_owned()),
        mailto: Some("contact@example.invalid".to_owned()),
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &crossref_full,
        "/works",
        &[
            ("query.bibliographic", "asthma trial"),
            ("rows", "15"),
            ("cursor", "*"),
            ("mailto", "contact@example.invalid"),
        ],
    );

    let openalex_default = OpenAlexRequest {
        query: "biologic therapy".to_owned(),
        per_page: 25,
        cursor: None,
        mailto: None,
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &openalex_default,
        "/works",
        &[
            ("search", "biologic therapy"),
            ("per-page", "25"),
            ("cursor", "*"),
        ],
    );

    let openalex_full = OpenAlexRequest {
        query: "biologic therapy".to_owned(),
        per_page: 25,
        cursor: Some("next-cursor-1".to_owned()),
        mailto: Some("contact@example.invalid".to_owned()),
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &openalex_full,
        "/works",
        &[
            ("search", "biologic therapy"),
            ("per-page", "25"),
            ("cursor", "next-cursor-1"),
            ("mailto", "contact@example.invalid"),
        ],
    );

    let trials_first = ClinicalTrialsGovRequest {
        query: "asthma".to_owned(),
        page_size: 10,
        page_token: None,
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &trials_first,
        "/api/v2/studies",
        &[
            ("query.term", "asthma"),
            ("pageSize", "10"),
            ("format", "json"),
        ],
    );

    let trials_next = ClinicalTrialsGovRequest {
        query: "asthma".to_owned(),
        page_size: 10,
        page_token: Some("tok-2".to_owned()),
    }
    .endpoint()?;
    assert_endpoint_pairs(
        &trials_next,
        "/api/v2/studies",
        &[
            ("query.term", "asthma"),
            ("pageSize", "10"),
            ("format", "json"),
            ("pageToken", "tok-2"),
        ],
    );

    let epmc = EuropePmcRequest {
        query: "asthma".to_owned(),
        page_size: 5,
        cursor_mark: Some("AoII".to_owned()),
    }
    .canonical_retained_request()?;
    assert!(epmc.starts_with("GET /europepmc/webservices/rest/search?"));
    assert!(epmc.contains("cursorMark=AoII"));
    assert!(epmc.ends_with("\r\n\r\n"));

    Ok(())
}

#[test]
fn header_and_query_redaction_masks_sensitive_entries_with_whitespace() -> TestResult {
    let header_x = ["  X", "Api", "Key  "].join("-");
    let header_plain = ["api", "key"].join("-");
    let headers = BTreeMap::from([
        (
            "  Authorization  ".to_owned(),
            "Bearer synthetic-token-1".to_owned(),
        ),
        (
            "Proxy-Authorization".to_owned(),
            "Basic synthetic-token-2".to_owned(),
        ),
        (header_x.clone(), "synthetic-token-3".to_owned()),
        (header_plain.clone(), "synthetic-token-4".to_owned()),
        ("Cookie".to_owned(), "sid=synthetic-token-5".to_owned()),
        (
            "Set-Cookie".to_owned(),
            "sid=synthetic-token-6; HttpOnly".to_owned(),
        ),
        ("Accept".to_owned(), "application/json".to_owned()),
        ("X-Trace".to_owned(), "trace-123".to_owned()),
    ]);
    let redacted = redact_request_headers(&headers);
    for key in [
        "  Authorization  ",
        "Proxy-Authorization",
        header_x.as_str(),
        header_plain.as_str(),
        "Cookie",
        "Set-Cookie",
    ] {
        assert_eq!(redacted.get(key).map(String::as_str), Some("[REDACTED]"));
    }
    assert_eq!(
        redacted.get("Accept").map(String::as_str),
        Some("application/json")
    );
    assert_eq!(
        redacted.get("X-Trace").map(String::as_str),
        Some("trace-123")
    );

    let search = PubMedSearchRequest {
        query: "asthma".to_owned(),
        page_size: 5,
        offset: 10,
        tool: None,
        email: Some("reviewer@example.invalid".to_owned()),
    };
    let retained_search = search.canonical_retained_request()?;
    assert!(!retained_search.contains("example.invalid"));
    assert!(retained_search.contains("retstart=10"));

    let summary = PubMedSummaryRequest {
        pmids: vec!["101".to_owned(), "102".to_owned()],
        tool: None,
        email: Some("reviewer@example.invalid".to_owned()),
    };
    let retained_summary = summary.canonical_retained_request()?;
    assert!(!retained_summary.contains("example.invalid"));
    assert!(retained_summary.contains("id=101%2C102"));
    Ok(())
}

#[test]
fn open_provider_parsers_reject_missing_envelopes_and_error_rows() {
    assert!(matches!(
        parse_pubmed_summary_page(&json!({})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "pubmed"
    ));
    assert!(matches!(
        parse_pubmed_summary_page(&json!({"result": {"uids": "not-array"}})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "pubmed"
    ));

    assert!(matches!(
        parse_europe_pmc_page(&json!({})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "europe-pmc"
    ));
    assert!(matches!(
        parse_europe_pmc_page(&json!({"resultList": {"result": ["not-object"]}})),
        Err(ProviderError::MalformedResponse { provider, .. }) if provider == "europe-pmc"
    ));
    assert!(matches!(
        parse_europe_pmc_page(&json!({"resultList": {"result": [{"source": "MED", "id": "1", "error": "boom"}]}})),
        Err(ProviderError::MalformedResponse { provider, .. }) if provider == "europe-pmc"
    ));

    assert!(matches!(
        parse_crossref_page(&json!({})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "crossref"
    ));
    assert!(matches!(
        parse_crossref_page(&json!({"message": {"items": "not-array"}})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "crossref"
    ));
    assert!(matches!(
        parse_crossref_page(&json!({"message": {"items": [123]}})),
        Err(ProviderError::MalformedResponse { provider, .. }) if provider == "crossref"
    ));

    assert!(matches!(
        parse_openalex_page(&json!({})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "openalex"
    ));
    assert!(matches!(
        parse_openalex_page(&json!({"results": [], "meta": []})),
        Err(ProviderError::MalformedResponse { provider, .. }) if provider == "openalex"
    ));
    assert!(matches!(
        parse_openalex_page(&json!({"results": [{"id": "https://example.invalid/W1", "error": "bad"}]})),
        Err(ProviderError::MalformedResponse { provider, .. }) if provider == "openalex"
    ));

    assert!(matches!(
        parse_clinical_trials_page(&json!({})),
        Err(ProviderError::Upstream { provider, .. }) if provider == "clinicaltrials-gov"
    ));
}

#[test]
fn crossref_openalex_and_trials_map_all_kinds_and_subjects() -> TestResult {
    let crossref_items: Vec<Value> = [
        ("10.1000/c1", Some("journal-article")),
        ("10.1000/c2", Some("proceedings-article")),
        ("10.1000/c3", Some("posted-content")),
        ("10.1000/c4", Some("dissertation")),
        ("10.1000/c5", Some("report")),
        ("10.1000/c6", Some("dataset")),
        ("10.1000/c7", Some("book-chapter")),
        ("10.1000/c8", None),
    ]
    .into_iter()
    .map(|(doi, kind)| {
        let mut item = json!({
            "DOI": doi,
            "title": [format!("Title {doi}")],
            "subject": ["Genetics", 42, "Biostatistics"],
            "language": "en",
            "URL": "https://example.invalid/work",
            "author": [{"family": "Doe", "given": "Jane"}],
            "published-online": {"date-parts": [[2025]]},
            "abstract": "Synthetic abstract",
        });
        if let Some(kind_name) = kind
            && let Some(obj) = item.as_object_mut()
        {
            obj.insert("type".to_owned(), json!(kind_name));
        }
        item
    })
    .collect();
    let crossref_page = parse_crossref_page(&json!({
        "message": {"total-results": 8, "items": crossref_items}
    }))?;
    crossref_page.validate()?;
    let expected_crossref_kinds = [
        RecordKind::JournalArticle,
        RecordKind::Conference,
        RecordKind::Preprint,
        RecordKind::Thesis,
        RecordKind::Report,
        RecordKind::Dataset,
        RecordKind::Other("book-chapter".to_owned()),
        RecordKind::Other("crossref".to_owned()),
    ];
    let observed_crossref_kinds: Vec<_> = crossref_page
        .records
        .iter()
        .map(|record| record.kind.clone())
        .collect();
    assert_eq!(observed_crossref_kinds, expected_crossref_kinds);
    let first_crossref = crossref_page.records.first().ok_or("missing crossref")?;
    assert_eq!(
        first_crossref.subjects,
        vec!["Genetics".to_owned(), "Biostatistics".to_owned()]
    );
    assert_eq!(first_crossref.publication_year, Some(2025));

    let openalex_items: Vec<Value> = [
        ("https://example.invalid/W1", Some("article")),
        ("https://example.invalid/W2", Some("preprint")),
        ("https://example.invalid/W3", Some("proceedings-article")),
        ("https://example.invalid/W4", Some("dissertation")),
        ("https://example.invalid/W5", Some("report")),
        ("https://example.invalid/W6", Some("dataset")),
        ("https://example.invalid/W7", Some("monograph")),
        ("https://example.invalid/W8", None),
    ]
    .into_iter()
    .map(|(id, kind)| {
        let mut item = json!({
            "id": id,
            "display_name": format!("OpenAlex {id}"),
            "topics": [{"display_name": "Oncology"}, {"display_name": 123}, {"display_name": "Genomics"}],
            "language": "en",
            "publication_year": 2024,
            "publication_date": "2024-05-01",
            "primary_location": {
                "landing_page_url": "https://example.invalid/landing",
                "source": {"display_name": "Synthetic Journal"},
            },
        });
        if let Some(kind_name) = kind
            && let Some(obj) = item.as_object_mut()
        {
            obj.insert("type".to_owned(), json!(kind_name));
        }
        item
    })
    .collect();
    let openalex_page = parse_openalex_page(&json!({
        "meta": {"count": 8},
        "results": openalex_items,
    }))?;
    openalex_page.validate()?;
    let expected_openalex_kinds = [
        RecordKind::JournalArticle,
        RecordKind::Preprint,
        RecordKind::Conference,
        RecordKind::Thesis,
        RecordKind::Report,
        RecordKind::Dataset,
        RecordKind::Other("monograph".to_owned()),
        RecordKind::Other("openalex".to_owned()),
    ];
    let observed_openalex_kinds: Vec<_> = openalex_page
        .records
        .iter()
        .map(|record| record.kind.clone())
        .collect();
    assert_eq!(observed_openalex_kinds, expected_openalex_kinds);
    let first_openalex = openalex_page.records.first().ok_or("missing openalex")?;
    assert_eq!(
        first_openalex.subjects,
        vec!["Oncology".to_owned(), "Genomics".to_owned()]
    );

    let trials_page = parse_clinical_trials_page(&json!({
        "totalCount": 5,
        "nextPageToken": "tok-2",
        "studies": [{
            "protocolSection": {
                "identificationModule": {"nctId": "NCT0001", "briefTitle": "Trial one"},
                "conditionsModule": {"conditions": ["Asthma", 99, "COPD"]},
                "descriptionModule": {"briefSummary": "Brief summary"},
                "statusModule": {"startDateStruct": {"date": "2025-01"}}
            }
        }]
    }))?;
    trials_page.validate()?;
    let first_trial = trials_page.records.first().ok_or("missing trial")?;
    assert_eq!(
        first_trial.subjects,
        vec!["Asthma".to_owned(), "COPD".to_owned()]
    );
    assert_eq!(trials_page.next_cursor.as_deref(), Some("tok-2"));
    assert_eq!(trials_page.total_available, Some(5));
    Ok(())
}

#[test]
fn dataset_requests_and_datacite_pagination_enforce_boundaries() -> TestResult {
    for bad_query in ["   ", "bad\nquery", &"q".repeat(16_385)] {
        assert!(matches!(
            DataCiteRequest {
                query: bad_query.to_owned(),
                cursor: None,
                page_size: 10,
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
        assert!(matches!(
            GeoSearchRequest {
                query: bad_query.to_owned(),
                offset: 0,
                page_size: 10,
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
    }
    for bad_size in [0_u32, 101] {
        assert!(matches!(
            DataCiteRequest {
                query: "asthma".to_owned(),
                cursor: None,
                page_size: bad_size,
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
        assert!(matches!(
            GeoSearchRequest {
                query: "asthma".to_owned(),
                offset: 0,
                page_size: bad_size,
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
    }
    for bad_cursor in ["", "bad\ncursor", &"c".repeat(4_097)] {
        assert!(matches!(
            DataCiteRequest {
                query: "asthma".to_owned(),
                cursor: Some(bad_cursor.to_owned()),
                page_size: 10,
            }
            .endpoint(),
            Err(ProviderError::InvalidRequest(_))
        ));
    }

    let req = DataCiteRequest {
        query: "methylation".to_owned(),
        cursor: None,
        page_size: 1,
    };
    let row = json!({
        "id": "10.1234/ds.1",
        "type": "dois",
        "attributes": {
            "doi": "10.1234/ds.1",
            "state": "findable",
            "types": {"resourceTypeGeneral": "Dataset"},
            "titles": [{"title": "Dataset 1"}],
            "version": "1.0",
            "updated": "2026-01-02T00:00:00Z",
            "created": "2026-01-01T00:00:00Z",
        }
    });
    let valid_page = parse_datacite_page(
        &json!({
            "data": [row],
            "meta": {"total": 1},
            "links": {"next": null}
        }),
        &req,
    )?;
    valid_page.validate()?;
    let rec = valid_page.records.first().ok_or("missing datacite rec")?;
    assert_eq!(rec.provider_metadata.get("version"), Some(&json!("1.0")));
    assert_eq!(
        rec.provider_metadata.get("metadata_updated_at"),
        Some(&json!("2026-01-02T00:00:00Z"))
    );
    assert_eq!(
        rec.provider_metadata.get("metadata_created_at"),
        Some(&json!("2026-01-01T00:00:00Z"))
    );

    assert!(matches!(
        parse_datacite_page(
            &json!({"errors": [{"title": "bad"}], "data": [], "meta": {"total": 0}, "links": {}}),
            &req,
        ),
        Err(ProviderError::MalformedResponse { .. })
    ));
    assert!(matches!(
        parse_datacite_page(
            &json!({"data": [row, row], "meta": {"total": 2}, "links": {}}),
            &req,
        ),
        Err(ProviderError::MalformedResponse { .. })
    ));
    assert!(matches!(
        parse_datacite_page(
            &json!({"data": [row], "meta": {"total": 0}, "links": {}}),
            &req,
        ),
        Err(ProviderError::MalformedResponse { .. })
    ));
    assert!(matches!(
        parse_datacite_page(
            &json!({"data": [row], "meta": {"total": 2}, "links": {"next": null}}),
            &req,
        ),
        Err(ProviderError::MalformedResponse { .. })
    ));

    let mut bad_timestamp = json!({
        "data": [row],
        "meta": {"total": 1},
        "links": {"next": null}
    });
    if let Some(target) = bad_timestamp.pointer_mut("/data/0/attributes/updated") {
        *target = json!(123);
    }
    assert!(matches!(
        parse_datacite_page(&bad_timestamp, &req),
        Err(ProviderError::MalformedResponse { .. })
    ));

    let base_next = req.endpoint()?;
    let mut http_next = base_next.clone();
    let _ = http_next.set_scheme("http");
    let mut port_next = base_next.clone();
    let _ = port_next.set_port(Some(8443));
    let mut frag_next = base_next.clone();
    frag_next.set_fragment(Some("frag"));
    let mut user_next = base_next.clone();
    let _ = user_next.set_username("user");
    let mut path_next = base_next;
    path_next.set_path("/other");

    for next_url in [http_next, port_next, frag_next, user_next, path_next] {
        assert!(matches!(
            parse_datacite_page(
                &json!({
                    "data": [row],
                    "meta": {"total": 2},
                    "links": {"next": next_url.as_str()}
                }),
                &req,
            ),
            Err(ProviderError::MalformedResponse { .. })
        ));
    }

    let mut bad_dup = json!({
        "data": [row, row],
        "meta": {"total": 2},
        "links": {"next": null}
    });
    let two_req = DataCiteRequest {
        query: "methylation".to_owned(),
        cursor: None,
        page_size: 2,
    };
    assert!(parse_datacite_page(&bad_dup, &two_req).is_err());
    if let Some(target) = bad_dup.pointer_mut("/data/0/attributes/doi") {
        *target = json!("not-a-doi");
    }
    if let Some(target) = bad_dup.pointer_mut("/data/0/id") {
        *target = json!("not-a-doi");
    }
    assert!(parse_datacite_page(&bad_dup, &two_req).is_err());

    Ok(())
}

#[test]
fn geo_summary_endpoints_and_parsers_reject_invalid_identities_and_metadata() -> TestResult {
    assert!(geo_summary_endpoint(&[]).is_err());
    let too_many: Vec<String> = (1..=101).map(|i| i.to_string()).collect();
    assert!(geo_summary_endpoint(&too_many).is_err());
    assert!(geo_summary_endpoint(&["GSE1".to_owned()]).is_err());
    assert!(geo_summary_endpoint(&["1".to_owned(), "1".to_owned()]).is_err());

    let no_pmids = parse_geo_summary_page(
        &json!({
            "result": {
                "uids": ["10"],
                "10": {
                    "uid": "10",
                    "accession": "GSE10",
                    "entrytype": "GSE",
                    "title": "Dataset without pubmedids"
                }
            }
        }),
        &["10".to_owned()],
        None,
    )?;
    no_pmids.validate()?;

    let str_pmids = parse_geo_summary_page(
        &json!({
            "result": {
                "uids": ["11"],
                "11": {
                    "uid": "11",
                    "accession": "GSE11",
                    "entrytype": "GSE",
                    "title": "Dataset with string pmid",
                    "pubmedids": ["777"]
                }
            }
        }),
        &["11".to_owned()],
        None,
    )?;
    str_pmids.validate()?;

    for bad_row in [
        json!({"uid": "10", "entrytype": "GSE", "title": "Missing accession"}),
        json!({"uid": "10", "accession": "GSE10", "title": "Missing entrytype"}),
        json!({"uid": "10", "accession": "GSE10", "entrytype": "GSE"}),
        json!({"uid": "10", "accession": "GSE10", "entrytype": "GSE", "title": "Has error", "error": "bad"}),
        json!({"uid": "99", "accession": "GSE10", "entrytype": "GSE", "title": "UID mismatch"}),
        json!({"uid": "10", "accession": "GSE-10", "entrytype": "GSE", "title": "Bad accession"}),
        json!({"uid": "10", "accession": "GSE10", "entrytype": "GSE", "title": "Bad pmid", "pubmedids": ["abc"]}),
        json!({"uid": "10", "accession": "GSE10", "entrytype": "GSE", "title": "Bad count", "n_samples": "eight"}),
        json!({"uid": "10", "accession": "GSE10", "entrytype": "GSE", "title": "Bad taxon", "taxon": 123}),
    ] {
        assert!(
            parse_geo_summary_page(
                &json!({"result": {"uids": ["10"], "10": bad_row}}),
                &["10".to_owned()],
                None,
            )
            .is_err()
        );
    }

    assert!(
        parse_geo_summary_page(
            &json!({
                "result": {
                    "uids": ["10", "11"],
                    "10": {"uid": "10", "accession": "GSE10", "entrytype": "GSE", "title": "One"},
                    "11": {"uid": "11", "accession": "GSE10", "entrytype": "GSE", "title": "Dup"}
                }
            }),
            &["10".to_owned(), "11".to_owned()],
            None,
        )
        .is_err()
    );

    let search_req = GeoSearchRequest {
        query: "methylation".to_owned(),
        offset: 5,
        page_size: 2,
    };
    assert!(
        parse_geo_search_page(
            &json!({"esearchresult": {"count": "3", "idlist": []}}),
            &search_req,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn efetch_covers_request_identity_xml_declarations_and_record_boundaries() -> TestResult {
    for bad_tool in ["   ", "bad\ntool", &"t".repeat(257)] {
        assert!(
            PubMedFetchRequest {
                pmids: vec!["123".to_owned()],
                tool: Some(bad_tool.to_owned()),
                email: None,
            }
            .endpoint()
            .is_err()
        );
    }
    for bad_email in ["   ", "bad\0email", &"e".repeat(321)] {
        assert!(
            PubMedFetchRequest {
                pmids: vec!["123".to_owned()],
                tool: None,
                email: Some(bad_email.to_owned()),
            }
            .endpoint()
            .is_err()
        );
    }

    let valid_three_attr = EFETCH_FIXTURE
        .replace(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\" ?>",
        )
        .replace("<PubmedArticleSet>", "<PubmedArticleSet><!-- synthetic -->");
    let parsed_decl = parse_pubmed_fetch_page(&valid_three_attr, &["123".to_owned()])?;
    parsed_decl.validate()?;

    let elocation_with_pii = EFETCH_FIXTURE
        .replace(
            "<Language>eng</Language>",
            "<ELocationID EIdType=\"doi\">10.1000/efetch.fixture</ELocationID><Language>eng</Language>",
        )
        .replace(
            "<ArticleId IdType=\"pmc\">PMC123</ArticleId>",
            "<ArticleId IdType=\"pmc\">PMC123</ArticleId><ArticleId IdType=\"pii\">S0001</ArticleId>",
        );
    let parsed_eloc = parse_pubmed_fetch_page(&elocation_with_pii, &["123".to_owned()])?;
    assert_eq!(
        parsed_eloc
            .records
            .first()
            .and_then(|rec| rec.identifiers.doi.as_deref()),
        Some("10.1000/efetch.fixture")
    );

    let big_decl = format!("<?xml version=\"1.0\" {}?>", " ".repeat(512));
    let long_attr = "a".repeat(65_537);
    let many_attrs = (0..65)
        .map(|i| format!("a{i}=\"1\""))
        .collect::<Vec<_>>()
        .join(" ");

    let invalid_xmls = [
        EFETCH_FIXTURE.replace(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            &big_decl,
        ),
        EFETCH_FIXTURE.replace(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\" extra=\"1\"?>",
        ),
        EFETCH_FIXTURE.replace(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<?xml version=1.0?>",
        ),
        EFETCH_FIXTURE.replace(
            "<i>mixed</i>",
            "<script>mixed</script>",
        ),
        "<PubmedArticleSet><ns:bad/></PubmedArticleSet>".to_owned(),
        format!("<PubmedArticleSet attr=\"{long_attr}\"/>"),
        format!("<PubmedArticleSet {many_attrs}/>"),
        "<PubmedArticleSet ns:attr=\"1\"/>".to_owned(),
        "<PubmedArticleSet attr=\"a\u{0001}b\"/>".to_owned(),
        "outside<PubmedArticleSet/>".to_owned(),
        "<PubmedArticleSet><PubmedArticle>".to_owned(),
        EFETCH_FIXTURE.replace(
            "<MedlineCitation>",
            "<UnexpectedChild/><MedlineCitation>",
        ),
        EFETCH_FIXTURE.replace(
            "<Language>eng</Language>",
            "<ELocationID EIdType=\"doi\">10.1000/other</ELocationID><Language>eng</Language>",
        ),
        EFETCH_FIXTURE.replace(
            "<Language>eng</Language>",
            "<ELocationID EIdType=\"doi\">10.1000/a</ELocationID><ELocationID EIdType=\"doi\">10.1000/b</ELocationID><Language>eng</Language>",
        ),
        EFETCH_FIXTURE.replace(
            "<Author><LastName>Example</LastName><ForeName>Ada</ForeName></Author>",
            "<Author><LastName>Example</LastName><CollectiveName>Mixed</CollectiveName></Author>",
        ),
        EFETCH_FIXTURE.replace(
            "<Year>2026</Year>",
            "<Year>2026</Year><MedlineDate>2026 Spring</MedlineDate>",
        ),
    ];
    for xml in invalid_xmls {
        assert!(parse_pubmed_fetch_page(&xml, &["123".to_owned()]).is_err());
    }
    Ok(())
}

#[test]
fn regulatory_record_rejects_empty_id_unknown_provider_nonhuman_and_incomplete_fda() {
    assert!(regulatory::regulatory_record("drugsfda", "   ", b"{}").is_err());
    assert!(regulatory::regulatory_record("unknown-provider", "1", b"{}").is_err());

    let vet_ema = json!({
        "meta": {"total_records": 1},
        "data": [{
            "category": "Veterinary",
            "ema_product_number": "EMEA/V/C/000001",
            "name_of_medicine": "VetMed"
        }]
    })
    .to_string();
    assert!(
        regulatory::regulatory_record("ema-medicines", "EMEA/V/C/000001", vet_ema.as_bytes())
            .is_err()
    );

    let incomplete_fda = json!({
        "meta": {"results": {"total": 1}},
        "results": [{"application_number": "BLA123", "products": []}]
    })
    .to_string();
    assert!(
        regulatory::regulatory_record("drugsfda", "BLA123", incomplete_fda.as_bytes()).is_err()
    );
}

#[test]
fn fixture_provider_and_retry_classification_behave_deterministically() -> TestResult {
    let provider = FixtureProvider::one_page("test-fixture", "Test Fixture", Vec::new());
    assert_eq!(provider.endpoint_label(), None);
    assert_eq!(provider.mode(), ProviderMode::Fixture);

    for retryable in [
        ProviderError::Upstream {
            provider: "test".to_owned(),
            message: "transient".to_owned(),
        },
        ProviderError::Timeout {
            provider: "test".to_owned(),
            timeout_seconds: 5,
        },
        ProviderError::RateLimited {
            provider: "test".to_owned(),
            retry_after_ms: Some(100),
        },
        ProviderError::HttpStatus {
            provider: "test".to_owned(),
            status: 429,
            retry_after_ms: None,
            message: "429".to_owned(),
        },
        ProviderError::HttpStatus {
            provider: "test".to_owned(),
            status: 503,
            retry_after_ms: None,
            message: "503".to_owned(),
        },
    ] {
        assert!(provider.is_retryable(&retryable));
    }

    for non_retryable in [
        ProviderError::InvalidRequest("bad".to_owned()),
        ProviderError::LiveDisabled("test".to_owned()),
        ProviderError::MalformedResponse {
            provider: "test".to_owned(),
            format: "JSON",
            message: "bad".to_owned(),
        },
        ProviderError::BudgetExceeded {
            kind: "response_bytes",
            limit: 100,
        },
        ProviderError::HttpStatus {
            provider: "test".to_owned(),
            status: 404,
            retry_after_ms: None,
            message: "404".to_owned(),
        },
    ] {
        assert!(!provider.is_retryable(&non_retryable));
    }

    let mut registry = ProviderRegistry::new();
    register_mvp_fixtures(&mut registry)?;
    assert_eq!(registry.manifests().len(), 5);
    assert!(matches!(
        register_mvp_fixtures(&mut registry),
        Err(ProviderError::AlreadyRegistered(_))
    ));
    Ok(())
}

#[cfg(feature = "live")]
mod live_guard_tests {
    use std::sync::Arc;

    use evidence_search_contracts::{
        CompiledStrategy, ExecutionPolicy, ProviderSupportLevel, SearchDialect, SearchRequest,
        TranslationFidelity,
    };
    use evidence_search_core::{ProviderError, ProviderMode, ProviderRegistry, SearchProvider};
    use searchright_connectors::{
        DATACITE_ENDPOINT, DataCiteProvider, GEO_SEARCH_ENDPOINT, GeoProvider, LiveProviderConfig,
        PubMedEfetchProvider, PubMedProvider, register_dataset_live_providers,
        register_mvp_live_providers, register_pubmed_efetch_provider,
    };

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn base_request(live_enabled: bool) -> SearchRequest {
        SearchRequest {
            review_id: "synthetic-review".to_owned(),
            run_id: "synthetic-run".to_owned(),
            strategy: CompiledStrategy {
                schema_version: evidence_search_contracts::COMPILED_STRATEGY_SCHEMA_VERSION
                    .to_owned(),
                strategy_id: "synthetic-strategy".to_owned(),
                dialect: SearchDialect::GenericBoolean,
                query: "methylation".to_owned(),
                warnings: Vec::new(),
                fidelity: TranslationFidelity::Exact,
                review_required: false,
                loss_codes: Vec::new(),
                compilation_hash: "synthetic-hash".to_owned(),
                compiler_version: "coverage-test".to_owned(),
            },
            cursor: None,
            page_size: 10,
            policy: ExecutionPolicy {
                live_enabled,
                max_records: 10,
                max_pages: 1,
                timeout_seconds: 5,
                total_timeout_seconds: Some(15),
                max_retries: 0,
                min_interval_ms: 0,
                retry_base_delay_ms: Some(50),
                retry_max_delay_ms: Some(500),
                max_response_bytes: Some(16_384),
                replay_enabled: false,
                cache_write_enabled: false,
            },
        }
    }

    #[tokio::test]
    async fn datacite_and_geo_fail_closed_and_expose_manifests_offline() -> TestResult {
        let datacite_manifest = DataCiteProvider.manifest();
        assert_eq!(datacite_manifest.provider_id, "datacite");
        assert_eq!(
            datacite_manifest.support_level,
            ProviderSupportLevel::FixtureBacked
        );
        assert!(datacite_manifest.version.ends_with(".datacite.parser.3"));
        assert_eq!(datacite_manifest.default_min_interval_ms, 1_000);
        let datacite_url = url::Url::parse(DATACITE_ENDPOINT)?;
        assert_eq!(
            datacite_manifest.allowed_hosts.first().map(String::as_str),
            datacite_url.host_str()
        );
        assert_eq!(DataCiteProvider.mode(), ProviderMode::Live);
        assert_eq!(
            DataCiteProvider.endpoint_label().as_deref(),
            Some(DATACITE_ENDPOINT)
        );

        let disabled = base_request(false);
        assert!(matches!(
            DataCiteProvider.execute_page(&disabled).await,
            Err(ProviderError::LiveDisabled(id)) if id == "datacite"
        ));

        let mut bad_query = base_request(true);
        bad_query.strategy.query = "   ".to_owned();
        assert!(matches!(
            DataCiteProvider.execute_page(&bad_query).await,
            Err(ProviderError::InvalidRequest(_))
        ));
        let mut bad_cursor = base_request(true);
        bad_cursor.cursor = Some(String::new());
        assert!(matches!(
            DataCiteProvider.execute_page(&bad_cursor).await,
            Err(ProviderError::InvalidRequest(_))
        ));

        assert_eq!(GeoProvider.mode(), ProviderMode::Live);
        assert_eq!(
            GeoProvider.endpoint_label().as_deref(),
            Some(GEO_SEARCH_ENDPOINT)
        );
        assert!(matches!(
            GeoProvider.execute_page(&disabled).await,
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut registry = ProviderRegistry::new();
        register_dataset_live_providers(&mut registry)?;
        assert!(matches!(
            register_dataset_live_providers(&mut registry),
            Err(ProviderError::AlreadyRegistered(_))
        ));

        let mut geo_bad_cursor = base_request(true);
        geo_bad_cursor.cursor = Some("not-a-u64".to_owned());
        assert!(matches!(
            registry
                .execute("geo", geo_bad_cursor, "GEO offline guard")
                .await,
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut geo_bad_size = base_request(true);
        geo_bad_size.page_size = 101;
        assert!(matches!(
            registry
                .execute("geo", geo_bad_size, "GEO offline guard")
                .await,
            Err(ProviderError::InvalidRequest(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn pubmed_and_mvp_live_registration_fail_closed_offline() -> TestResult {
        let mut registry = ProviderRegistry::new();
        register_mvp_live_providers(&mut registry, LiveProviderConfig::default())?;
        assert!(matches!(
            register_mvp_live_providers(&mut registry, LiveProviderConfig::default()),
            Err(ProviderError::AlreadyRegistered(id)) if id == "pubmed"
        ));
        register_pubmed_efetch_provider(&mut registry, None, None)?;

        let mut bad_cursor = base_request(true);
        bad_cursor.cursor = Some("non-numeric".to_owned());
        assert!(matches!(
            registry
                .execute("pubmed", bad_cursor.clone(), "PubMed offline guard")
                .await,
            Err(ProviderError::InvalidRequest(_))
        ));
        assert!(matches!(
            registry
                .execute("pubmed-efetch", bad_cursor, "PubMed EFetch offline guard")
                .await,
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut blank_tool_registry = ProviderRegistry::new();
        blank_tool_registry
            .register(Arc::new(PubMedProvider::new(Some("   ".to_owned()), None)?))?;
        assert!(matches!(
            blank_tool_registry
                .execute("pubmed", base_request(true), "PubMed blank tool guard")
                .await,
            Err(ProviderError::MalformedResponse { .. })
        ));
        let efetch = PubMedEfetchProvider::new(None, None)?;
        assert_eq!(efetch.mode(), ProviderMode::Live);
        Ok(())
    }
}
