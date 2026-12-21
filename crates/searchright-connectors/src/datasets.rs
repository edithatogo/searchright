//! Public dataset discovery parsers. Metadata do not imply rights or assay eligibility.

use std::collections::{BTreeMap, BTreeSet};

use evidence_search_contracts::{BibliographicRecord, ProviderPage, RecordIdentifiers, RecordKind};
use evidence_search_core::ProviderError;
use serde_json::{Value, json};

use super::{identity, malformed, stable_record_id};

/// Fixed `DataCite` public Findable DOI endpoint.
pub const DATACITE_ENDPOINT: &str = "https://api.datacite.org/dois";
/// Fixed NCBI GEO `DataSets` discovery endpoint.
pub const GEO_SEARCH_ENDPOINT: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi";
/// Fixed NCBI GEO `DataSets` metadata endpoint.
pub const GEO_SUMMARY_ENDPOINT: &str =
    "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi";

fn bounded(value: &str, maximum: usize) -> bool {
    !value.trim().is_empty() && value.len() <= maximum && !value.chars().any(char::is_control)
}

fn validate_query(query: &str, page_size: u32) -> Result<(), ProviderError> {
    if !bounded(query, 16_384) || !(1..=100).contains(&page_size) {
        return Err(ProviderError::InvalidRequest(
            "invalid dataset query or page size".to_owned(),
        ));
    }
    Ok(())
}

fn fixed_url(endpoint: &str) -> Result<url::Url, ProviderError> {
    url::Url::parse(endpoint)
        .map_err(|_| ProviderError::InvalidRequest("invalid fixed dataset endpoint".to_owned()))
}

/// `DataCite` native query, fixed Dataset filter and opaque cursor pagination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataCiteRequest {
    /// Query passed unchanged to `DataCite`.
    pub query: String,
    /// Provider-issued cursor; None starts at cursor 1.
    pub cursor: Option<String>,
    /// Requested records per page (1..100).
    pub page_size: u32,
}

impl DataCiteRequest {
    /// Build a request to the fixed public endpoint; never follow a response URL.
    pub fn endpoint(&self) -> Result<url::Url, ProviderError> {
        validate_query(&self.query, self.page_size)?;
        let cursor = self.cursor.as_deref().unwrap_or("1");
        if !bounded(cursor, 4_096) {
            return Err(ProviderError::InvalidRequest(
                "invalid DataCite cursor".to_owned(),
            ));
        }
        let mut endpoint = fixed_url(DATACITE_ENDPOINT)?;
        endpoint
            .query_pairs_mut()
            .append_pair("query", &self.query)
            .append_pair("resource-type-id", "dataset")
            .append_pair("page[size]", &self.page_size.to_string())
            .append_pair("page[cursor]", cursor);
        Ok(endpoint)
    }

    fn next_cursor(&self, payload: &Value) -> Result<Option<String>, ProviderError> {
        let links = payload
            .get("links")
            .and_then(Value::as_object)
            .ok_or_else(|| malformed("datacite", "missing cursor links"))?;
        let Some(next) = links.get("next").filter(|value| !value.is_null()) else {
            return Ok(None);
        };
        let next = next
            .as_str()
            .filter(|value| bounded(value, 32_768))
            .ok_or_else(|| malformed("datacite", "invalid next cursor link"))?;
        let url =
            url::Url::parse(next).map_err(|_| malformed("datacite", "invalid next cursor link"))?;
        if url.scheme() != "https"
            || url.host_str() != Some("api.datacite.org")
            || url.path() != "/dois"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.port().is_some()
        {
            return Err(malformed(
                "datacite",
                "next cursor link changed the fixed endpoint",
            ));
        }
        let pairs: Vec<_> = url.query_pairs().collect();
        let values: BTreeMap<_, _> = pairs.iter().cloned().collect();
        if values.len() != pairs.len()
            || values.len() != 4
            || values.get("query").map(std::borrow::Cow::as_ref) != Some(self.query.as_str())
            || values.get("resource-type-id").map(std::borrow::Cow::as_ref) != Some("dataset")
            || values.get("page[size]").map(std::borrow::Cow::as_ref)
                != Some(self.page_size.to_string().as_str())
        {
            return Err(malformed(
                "datacite",
                "next cursor link changed query or filters",
            ));
        }
        let cursor = values
            .get("page[cursor]")
            .filter(|value| bounded(value, 4_096))
            .ok_or_else(|| malformed("datacite", "missing next cursor"))?;
        if cursor.as_ref() == self.cursor.as_deref().unwrap_or("1") {
            return Err(malformed("datacite", "DataCite cursor did not advance"));
        }
        Ok(Some(cursor.to_string()))
    }
}

