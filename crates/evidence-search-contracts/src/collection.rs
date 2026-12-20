//! Bounded public dataset metadata collection, independent of scientific admission.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    BibliographicRecord, ContractError, ExecutionPolicy, SearchRequest, SourceReceipt, Validate,
    require_schema_version,
};

/// Version of the explicit local collection manifest.
pub const DATASET_COLLECTION_MANIFEST_SCHEMA_VERSION: &str =
    "org.searchright.dataset-collection-manifest.v1";
/// Version of the metadata-only collection export.
pub const DATASET_COLLECTION_SCHEMA_VERSION: &str = "org.searchright.dataset-collection.v1";

/// One source-native query. No cross-source semantic equivalence is asserted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetCollectionRequest {
    /// Identifier unique within this manifest.
    pub request_id: String,
    /// Explicit supported provider: omicsdi, datacite or geo.
    pub provider_id: String,
    /// Public source/platform label for the receipt.
    pub source_label: String,
    /// Query passed through unchanged to the named provider.
    pub native_query: String,
    /// Requested page size, between one and 100.
    pub page_size: u32,
}

/// Declarative, bounded metadata collection request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetCollectionManifest {
    /// Wire version.
    pub schema_version: String,
    /// Operator-assigned collection run identifier.
    pub collection_id: String,
    /// Downstream subscription/profile identifier.
    pub profile_id: String,
    /// Independent source requests in execution order.
    pub requests: Vec<DatasetCollectionRequest>,
    /// Explicit bounded policy applied separately to each source request.
    pub policy: ExecutionPolicy,
}

/// Whether a source query ended, exhausted a budget, or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatasetCollectionStatus {
    /// The provider exhausted this query during this run; not a recall guarantee.
    Complete,
    /// A page/record budget or reported-count mismatch prevents verified exhaustion.
    Partial,
    /// No trustworthy result sequence was exported for this query.
    Failed,
}

/// Evidence for one requested source, including failures and budget truncation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetCollectionSource {
    /// Manifest request identity.
    pub request_id: String,
    /// Provider identity.
    pub provider_id: String,
    /// Source/platform label.
    pub source_label: String,
    /// Unchanged submitted native query.
    pub native_query: String,
    /// Exact shared-runtime request, including policy and native-query declaration.
    pub request: SearchRequest,
    /// Completion state of this particular query execution.
    pub status: DatasetCollectionStatus,
    /// Shared-runtime receipt, absent only when execution failed.
    pub receipt: Option<SourceReceipt>,
    /// Stable redacted failure code; no source response body or contact fields.
    pub error_code: Option<String>,
}

/// Metadata export for downstream filtering, with no scientific admission authority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetCollection {
    /// Wire version.
    pub schema_version: String,
    /// Collection/run identity.
    pub collection_id: String,
    /// Downstream subscription/profile identity.
    pub profile_id: String,
    /// Full producer Git revision supplied by the checkout-owning caller.
    pub producer_revision: String,
    /// UTC RFC3339 export timestamp.
    pub generated_at: String,
    /// Always false: source metadata are not scientific admission.
    pub scientific_admission: bool,
    /// Exactly one outcome for every requested source query.
    pub sources: Vec<DatasetCollectionSource>,
    /// Every returned normalized record, before downstream selection or deduplication.
    pub records: Vec<BibliographicRecord>,
}

fn bounded_text(value: &str, maximum: usize) -> bool {
    !value.trim().is_empty() && value.len() <= maximum && !value.chars().any(char::is_control)
}

