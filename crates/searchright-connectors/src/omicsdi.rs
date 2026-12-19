//! `OmicsDI` project metadata normalization. Source data are not proof of rights.
use std::collections::{BTreeMap, BTreeSet};

use evidence_search_contracts::{BibliographicRecord, ProviderPage, RecordIdentifiers, RecordKind};
use evidence_search_core::ProviderError;
use serde_json::{Value, json};

use super::{identity, malformed, stable_record_id};

const PROVIDER: &str = "omicsdi";
/// Fixed documented `OmicsDI` HTTPS search endpoint.
pub const OMICSDI_ENDPOINT: &str = "https://www.omicsdi.org/ws/dataset/search";

/// Exact native query, with a logical row offset and source-limited page size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmicsDiRequest {
    /// Native query, not a claim of cross-source semantic equivalence.
    pub query: String,
    /// Zero-based logical row offset, aligned to the requested page size.
    pub offset: u64,
    /// Requested page size (1 through 100).
    pub page_size: u32,
}

impl OmicsDiRequest {
    /// Construct an encoded endpoint without making a network request.
    pub fn endpoint(&self) -> Result<url::Url, ProviderError> {
        if self.query.trim().is_empty()
            || self.query.len() > 16_384
            || self.query.chars().any(char::is_control)
            || !(1..=100).contains(&self.page_size)
            || !self.offset.is_multiple_of(u64::from(self.page_size))
        {
            return Err(ProviderError::InvalidRequest(
                "invalid OmicsDI query, page size or offset alignment".to_owned(),
            ));
        }
        let mut endpoint = url::Url::parse(OMICSDI_ENDPOINT).map_err(|_| {
            ProviderError::InvalidRequest("invalid fixed OmicsDI endpoint".to_owned())
        })?;
        endpoint
            .query_pairs_mut()
            .append_pair("query", &self.query)
            .append_pair(
                "start",
                &(self.offset / u64::from(self.page_size)).to_string(),
            )
            .append_pair("size", &self.page_size.to_string());
        Ok(endpoint)
    }
}