fn dataset_record(provider: &str, source: &str, id: &str, title: &str) -> BibliographicRecord {
    let mut identifiers = RecordIdentifiers::default();
    identifiers
        .other
        .insert(format!("{provider}:{source}"), id.to_owned());
    BibliographicRecord {
        schema_version: evidence_search_contracts::BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION.to_owned(),
        record_id: stable_record_id(provider, &[source, id]),
        source_receipt_id: "pending-receipt".to_owned(),
        native_id: id.to_owned(),
        kind: RecordKind::Dataset,
        identifiers,
        title: title.to_owned(),
        abstract_text: None,
        authors: Vec::new(),
        container_title: None,
        publication_year: None,
        publication_date: None,
        languages: Vec::new(),
        subjects: Vec::new(),
        urls: Vec::new(),
        provider_metadata: json!({"source":source,"accession":id,"taxonomy_ids":[],"assay_labels":[],
            "rights_status":"unverified","file_availability":"unverified"}),
    }
}

fn string_field<'a>(
    value: &'a Value,
    field: &str,
    provider: &str,
    maximum: usize,
) -> Result<&'a str, ProviderError> {
    let text = identity(value, field, provider).map_err(|error| {
        let message = match (provider, field) {
            ("datacite", "id") => "missing or malformed DataCite record ID",
            ("datacite", "title") => "missing or malformed DataCite title",
            ("datacite", "relationType") => "missing or malformed DataCite relation type",
            ("datacite", "relatedIdentifierType") => {
                "missing or malformed DataCite related identifier type"
            }
            ("datacite", "relatedIdentifier") => "missing or malformed DataCite related identifier",
            _ => return error,
        };
        malformed(provider, message)
    })?;
    if !bounded(text, maximum) {
        return Err(malformed(
            provider,
            "metadata text exceeds allowed shape or budget",
        ));
    }
    Ok(text)
}

fn related_identifiers(attributes: &Value) -> Result<Vec<Value>, ProviderError> {
    let Some(relations) = attributes
        .get("relatedIdentifiers")
        .filter(|value| !value.is_null())
    else {
        return Ok(Vec::new());
    };
    let relations = relations
        .as_array()
        .ok_or_else(|| malformed("datacite", "invalid related identifier collection"))?;
    let mut projected = Vec::with_capacity(relations.len().min(128));
    // Validate every entry; the cap bounds storage, not response validation.
    for relation in relations {
        let relation_type = string_field(relation, "relationType", "datacite", 128)?;
        let identifier_type = string_field(relation, "relatedIdentifierType", "datacite", 128)?;
        let identifier = string_field(relation, "relatedIdentifier", "datacite", 2_048)?;
        if projected.len() < 128 {
            projected.push(json!({
                "relation_type": relation_type,
                "identifier_type": identifier_type,
                "identifier": identifier,
            }));
        }
    }
    Ok(projected)
}

