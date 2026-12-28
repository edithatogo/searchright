//! Local request-to-record verification for retained Europe PMC and PubMed pages.

use std::{collections::BTreeMap, sync::Arc};

use schemars::JsonSchema;
use searchright_connectors::{
    EuropePmcRequest, FixtureProvider, PROVIDER_PARSER_VERSION, PubMedSummaryRequest,
    parse_europe_pmc_page, parse_pubmed_summary_page,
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

/// Candidate format for a bounded, local two-source retained replay input.
pub const TWO_SOURCE_RETAINED_REPLAY_VERSION: &str =
    "org.searchright.two-source-retained-replay.candidate.v1";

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
/// The profile supports Europe PMC and PubMed successful JSON pages only.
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

/// Candidate input for verifying a two-source (`PubMed` and `Europe PMC`) retained replay.
///
/// Both retained sources must belong to the same review and verify locally.
/// This makes no claim about network execution, TLS authentication, or notary verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TwoSourceRetainedReplay {
    /// Must equal the two-source retained replay version constant.
    pub schema_version: String,
    /// Retained PubMed source evidence for the review.
    pub pubmed: RetainedSourceEvidence,
    /// Retained Europe PMC source evidence for the review.
    pub europe_pmc: RetainedSourceEvidence,
}

pub(crate) fn invalid_evidence() -> EngineError {
    ContractError::Invariant("retained source derivation did not verify".to_owned()).into()
}

/// Verify the local derivation of retained Europe PMC or PubMed source evidence.
///
/// This read-only operation performs no network I/O and authenticates no
/// TLS session or notary. The submitted request and parsed pages must
/// reproduce the receipt's complete ordered record sequence.
///
/// # Errors
/// Returns an error if the evidence envelope, byte commitments, canonical
/// request strings, parsed pages, or reconstructed records fail verification.
pub async fn verify_retained_source(evidence: &RetainedSourceEvidence) -> Result<(), EngineError> {
    let (provider_id, fixture_label) = match evidence.original.strategy.dialect {
        SearchDialect::EuropePmc => ("europe-pmc", "Retained Europe PMC pages"),
        SearchDialect::PubMed => ("pubmed", "Retained PubMed pages"),
        _ => return Err(invalid_evidence()),
    };
    if evidence.schema_version != RETAINED_SOURCE_EVIDENCE_VERSION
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
        provider_id,
        PROVIDER_PARSER_VERSION,
        &evidence.records,
        &commitments,
        &retained,
    )?;

    let mut pages = BTreeMap::new();
    let mut cursor = evidence.original.cursor.clone();
    for (index, exchange) in evidence.exchanges.iter().enumerate() {
        let page = match evidence.original.strategy.dialect {
            SearchDialect::EuropePmc => {
                let expected = EuropePmcRequest {
                    query: evidence.original.strategy.query.clone(),
                    page_size: evidence.original.page_size,
                    cursor_mark: cursor.clone(),
                }
                .canonical_retained_request()?;
                if exchange.request != expected {
                    return Err(invalid_evidence());
                }
                let payload =
                    serde_json::from_str(&exchange.response).map_err(|_| invalid_evidence())?;
                parse_europe_pmc_page(&payload).map_err(|_| invalid_evidence())?
            }
            SearchDialect::PubMed => {
                let payload: serde_json::Value =
                    serde_json::from_str(&exchange.response).map_err(|_| invalid_evidence())?;
                let pmids = payload
                    .get("result")
                    .and_then(|result| result.get("uids"))
                    .and_then(serde_json::Value::as_array)
                    .ok_or_else(invalid_evidence)?
                    .iter()
                    .map(|uid| uid.as_str().map(str::to_owned).ok_or_else(invalid_evidence))
                    .collect::<Result<Vec<String>, _>>()?;
                let expected = PubMedSummaryRequest {
                    pmids,
                    tool: None,
                    email: None,
                }
                .canonical_retained_request()?;
                if exchange.request != expected {
                    return Err(invalid_evidence());
                }
                parse_pubmed_summary_page(&payload).map_err(|_| invalid_evidence())?
            }
            _ => return Err(invalid_evidence()),
        };
        let next = page.next_cursor.clone();
        if pages.insert(cursor, page).is_some()
            || (next.is_none() && index + 1 != evidence.exchanges.len())
        {
            return Err(invalid_evidence());
        }
        cursor = next;
    }

    let provider = FixtureProvider::new(provider_id, fixture_label, pages)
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
        .execute(provider_id, replay_request, &evidence.receipt.source_label)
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

/// Verify the local derivation of a two-source (`PubMed` and `Europe PMC`) retained replay.
///
/// Both sources must belong to the same review and verify locally without
/// network I/O, TLS authentication, or notary verification.
///
/// # Errors
/// Returns an error if the replay envelope version mismatches, dialects are
/// swapped, review IDs differ, or either retained source fails verification.
pub async fn verify_two_source_retained_replay(
    replay: &TwoSourceRetainedReplay,
) -> Result<(), EngineError> {
    if replay.schema_version != TWO_SOURCE_RETAINED_REPLAY_VERSION
        || replay.pubmed.original.strategy.dialect != SearchDialect::PubMed
        || replay.europe_pmc.original.strategy.dialect != SearchDialect::EuropePmc
        || replay.pubmed.original.review_id != replay.europe_pmc.original.review_id
    {
        return Err(invalid_evidence());
    }
    verify_retained_source(&replay.pubmed).await?;
    verify_retained_source(&replay.europe_pmc).await?;
    Ok(())
}