fn public_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn taxonomy_ids(value: &Value) -> Result<Vec<String>, ProviderError> {
    let Some(organisms) = value.get("organisms").filter(|field| !field.is_null()) else {
        return Ok(Vec::new());
    };
    let organisms = organisms
        .as_array()
        .ok_or_else(|| malformed(PROVIDER, "organisms must be an array"))?;
    let mut ids = Vec::new();
    let mut unreported = false;
    for organism in organisms {
        if !organism.is_object() {
            return Err(malformed(PROVIDER, "organism must be an object"));
        }
        let acc = organism
            .get("acc")
            .filter(|field| !field.is_null())
            .ok_or_else(|| malformed(PROVIDER, "missing organism accession"))?;
        let acc = acc.as_str().ok_or_else(|| {
            malformed(
                PROVIDER,
                if acc.is_number() {
                    "organism accession is a JSON number"
                } else {
                    "organism accession is not text"
                },
            )
        })?;
        if acc.trim().is_empty() {
            unreported = true;
            continue;
        }
        if acc.len() > 16 {
            return Err(malformed(
                PROVIDER,
                "organism accession exceeds metadata budget",
            ));
        }
        if !acc.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(malformed(
                PROVIDER,
                "organism accession is not decimal text",
            ));
        }
        ids.push(acc.to_owned());
    }
    // A blank optional accession is unknown, not an organism-name assertion.
    // Validate every other entry before suppressing positive taxonomy for a
    // mixed known/unknown list; an invalid nonblank entry must still fail.
    if unreported {
        ids.clear();
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

fn assay_labels(value: &Value) -> Result<Vec<String>, ProviderError> {
    let Some(labels) = value.get("omicsType").filter(|field| !field.is_null()) else {
        return Ok(Vec::new());
    };
    let labels = labels
        .as_array()
        .filter(|labels| labels.len() <= 32)
        .ok_or_else(|| malformed(PROVIDER, "invalid declared omics labels"))?;
    labels
        .iter()
        .map(|label| {
            label
                .as_str()
                .filter(|text| {
                    !text.trim().is_empty() && text.len() <= 1_024 && !text.contains('\0')
                })
                .map(str::to_owned)
                .ok_or_else(|| malformed(PROVIDER, "invalid declared omics label"))
        })
        .collect()
}

/// Parse the documented count/datasets response, failing on an incomplete page.
///
/// Only source-qualified accession, title, declared taxonomy and omics labels are retained.
/// No data links, descriptions, contacts or implicit access/rights decisions.
pub fn parse_omicsdi_page(
    payload: &Value,
    offset: u64,
    page_size: u32,
) -> Result<ProviderPage, ProviderError> {
    if !(1..=100).contains(&page_size) {
        return Err(ProviderError::InvalidRequest(
            "OmicsDI page size outside 1..100".to_owned(),
        ));
    }
    if payload.get("error").is_some() {
        return Err(malformed(PROVIDER, "OmicsDI reports an error"));
    }
    let count = payload
        .get("count")
        .and_then(Value::as_u64)
        .ok_or_else(|| malformed(PROVIDER, "missing or malformed OmicsDI count"))?;
    let rows = payload
        .get("datasets")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed(PROVIDER, "missing or malformed OmicsDI datasets"))?;
    let returned = u64::try_from(rows.len()).unwrap_or(u64::MAX);
    if offset > count || returned != (count - offset).min(u64::from(page_size)) {
        // Allow only numeric counters in this diagnostic, never response text.
        return Err(ProviderError::MalformedResponse {
            provider: PROVIDER.to_owned(),
            format: "JSON",
            message: format!(
                "OmicsDI count and requested page are inconsistent \
                 (count={count}, offset={offset}, requested={page_size}, returned={returned})"
            ),
        });
    }
    let mut seen = BTreeSet::new();
    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        if !row.is_object() || row.get("error").is_some() {
            return Err(malformed(
                PROVIDER,
                "record is not an object or reports an error",
            ));
        }
        let source = identity(row, "source", PROVIDER)
            .map_err(|_| malformed(PROVIDER, "missing or malformed OmicsDI source"))?;
        let id = identity(row, "id", PROVIDER)
            .map_err(|_| malformed(PROVIDER, "missing or malformed OmicsDI accession"))?;
        if !public_identifier(source) {
            return Err(malformed(PROVIDER, "invalid OmicsDI source format"));
        }
        if !public_identifier(id) {
            return Err(malformed(PROVIDER, "invalid OmicsDI accession format"));
        }
        if !seen.insert((source, id)) {
            return Err(malformed(PROVIDER, "duplicate record identity in page"));
        }
        let title = identity(row, "title", PROVIDER)
            .map_err(|_| malformed(PROVIDER, "missing or malformed OmicsDI title"))?;
        if title.len() > 16_384 {
            return Err(malformed(PROVIDER, "dataset title exceeds metadata budget"));
        }
        let taxa = taxonomy_ids(row)?;
        let assays = assay_labels(row)?;
        let mut identifiers = RecordIdentifiers::default();
        identifiers
            .other
            .insert(format!("omicsdi:{source}"), id.to_owned());
        records.push(BibliographicRecord {
            schema_version: evidence_search_contracts::BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION
                .to_owned(),
            record_id: stable_record_id(PROVIDER, &[source, id]),
            source_receipt_id: "pending-receipt".to_owned(),
            native_id: id.to_owned(),
            kind: if source == "biostudies-literature" {
                RecordKind::Other("omicsdi_literature_mirror".to_owned())
            } else {
                RecordKind::Dataset
            },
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
            provider_metadata: json!({
                "source": source, "accession": id, "taxonomy_ids": taxa, "assay_labels": assays,
                "rights_status": "unverified", "file_availability": "unverified"
            }),
        });
    }
    let next = offset + returned;
    Ok(ProviderPage {
        schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
        records,
        next_cursor: (next < count).then(|| next.to_string()),
        total_available: Some(count),
        diagnostics: BTreeMap::new(),
    })
}