/// Parse a `DataCite` cursor page, retaining dataset DOI and declared relationship semantics.
pub fn parse_datacite_page(
    payload: &Value,
    request: &DataCiteRequest,
) -> Result<ProviderPage, ProviderError> {
    request.endpoint()?;
    if payload.get("errors").is_some() {
        return Err(malformed("datacite", "DataCite reports an error"));
    }
    let count = payload
        .pointer("/meta/total")
        .and_then(Value::as_u64)
        .ok_or_else(|| malformed("datacite", "missing DataCite total"))?;
    let rows = payload
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("datacite", "missing DataCite records"))?;
    if rows.len() > request.page_size as usize || rows.len() as u64 > count {
        return Err(malformed(
            "datacite",
            "DataCite page exceeds declared count or budget",
        ));
    }
    let next_cursor = request.next_cursor(payload)?;
    if request.cursor.is_none() && next_cursor.is_none() && rows.len() as u64 != count {
        return Err(malformed(
            "datacite",
            "first DataCite page ended before its reported total",
        ));
    }
    if rows.is_empty() && (next_cursor.is_some() || (request.cursor.is_none() && count > 0)) {
        return Err(malformed(
            "datacite",
            "empty DataCite page before exhaustion",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        let id = string_field(row, "id", "datacite", 2_048)?;
        let attributes = row
            .get("attributes")
            .filter(|value| value.is_object())
            .ok_or_else(|| malformed("datacite", "missing DOI attributes"))?;
        if row.get("type").and_then(Value::as_str) != Some("dois") {
            return Err(malformed("datacite", "invalid DataCite row type"));
        }
        if attributes.get("doi").and_then(Value::as_str) != Some(id) {
            return Err(malformed(
                "datacite",
                "DataCite DOI does not match record ID",
            ));
        }
        if !id.starts_with("10.") || !id.contains('/') {
            return Err(malformed("datacite", "invalid DataCite DOI shape"));
        }
        if !seen.insert(id) {
            return Err(malformed("datacite", "duplicate DataCite DOI within page"));
        }
        if attributes
            .pointer("/types/resourceTypeGeneral")
            .and_then(Value::as_str)
            != Some("Dataset")
        {
            return Err(malformed("datacite", "DataCite resource is not a Dataset"));
        }
        if attributes.get("state").and_then(Value::as_str) != Some("findable") {
            return Err(malformed("datacite", "DataCite record is not Findable"));
        }
        let title_row = attributes
            .get("titles")
            .and_then(Value::as_array)
            .and_then(|titles| titles.first())
            .ok_or_else(|| malformed("datacite", "missing dataset title"))?;
        let title = string_field(title_row, "title", "datacite", 16_384)?;
        let mut record = dataset_record("datacite", "datacite", id, title);
        record.identifiers.doi = Some(id.to_owned());
        let metadata = record
            .provider_metadata
            .as_object_mut()
            .ok_or_else(|| malformed("datacite", "invalid normalized metadata object"))?;
        let relations = related_identifiers(attributes)?;
        if let Some(reported) = attributes
            .get("relatedIdentifiers")
            .and_then(Value::as_array)
        {
            metadata.insert(
                "related_identifiers_total".to_owned(),
                json!(reported.len()),
            );
            metadata.insert(
                "related_identifiers_truncated".to_owned(),
                json!(reported.len() > relations.len()),
            );
        }
        metadata.insert("related_identifiers".to_owned(), Value::Array(relations));
        for (input, output) in [
            ("version", "version"),
            ("updated", "metadata_updated_at"),
            ("created", "metadata_created_at"),
        ] {
            if let Some(value) = attributes.get(input).filter(|value| !value.is_null()) {
                let value = value
                    .as_str()
                    .filter(|text| bounded(text, 256))
                    .ok_or_else(|| {
                        malformed("datacite", "invalid version or metadata timestamp")
                    })?;
                metadata.insert(output.to_owned(), Value::String(value.to_owned()));
            }
        }
        records.push(record);
    }
    Ok(ProviderPage {
        schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
        records,
        next_cursor,
        total_available: Some(count),
        diagnostics: BTreeMap::new(),
    })
}

/// Native GEO `DataSets` search, explicitly distinct from accession lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoSearchRequest {
    /// Unchanged NCBI native query; callers can explicitly request gse[Entry Type].
    pub query: String,
    /// Zero-based result offset.
    pub offset: u64,
    /// Requested page size (1..100).
    pub page_size: u32,
}

