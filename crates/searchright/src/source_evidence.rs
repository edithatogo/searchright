//! Local request-to-record verification for retained Europe PMC pages.

use std::{collections::BTreeMap, sync::Arc};

use schemars::JsonSchema;
use searchright_connectors::{
    EuropePmcRequest, FixtureProvider, PROVIDER_PARSER_VERSION, parse_europe_pmc_page,
};
use searchright_contracts::{
    BibliographicRecord, ContractError, SearchDialect, SearchRequest, SourceReceipt,
    TlsTranscriptCommitment,
};
use serde::{Deserialize, Serialize};

use crate::{EngineError, core::ProviderRegistry};

/// Candidate format for a bounded, local source-evidence verification input.
pub const RETAINED_SOURCE_EVIDENCE_VERSION: &str =
    "org.searchright.retained-source-evidence.candidate.v1";

const MAX_RETAINED_PAGES: usize = 64;
const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;

/// One successful JSON page and its canonical request representation.
///
/// These are retained application bytes. Their presence does not authenticate
/// a server, transport session, timestamp, certificate or notary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceExchange {
    /// Exact canonical GET representation produced by the connector.
    pub request: String,
    /// Exact retained UTF-8 JSON response body, before parsing.
    pub response: String,
    /// Local byte commitments and unverified transport metadata.
    pub commitment: TlsTranscriptCommitment,
}

/// Candidate input for verifying a retained source's local derivation.
///
/// The profile currently supports Europe PMC successful JSON pages only.
/// It makes no claim about network execution or retry/timing evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceEvidence {
    /// Must equal the retained source evidence version constant.
    pub schema_version: String,
    /// The unmodified original execution request, including its initial cursor.
    pub original: SearchRequest,
    /// Receipt whose input and output bindings must agree with this evidence.
    pub receipt: SourceReceipt,
    /// Ordered normalized records claimed by the receipt.
    pub records: Vec<BibliographicRecord>,
    /// Ordered successful pages, including every page consumed by the run.
    pub exchanges: Vec<RetainedSourceExchange>,
}

fn invalid_evidence() -> EngineError {
    ContractError::Invariant("retained source derivation did not verify".to_owned()).into()
}

pub(crate) async fn verify(evidence: &RetainedSourceEvidence) -> Result<(), EngineError> {
    if evidence.schema_version != RETAINED_SOURCE_EVIDENCE_VERSION
        || evidence.original.strategy.dialect != SearchDialect::EuropePmc
        || evidence.exchanges.is_empty()
        || evidence.exchanges.len() > MAX_RETAINED_PAGES
        || usize::try_from(evidence.receipt.pages_retrieved).ok() != Some(evidence.exchanges.len())
    {
        return Err(invalid_evidence());
    }
    let mut retained_bytes = 0_usize;
    for exchange in &evidence.exchanges {
        retained_bytes = retained_bytes
            .checked_add(exchange.request.len())
            .and_then(|size| size.checked_add(exchange.response.len()))
            .ok_or_else(invalid_evidence)?;
        if retained_bytes > MAX_RETAINED_BYTES
            || evidence
                .original
                .policy
                .max_response_bytes
                .is_some_and(|limit| {
                    u64::try_from(exchange.response.len()).unwrap_or(u64::MAX) > limit
                })
        {
            return Err(invalid_evidence());
        }
    }

    let commitments = evidence
        .exchanges
        .iter()
        .map(|exchange| exchange.commitment.clone())
        .collect::<Vec<_>>();
    let retained = evidence
        .exchanges
        .iter()
        .map(|exchange| (exchange.request.as_bytes(), exchange.response.as_bytes()))
        .collect::<Vec<_>>();
    searchright_provenance::verify_retained_source_evidence(
        &evidence.receipt,
        &evidence.original,
        "europe-pmc",
        PROVIDER_PARSER_VERSION,
        &evidence.records,
        &commitments,
        &retained,
    )?;

    let mut pages = BTreeMap::new();
    let mut cursor = evidence.original.cursor.clone();
    for (index, exchange) in evidence.exchanges.iter().enumerate() {
        let expected = EuropePmcRequest {
            query: evidence.original.strategy.query.clone(),
            page_size: evidence.original.page_size,
            cursor_mark: cursor.clone(),
        }
        .canonical_retained_request()?;
        if exchange.request != expected {
            return Err(invalid_evidence());
        }
        let payload = serde_json::from_str(&exchange.response).map_err(|_| invalid_evidence())?;
        let page = parse_europe_pmc_page(&payload).map_err(|_| invalid_evidence())?;
        let next = page.next_cursor.clone();
        if pages.insert(cursor, page).is_some()
            || (next.is_none() && index + 1 != evidence.exchanges.len())
        {
            return Err(invalid_evidence());
        }
        cursor = next;
    }

    let provider = FixtureProvider::new("europe-pmc", "Retained Europe PMC pages", pages)
        .with_version(PROVIDER_PARSER_VERSION);
    let mut registry = ProviderRegistry::new();
    registry
        .register(Arc::new(provider))
        .map_err(|_| invalid_evidence())?;
    // The original policy has already been bound to the submitted receipt.
    // Reconstruct page/record selection with the same engine; do not replay
    // external pacing, retries, cache effects or live permissions.
    let mut replay_request = evidence.original.clone();
    replay_request.policy.live_enabled = false;
    replay_request.policy.replay_enabled = false;
    replay_request.policy.cache_write_enabled = false;
    replay_request.policy.min_interval_ms = 0;
    replay_request.policy.max_retries = 0;
    replay_request.policy.timeout_seconds = 30;
    replay_request.policy.total_timeout_seconds = Some(30);
    let mut reconstructed = registry
        .execute("europe-pmc", replay_request, &evidence.receipt.source_label)
        .await
        .map_err(|_| invalid_evidence())?;
    // The reconstruction creates a fresh local receipt. Normalize only that
    // generated linkage before comparing every field of the retained records.
    for record in &mut reconstructed.records {
        record
            .source_receipt_id
            .clone_from(&evidence.receipt.receipt_id);
    }
    if reconstructed.receipt.pages_retrieved != evidence.receipt.pages_retrieved
        || reconstructed.records != evidence.records
    {
        return Err(invalid_evidence());
    }
    Ok(())
}