fn identifier(value: &str) -> bool {
    bounded_text(value, 128)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn invalid(message: &str) -> ContractError {
    ContractError::Invariant(message.to_owned())
}

impl Validate for DatasetCollectionRequest {
    fn validate(&self) -> Result<(), ContractError> {
        if !identifier(&self.request_id)
            || !matches!(self.provider_id.as_str(), "omicsdi" | "datacite" | "geo")
            || !bounded_text(&self.source_label, 256)
            || !bounded_text(&self.native_query, 16_384)
            || !(1..=100).contains(&self.page_size)
        {
            return Err(invalid(
                "invalid dataset source identity, query or page size",
            ));
        }
        Ok(())
    }
}

impl Validate for DatasetCollectionManifest {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(
            &self.schema_version,
            DATASET_COLLECTION_MANIFEST_SCHEMA_VERSION,
            "dataset_collection_manifest.schema_version",
        )?;
        if !identifier(&self.collection_id)
            || !identifier(&self.profile_id)
            || !(1..=32).contains(&self.requests.len())
        {
            return Err(invalid(
                "a collection requires bounded identities and 1..32 requests",
            ));
        }
        self.policy.validate()?;
        if self.policy.max_records > 10_000
            || self.policy.max_pages > 1_000
            || self.policy.timeout_seconds > 120
            || !matches!(self.policy.total_timeout_seconds, Some(1..=3_600))
            || !matches!(self.policy.max_response_bytes, Some(1..=16_777_216))
            || self.policy.max_retries > 5
            || self.policy.min_interval_ms > 60_000
            || self
                .policy
                .retry_max_delay_ms
                .is_some_and(|value| value > 60_000)
            || self
                .policy
                .retry_base_delay_ms
                .is_some_and(|value| value > 60_000)
            || self
                .policy
                .max_records
                .saturating_mul(self.requests.len() as u64)
                > 100_000
            || self.policy.replay_enabled
            || self.policy.cache_write_enabled
        {
            return Err(invalid(
                "collection requires finite source/response budgets and no implicit cache",
            ));
        }
        let mut ids = BTreeSet::new();
        for request in &self.requests {
            request.validate()?;
            if !ids.insert(&request.request_id) {
                return Err(invalid("collection request identifiers must be unique"));
            }
        }
        Ok(())
    }
}

impl Validate for DatasetCollection {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(
            &self.schema_version,
            DATASET_COLLECTION_SCHEMA_VERSION,
            "dataset_collection.schema_version",
        )?;
        if self.scientific_admission
            || !identifier(&self.collection_id)
            || !identifier(&self.profile_id)
            || self.producer_revision.len() != 40
            || !self
                .producer_revision
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            || !bounded_text(&self.generated_at, 64)
            || !(1..=32).contains(&self.sources.len())
            || self.records.len() > 100_000
        {
            return Err(invalid(
                "invalid collection identity, revision, bounds or admission claim",
            ));
        }
        let mut request_ids = BTreeSet::new();
        let mut receipts = BTreeMap::new();
        for source in &self.sources {
            DatasetCollectionRequest {
                request_id: source.request_id.clone(),
                provider_id: source.provider_id.clone(),
                source_label: source.source_label.clone(),
                native_query: source.native_query.clone(),
                page_size: source.request.page_size,
            }
            .validate()?;
            source.request.policy.validate()?;
            source.request.strategy.validate()?;
            if !request_ids.insert(&source.request_id)
                || source.request.review_id != self.profile_id
                || source.request.run_id != self.collection_id
                || source.request.strategy.query != source.native_query
                || source.request.strategy.strategy_id != source.request_id
                || source.request.cursor.is_some()
            {
                return Err(invalid(
                    "collection source requests must bind to this manifest",
                ));
            }
            match (&source.status, &source.receipt, &source.error_code) {
                (DatasetCollectionStatus::Failed, None, Some(code)) if identifier(code) => {}
                (
                    DatasetCollectionStatus::Complete | DatasetCollectionStatus::Partial,
                    Some(receipt),
                    None,
                ) => {
                    receipt.validate()?;
                    if receipt.provider_id != source.provider_id
                        || receipt.source_label != source.source_label
                        || receipt.review_id != source.request.review_id
                        || receipt.run_id != source.request.run_id
                        || receipt.strategy_id != source.request_id
                        || receipt.policy != source.request.policy
                        || receipts
                            .insert(&receipt.receipt_id, (receipt.records_retrieved, 0_u64))
                            .is_some()
                    {
                        return Err(invalid(
                            "collection receipt bindings must be unique and exact",
                        ));
                    }
                }
                _ => {
                    return Err(invalid(
                        "collection source state, receipt and error are inconsistent",
                    ));
                }
            }
        }
        let mut identities = BTreeSet::new();
        for record in &self.records {
            record.validate()?;
            if !identities.insert((&record.source_receipt_id, &record.record_id)) {
                return Err(invalid("duplicate record within one source receipt"));
            }
            let Some((_, observed)) = receipts.get_mut(&record.source_receipt_id) else {
                return Err(invalid(
                    "collection record has no successful source receipt",
                ));
            };
            *observed += 1;
        }
        if receipts
            .values()
            .any(|(expected, observed)| expected != observed)
        {
            return Err(invalid(
                "collection records must exactly match receipt counts",
            ));
        }
        Ok(())
    }
}