impl GeoSearchRequest {
    /// Build the fixed `ESearch` endpoint with the gds database.
    pub fn endpoint(&self) -> Result<url::Url, ProviderError> {
        validate_query(&self.query, self.page_size)?;
        let mut endpoint = fixed_url(GEO_SEARCH_ENDPOINT)?;
        endpoint
            .query_pairs_mut()
            .append_pair("db", "gds")
            .append_pair("retmode", "json")
            .append_pair("term", &self.query)
            .append_pair("retstart", &self.offset.to_string())
            .append_pair("retmax", &self.page_size.to_string())
            .append_pair("tool", "searchright");
        Ok(endpoint)
    }
}

pub(super) fn parse_ncbi_search_ids(
    payload: &Value,
    provider: &str,
) -> Result<(u64, Vec<String>), ProviderError> {
    let result = payload
        .get("esearchresult")
        .filter(|value| value.is_object())
        .ok_or_else(|| malformed(provider, "missing ESearch result"))?;
    if payload.get("error").is_some()
        || result.get("error").is_some()
        || result.get("errorlist").is_some()
    {
        return Err(malformed(provider, "ESearch reports an error"));
    }
    let count = result
        .get("count")
        .and_then(Value::as_str)
        .filter(|text| numeric_id(text))
        .and_then(|text| text.parse::<u64>().ok())
        .ok_or_else(|| malformed(provider, "ESearch count is malformed"))?;
    let rows = result
        .get("idlist")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed(provider, "ESearch ID list is malformed"))?;
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    for row in rows {
        let id = row
            .as_str()
            .filter(|text| numeric_id(text))
            .ok_or_else(|| malformed(provider, "ESearch ID is malformed"))?;
        if !seen.insert(id) {
            return Err(malformed(provider, "duplicate ESearch ID"));
        }
        ids.push(id.to_owned());
    }
    if ids.len() as u64 > count {
        return Err(malformed(
            provider,
            "ESearch count is smaller than returned ID list",
        ));
    }
    Ok((count, ids))
}

fn numeric_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 32 && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// Validate GEO discovery progress and preserve its source-side query translation.
pub fn parse_geo_search_page(
    payload: &Value,
    request: &GeoSearchRequest,
) -> Result<(u64, Vec<String>, Option<String>), ProviderError> {
    request.endpoint()?;
    let (count, ids) = parse_ncbi_search_ids(payload, "geo")?;
    if request.offset > count
        || ids.len() as u64 != (count - request.offset).min(u64::from(request.page_size))
    {
        return Err(malformed("geo", "incomplete GEO search page"));
    }
    let translation = payload
        .pointer("/esearchresult/querytranslation")
        .filter(|value| !value.is_null())
        .map(|value| {
            value
                .as_str()
                .filter(|text| bounded(text, 16_384))
                .map(str::to_owned)
                .ok_or_else(|| malformed("geo", "invalid NCBI query translation"))
        })
        .transpose()?;
    Ok((count, ids, translation))
}

/// Build a bounded `ESummary` request for exact IDs returned by `ESearch`.
pub fn geo_summary_endpoint(ids: &[String]) -> Result<url::Url, ProviderError> {
    if ids.is_empty()
        || ids.len() > 100
        || ids.iter().any(|id| !numeric_id(id))
        || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
    {
        return Err(ProviderError::InvalidRequest(
            "invalid GEO summary identities".to_owned(),
        ));
    }
    let mut endpoint = fixed_url(GEO_SUMMARY_ENDPOINT)?;
    endpoint
        .query_pairs_mut()
        .append_pair("db", "gds")
        .append_pair("retmode", "json")
        .append_pair("id", &ids.join(","))
        .append_pair("tool", "searchright");
    Ok(endpoint)
}

/// Parse and reconcile GEO `ESummary` against exact `ESearch` IDs. No assay inference.
pub fn parse_geo_summary_page(
    payload: &Value,
    ids: &[String],
    translation: Option<&str>,
) -> Result<ProviderPage, ProviderError> {
    geo_summary_endpoint(ids)?;
    let result = payload
        .get("result")
        .and_then(Value::as_object)
        .ok_or_else(|| malformed("geo", "missing GEO summary result"))?;
    let uids = result
        .get("uids")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("geo", "missing GEO summary identity list"))?;
    let observed: Option<BTreeSet<_>> = uids.iter().map(Value::as_str).collect();
    let expected: BTreeSet<_> = ids.iter().map(String::as_str).collect();
    if observed.as_ref() != Some(&expected)
        || uids.len() != ids.len()
        || result.len() != ids.len() + 1
    {
        return Err(malformed(
            "geo",
            "GEO ESummary identities differ from requested IDs",
        ));
    }
    let mut records = Vec::with_capacity(ids.len());
    let mut accessions = BTreeSet::new();
    for uid in ids {
        let row = result
            .get(uid)
            .ok_or_else(|| malformed("geo", "missing requested GEO summary"))?;
        if row.get("uid").and_then(Value::as_str) != Some(uid.as_str())
            || row.get("error").is_some()
        {
            return Err(malformed("geo", "invalid GEO summary identity"));
        }
        let accession = string_field(row, "accession", "geo", 128)?;
        if !accession.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || !accessions.insert(accession)
        {
            return Err(malformed("geo", "invalid or duplicate GEO accession"));
        }
        let entry_type = string_field(row, "entrytype", "geo", 64)?;
        let title = string_field(row, "title", "geo", 16_384)?;
        let mut record = dataset_record("geo", "geo", accession, title);
        if entry_type != "GSE" || !accession.strip_prefix("GSE").is_some_and(numeric_id) {
            record.kind = RecordKind::Other("geo_non_series".to_owned());
        }
        let metadata = record
            .provider_metadata
            .as_object_mut()
            .ok_or_else(|| malformed("geo", "invalid normalized metadata object"))?;
        metadata.insert(
            "entry_type".to_owned(),
            Value::String(entry_type.to_owned()),
        );
        for (input, output) in [
            ("gdstype", "assay_type"),
            ("taxon", "organism_label"),
            ("gpl", "reported_platform_ids"),
        ] {
            if let Some(value) = row.get(input).filter(|value| !value.is_null()) {
                let value = value
                    .as_str()
                    .filter(|text| text.len() <= 4_096 && !text.chars().any(char::is_control))
                    .ok_or_else(|| malformed("geo", "invalid GEO source-declared metadata"))?;
                metadata.insert(output.to_owned(), Value::String(value.to_owned()));
                if input == "gdstype" && !value.trim().is_empty() {
                    metadata.insert("assay_labels".to_owned(), json!([value]));
                }
            }
        }
        if let Some(count) = row.get("n_samples").filter(|value| !value.is_null()) {
            let count = count
                .as_u64()
                .ok_or_else(|| malformed("geo", "invalid GEO sample count"))?;
            metadata.insert("reported_sample_count".to_owned(), json!(count));
            metadata.insert("sample_count_unit".to_owned(), json!("source_samples"));
        }
        if let Some(translation) = translation {
            metadata.insert("source_query_translation".to_owned(), json!(translation));
        }
        let mut relations = Vec::new();
        if let Some(pmids) = row.get("pubmedids").filter(|value| !value.is_null()) {
            let pmids = pmids
                .as_array()
                .filter(|values| values.len() <= 128)
                .ok_or_else(|| malformed("geo", "invalid GEO publication identifiers"))?;
            for pmid in pmids {
                let pmid = pmid
                    .as_str()
                    .filter(|text| numeric_id(text))
                    .map(str::to_owned)
                    .or_else(|| pmid.as_u64().map(|number| number.to_string()))
                    .ok_or_else(|| malformed("geo", "invalid GEO publication identifier"))?;
                relations.push(json!({"relation_type":"References","identifier_type":"PMID","identifier":pmid}));
            }
        }
        metadata.insert("related_identifiers".to_owned(), Value::Array(relations));
        records.push(record);
    }
    Ok(ProviderPage {
        schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
        records,
        next_cursor: None,
        total_available: None,
        diagnostics: BTreeMap::new(),
    })
}
