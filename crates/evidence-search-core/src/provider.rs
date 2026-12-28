use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use evidence_search_contracts::{
    BibliographicRecord, ExecutionPolicy, ProviderCapability, ProviderManifest, ProviderPage,
    SearchRequest, SourceReceipt, Validate,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::Mutex;

use crate::audit::canonical_json;

/// Whether an adapter reads fixtures/replay or makes network calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderMode {
    /// Checked-in deterministic fixture.
    Fixture,
    /// Stored provider response replay.
    Replay,
    /// Live network execution.
    Live,
}

impl ProviderMode {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Fixture => "fixture",
            Self::Replay => "replay",
            Self::Live => "live",
        }
    }
}

/// Provider adapter boundary shared across products.
#[async_trait]
pub trait SearchProvider: Send + Sync {
    /// Provider manifest.
    fn manifest(&self) -> ProviderManifest;
    /// Execution mode.
    fn mode(&self) -> ProviderMode;
    /// Redacted endpoint label for the receipt.
    fn endpoint_label(&self) -> Option<String>;
    /// Execute one bounded page.
    async fn execute_page(&self, request: &SearchRequest) -> Result<ProviderPage, ProviderError>;
    /// Execute with registry-owned admission. The compatibility default treats the
    /// legacy page operation as one subrequest, not each HTTP request inside it.
    /// Multi-call adapters must override this method and admit each operation.
    async fn execute_page_with_context(
        &self,
        request: &SearchRequest,
        context: &mut PageExecutionContext<'_>,
    ) -> Result<ProviderPage, ProviderError> {
        context.run_subrequest(|| self.execute_page(request)).await
    }
    /// Whether an adapter failure is safe to retry under the bounded policy.
    fn is_retryable(&self, error: &ProviderError) -> bool {
        matches!(
            error,
            ProviderError::Upstream { .. }
                | ProviderError::Timeout { .. }
                | ProviderError::RateLimited { .. }
                | ProviderError::HttpStatus {
                    status: 429 | 500..=599,
                    ..
                }
        )
    }
}

/// Content-addressed provider-page cache boundary.
#[async_trait]
pub trait PageCache: Send + Sync {
    /// Read one page by a non-secret cache key.
    async fn get(&self, key: &str) -> Result<Option<CachedProviderPage>, ProviderError>;
    /// Store one page by a non-secret cache key.
    async fn put(&self, key: &str, page: &CachedProviderPage) -> Result<(), ProviderError>;

    /// Open optional cumulative recovery accounting for this exact execution.
    ///
    /// A supporting backend returns elapsed wall time since its original start.
    /// The registry calls this only for writable fixture/replay caches. Read-only
    /// replay and backends without recovery support retain their existing behavior.
    async fn begin_recovery(
        &self,
        _execution_key: &str,
        _policy: &ExecutionPolicy,
    ) -> Result<Option<Duration>, ProviderError> {
        Ok(None)
    }

    /// Persist an admission before the adapter operation starts; never refund it
    /// after cancellation. Return the zero-based admission number for this page.
    async fn reserve_recovery(
        &self,
        _execution_key: &str,
        _page_key: &str,
        _reservation: RecoveryReservation,
        _policy: &ExecutionPolicy,
    ) -> Result<u32, ProviderError> {
        Err(ProviderError::Cache(
            "page cache does not support recovery accounting".to_owned(),
        ))
    }
}

/// Cumulative admissions retained by a recovery-capable page cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryReservation {
    /// One page attempt, including an interrupted or cancelled attempt.
    PageAttempt,
    /// One operation admitted through the page context, across all attempts.
    Subrequest,
}

impl RecoveryReservation {
    /// Maximum admissions for one page under the existing execution policy.
    #[must_use]
    pub fn limit(self, policy: &ExecutionPolicy) -> u32 {
        match self {
            Self::PageAttempt => u32::from(policy.max_retries) + 1,
            Self::Subrequest => MAX_SUBREQUESTS_PER_PAGE,
        }
    }
}

/// Corruption-detecting page envelope stored behind an authority-derived cache namespace.
///
/// The digest and request key detect accidental backend mix-ups or corruption. They are not an
/// authentication mechanism for an untrusted cache backend.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CachedProviderPage {
    /// Exact cache key this envelope was created for.
    pub request_key: String,
    /// Provider page returned by the adapter.
    pub page: ProviderPage,
    /// BLAKE3 digest of the canonical page representation.
    pub response_digest: String,
}

impl CachedProviderPage {
    /// Construct an envelope with the same canonical digest used during replay.
    pub fn from_page(request_key: String, page: ProviderPage) -> Result<Self, ProviderError> {
        let response_digest = provider_page_digest(&page)?;
        let envelope = Self {
            request_key,
            page,
            response_digest,
        };
        envelope.validate_for_key(&envelope.request_key)?;
        Ok(envelope)
    }

    /// Reject a page with a mismatched request key, invalid contract or changed bytes.
    pub fn validate_for_key(&self, key: &str) -> Result<(), ProviderError> {
        if self.request_key != key {
            return Err(ProviderError::Cache(
                "cached provider page is bound to a different request key".to_owned(),
            ));
        }
        self.page.validate().map_err(|error| {
            ProviderError::Cache(format!("cached provider page is invalid: {error}"))
        })?;
        if provider_page_digest(&self.page)? != self.response_digest {
            return Err(ProviderError::Cache(
                "cached provider page failed its response digest check".to_owned(),
            ));
        }
        Ok(())
    }
}

/// In-memory cache for deterministic tests and single-process replay.
#[derive(Default)]
pub struct MemoryPageCache {
    pages: Mutex<BTreeMap<String, CachedProviderPage>>,
}

impl MemoryPageCache {
    /// Create an empty memory cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of cached pages.
    pub async fn len(&self) -> usize {
        self.pages.lock().await.len()
    }

    /// Whether the cache is empty.
    pub async fn is_empty(&self) -> bool {
        self.pages.lock().await.is_empty()
    }
}

#[async_trait]
impl PageCache for MemoryPageCache {
    async fn get(&self, key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
        Ok(self.pages.lock().await.get(key).cloned())
    }

    async fn put(&self, key: &str, page: &CachedProviderPage) -> Result<(), ProviderError> {
        self.pages.lock().await.insert(key.to_owned(), page.clone());
        Ok(())
    }
}

/// Result of bounded multi-page execution.
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    /// True only if the provider ended before any record/page budget truncation.
    /// Runs starting at the first page must also meet every reported result total.
    /// This describes one query execution, not source coverage or scientific recall.
    pub complete: bool,
    /// Records in provider order.
    pub records: Vec<BibliographicRecord>,
    /// Redacted evidence receipt.
    pub receipt: SourceReceipt,
}

/// Provider or runtime failure.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// Provider is not registered.
    #[error("provider `{0}` is not registered")]
    NotRegistered(String),
    /// Duplicate provider identifier.
    #[error("provider `{0}` is already registered")]
    AlreadyRegistered(String),
    /// Provider manifest violates runtime invariants.
    #[error("provider manifest is invalid: {0}")]
    InvalidManifest(String),
    /// Search request violates runtime invariants.
    #[error("search request is invalid: {0}")]
    InvalidRequest(String),
    /// Network access was requested without live permission.
    #[error("live provider `{0}` is disabled by execution policy")]
    LiveDisabled(String),
    /// Replay access was requested without replay permission.
    #[error("replay provider `{0}` is disabled by execution policy")]
    ReplayDisabled(String),
    /// Runtime budget was exceeded.
    #[error("provider execution exceeded {kind} budget of {limit}")]
    BudgetExceeded {
        /// Name of the exhausted execution budget.
        kind: &'static str,
        /// Configured upper bound for that budget.
        limit: u64,
    },
    /// Provider returned a record that violated the canonical record contract.
    #[error("provider `{provider}` returned invalid record `{record_id}`: {message}")]
    InvalidRecord {
        /// Identifier of the provider that returned the record.
        provider: String,
        /// Provider-native identifier of the invalid record.
        record_id: String,
        /// Contract validation failure detail.
        message: String,
    },
    /// Provider request exceeded its per-request timeout.
    #[error("provider `{provider}` timed out after {timeout_seconds} seconds")]
    Timeout {
        /// Identifier of the provider whose request timed out.
        provider: String,
        /// Applied per-request timeout in seconds.
        timeout_seconds: u64,
    },
    /// Provider explicitly rate limited the request.
    #[error("provider `{provider}` rate limited the request")]
    RateLimited {
        /// Identifier of the provider that applied the rate limit.
        provider: String,
        /// Provider-supplied retry delay, when available.
        retry_after_ms: Option<u64>,
    },
    /// Provider returned a non-success HTTP status.
    #[error("provider `{provider}` returned HTTP {status}: {message}")]
    HttpStatus {
        /// Identifier of the provider that returned the status.
        provider: String,
        /// Non-success HTTP status code.
        status: u16,
        /// Provider-supplied retry delay, when available.
        retry_after_ms: Option<u64>,
        /// Redacted response detail suitable for diagnostics.
        message: String,
    },
    /// Provider response could not be decoded into its declared format.
    #[error("provider `{provider}` returned malformed {format}: {message}")]
    MalformedResponse {
        /// Identifier of the provider that returned the response.
        provider: String,
        /// Declared response format that could not be decoded.
        format: &'static str,
        /// Redacted decoding failure detail.
        message: String,
    },
    /// Provider or caller attempted an operation outside the capability policy.
    #[error("provider policy violation for `{provider}`: {message}")]
    PolicyViolation {
        /// Identifier of the provider involved in the denied operation.
        provider: String,
        /// Capability-policy denial detail.
        message: String,
    },
    /// Execution was explicitly cancelled by a caller or task supervisor.
    #[error("provider `{provider}` execution was cancelled")]
    Cancelled {
        /// Identifier of the provider whose execution was cancelled.
        provider: String,
    },
    /// Provider rejected or could not execute the request.
    #[error("provider `{provider}` failed: {message}")]
    Upstream {
        /// Identifier of the provider that could not execute the request.
        provider: String,
        /// Redacted upstream failure detail.
        message: String,
    },
    /// Cache read or write failed.
    #[error("provider page cache failed: {0}")]
    Cache(String),
    /// Receipt serialisation failed.
    #[error(transparent)]
    Serialization(#[from] serde_json::Error),
    /// Timestamp formatting failed.
    #[error(transparent)]
    Timestamp(#[from] time::error::Format),
}

/// Validate every address produced by endpoint resolution before a live transport uses it.
///
/// Adapters must apply this check to the complete DNS answer and pin the accepted addresses into
/// their HTTP transport. Validating only the URL text does not prevent DNS rebinding.
pub fn validate_resolved_endpoint_addresses(
    provider: &str,
    host: &str,
    addresses: &[IpAddr],
) -> Result<(), ProviderError> {
    if addresses.is_empty() {
        return Err(ProviderError::PolicyViolation {
            provider: provider.to_owned(),
            message: format!("endpoint host `{host}` resolved to no addresses"),
        });
    }
    if let Some(address) = addresses
        .iter()
        .copied()
        .find(|address| is_prohibited_endpoint_address(*address))
    {
        return Err(ProviderError::PolicyViolation {
            provider: provider.to_owned(),
            message: format!("endpoint host `{host}` resolved to prohibited address `{address}`"),
        });
    }
    Ok(())
}

fn is_prohibited_endpoint_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_broadcast()
                || address.is_documentation()
                || address.is_unspecified()
                || address.is_multicast()
                || ipv4_in_prefix(address, Ipv4Addr::UNSPECIFIED, 8)
                || ipv4_in_prefix(address, Ipv4Addr::new(100, 64, 0, 0), 10)
                || ipv4_in_prefix(address, Ipv4Addr::new(192, 0, 0, 0), 24)
                || ipv4_in_prefix(address, Ipv4Addr::new(198, 18, 0, 0), 15)
                || address.octets()[0] >= 240
        }
        IpAddr::V6(address) => {
            address
                .to_ipv4_mapped()
                .is_some_and(|mapped| is_prohibited_endpoint_address(IpAddr::V4(mapped)))
                || address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || ipv6_in_prefix(address, Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7)
                || ipv6_in_prefix(address, Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 0), 10)
                || ipv6_in_prefix(address, Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10)
                || ipv6_in_prefix(address, Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 32)
                || ipv6_in_prefix(address, Ipv6Addr::new(0x0064, 0xff9b, 0, 0, 0, 0, 0, 0), 96)
                || ipv6_in_prefix(address, Ipv6Addr::new(0x0064, 0xff9b, 1, 0, 0, 0, 0, 0), 48)
        }
    }
}

fn ipv4_in_prefix(address: Ipv4Addr, network: Ipv4Addr, prefix: u32) -> bool {
    let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
    u32::from(address) & mask == u32::from(network) & mask
}

fn ipv6_in_prefix(address: Ipv6Addr, network: Ipv6Addr, prefix: u32) -> bool {
    let mask = u128::MAX.checked_shl(128 - prefix).unwrap_or(0);
    u128::from(address) & mask == u128::from(network) & mask
}

#[derive(Default)]
struct RateLimiter {
    last_call: Mutex<Option<tokio::time::Instant>>,
    floor_ms: AtomicU64,
}

const MAX_SUBREQUESTS_PER_PAGE: u32 = 32;

/// Registry-created, non-serializable admission context for one page attempt.
///
/// There is no public constructor. A trusted adapter must submit every external
/// operation through this context; it is not a sandbox against bypassing adapters.
/// The 32-operation page budget includes retries. Response-byte limits retain
/// their existing per-response meaning and remain the transport's responsibility.
pub struct PageExecutionContext<'a> {
    limiter: &'a RateLimiter,
    provider_id: &'a str,
    mode: ProviderMode,
    live_enabled: bool,
    minimum_interval_ms: u64,
    started: tokio::time::Instant,
    total_timeout: Option<Duration>,
    attempt_deadline: tokio::time::Instant,
    per_operation_seconds: u64,
    used: &'a mut u32,
    recovery: Option<RecoveryContext<'a>>,
}

#[derive(Clone, Copy)]
struct RecoveryContext<'a> {
    cache: &'a dyn PageCache,
    execution_key: &'a str,
    page_key: &'a str,
    policy: &'a ExecutionPolicy,
}

impl PageExecutionContext<'_> {
    /// Admit and run one operation under shared rate, page and total deadlines.
    /// The factory is not called before admission. Dropping this future cancels
    /// a pending wait/operation; detached work spawned by an adapter is not owned.
    pub async fn run_subrequest<T, F, Fut>(&mut self, operation: F) -> Result<T, ProviderError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, ProviderError>>,
    {
        if self.mode == ProviderMode::Live && !self.live_enabled {
            return Err(ProviderError::LiveDisabled(self.provider_id.to_owned()));
        }
        if *self.used >= MAX_SUBREQUESTS_PER_PAGE {
            return Err(ProviderError::BudgetExceeded {
                kind: "subrequests_per_page",
                limit: u64::from(MAX_SUBREQUESTS_PER_PAGE),
            });
        }
        let deadline = self.attempt_deadline;
        let result = tokio::time::timeout_at(deadline, async {
            let mut admission = apply_rate_limit(self.limiter, self.minimum_interval_ms).await?;
            if tokio::time::Instant::now() >= deadline {
                return Err(self.timeout_error());
            }
            if let Some(recovery) = self.recovery {
                let previous = recovery
                    .cache
                    .reserve_recovery(
                        recovery.execution_key,
                        recovery.page_key,
                        RecoveryReservation::Subrequest,
                        recovery.policy,
                    )
                    .await?;
                if previous >= MAX_SUBREQUESTS_PER_PAGE {
                    return Err(ProviderError::BudgetExceeded {
                        kind: "subrequests_per_page",
                        limit: u64::from(MAX_SUBREQUESTS_PER_PAGE),
                    });
                }
                *self.used = previous + 1;
            } else {
                *self.used += 1;
            }
            // A durable reservation may itself take time or finish after its
            // caller is cancelled. Charge it conservatively before invoking I/O.
            if tokio::time::Instant::now() >= deadline {
                return Err(self.timeout_error());
            }
            let future = operation();
            self.limiter
                .floor_ms
                .fetch_max(self.minimum_interval_ms, Ordering::Relaxed);
            *admission = Some(tokio::time::Instant::now());
            drop(admission);
            future.await
        })
        .await;
        result.unwrap_or_else(|_| Err(self.timeout_error()))
    }

    fn timeout_error(&self) -> ProviderError {
        operation_timeout_error(
            self.provider_id,
            self.per_operation_seconds,
            self.started,
            self.total_timeout,
        )
    }
}

struct ProviderSlot {
    provider: Arc<dyn SearchProvider>,
    manifest: ProviderManifest,
    mode: ProviderMode,
    endpoint_label: Option<String>,
    limiter: Arc<RateLimiter>,
}

/// Host-enforced authorization and budget policy for provider execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderExecutionBudgetPolicy {
    /// Providers explicitly authorized for execution when authorization is required.
    pub allowed_providers: BTreeSet<String>,
    /// Whether live network providers and live execution requests are permitted.
    pub allow_live: bool,
    /// Maximum total pages permitted per request.
    pub max_total_pages: u32,
    /// Maximum total records permitted per request.
    pub max_total_records: u32,
    /// Maximum total and per-operation timeout in seconds permitted per request.
    pub max_total_timeout_seconds: u64,
    /// Whether `provider_id` must appear in `allowed_providers`.
    pub require_explicit_authorization: bool,
}

impl Default for ProviderExecutionBudgetPolicy {
    fn default() -> Self {
        Self {
            allowed_providers: BTreeSet::new(),
            allow_live: false,
            max_total_pages: 0,
            max_total_records: 0,
            max_total_timeout_seconds: 0,
            require_explicit_authorization: true,
        }
    }
}

/// Registry and bounded execution runtime.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: BTreeMap<String, ProviderSlot>,
    rate_groups: BTreeMap<String, Arc<RateLimiter>>,
    cache: Option<Arc<dyn PageCache>>,
    cache_namespace: Option<String>,
}

impl ProviderRegistry {
    /// Create an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach a page cache scoped by a namespace derived from authenticated tenant authority.
    #[must_use]
    pub fn with_cache(
        mut self,
        cache: Arc<dyn PageCache>,
        namespace: impl Into<String>,
    ) -> Result<Self, ProviderError> {
        let namespace = validate_cache_namespace(namespace.into())?;
        self.cache = Some(cache);
        self.cache_namespace = Some(namespace);
        Ok(self)
    }

    /// Replace or remove the configured page cache.
    pub fn set_cache(
        &mut self,
        cache: Option<Arc<dyn PageCache>>,
        namespace: Option<String>,
    ) -> Result<(), ProviderError> {
        if cache.is_some() != namespace.is_some() {
            return Err(ProviderError::Cache(
                "cache and authority namespace must be configured together".to_owned(),
            ));
        }
        let namespace = namespace.map(validate_cache_namespace).transpose()?;
        self.cache = cache;
        self.cache_namespace = namespace;
        Ok(())
    }

    /// Register a provider under its validated manifest identifier.
    pub fn register(&mut self, provider: Arc<dyn SearchProvider>) -> Result<(), ProviderError> {
        self.register_provider(provider, None)
    }

    /// Register a provider in an explicitly approved, registry-local rate group.
    /// This is trusted host configuration, never a request-supplied authority key.
    /// All member/request interval floors accumulate conservatively for this
    /// registry's lifetime. Grouping does not merge provider or cache identities.
    pub fn register_with_rate_group(
        &mut self,
        provider: Arc<dyn SearchProvider>,
        group: impl Into<String>,
    ) -> Result<(), ProviderError> {
        let group = group.into();
        if group.is_empty()
            || group.len() > 64
            || !group
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(ProviderError::InvalidRequest(
                "invalid rate group identifier".to_owned(),
            ));
        }
        self.register_provider(provider, Some(group))
    }

    fn register_provider(
        &mut self,
        provider: Arc<dyn SearchProvider>,
        group: Option<String>,
    ) -> Result<(), ProviderError> {
        let manifest = provider.manifest();
        let mode = provider.mode();
        let endpoint_label = provider.endpoint_label();
        let endpoint_label = validate_manifest(&manifest, mode, endpoint_label.as_deref())?;
        if self.providers.contains_key(&manifest.provider_id) {
            return Err(ProviderError::AlreadyRegistered(manifest.provider_id));
        }
        let limiter = group.map_or_else(
            || Arc::new(RateLimiter::default()),
            |name| Arc::clone(self.rate_groups.entry(name).or_default()),
        );
        limiter
            .floor_ms
            .fetch_max(manifest.default_min_interval_ms, Ordering::Relaxed);
        self.providers.insert(
            manifest.provider_id.clone(),
            ProviderSlot {
                provider,
                manifest,
                mode,
                endpoint_label,
                limiter,
            },
        );
        Ok(())
    }

    /// List provider manifests in stable identifier order.
    #[must_use]
    pub fn manifests(&self) -> Vec<ProviderManifest> {
        self.providers
            .values()
            .map(|slot| slot.manifest.clone())
            .collect()
    }

    /// Validate request invariants, provider registration, and host execution budget policy.
    pub fn validate_authorized_execution(
        &self,
        provider_id: &str,
        request: &SearchRequest,
        source_label: &str,
        budget: &ProviderExecutionBudgetPolicy,
    ) -> Result<(), ProviderError> {
        validate_request(request, source_label)?;
        let slot = self
            .providers
            .get(provider_id)
            .ok_or_else(|| ProviderError::NotRegistered(provider_id.to_owned()))?;
        if budget.require_explicit_authorization && !budget.allowed_providers.contains(provider_id)
        {
            return Err(ProviderError::InvalidRequest(
                "provider is not authorized by execution budget policy".to_owned(),
            ));
        }
        if (slot.mode == ProviderMode::Live || request.policy.live_enabled) && !budget.allow_live {
            return Err(ProviderError::InvalidRequest(
                "live execution is not permitted by execution budget policy".to_owned(),
            ));
        }
        if request.policy.max_pages > budget.max_total_pages {
            return Err(ProviderError::InvalidRequest(
                "requested max_pages exceeds execution budget policy".to_owned(),
            ));
        }
        if request.policy.max_records > u64::from(budget.max_total_records) {
            return Err(ProviderError::InvalidRequest(
                "requested max_records exceeds execution budget policy".to_owned(),
            ));
        }
        if request
            .policy
            .total_timeout_seconds
            .is_none_or(|seconds| seconds == 0 || seconds > budget.max_total_timeout_seconds)
        {
            return Err(ProviderError::InvalidRequest(
                "requested total_timeout_seconds is missing or exceeds execution budget policy"
                    .to_owned(),
            ));
        }
        if request.policy.timeout_seconds > budget.max_total_timeout_seconds {
            return Err(ProviderError::InvalidRequest(
                "requested timeout_seconds exceeds execution budget policy".to_owned(),
            ));
        }
        Ok(())
    }

    /// Execute pages until the provider ends or the policy budget is reached.
    pub async fn execute(
        &self,
        provider_id: &str,
        mut request: SearchRequest,
        source_label: &str,
    ) -> Result<ExecutionResult, ProviderError> {
        validate_request(&request, source_label)?;
        let slot = self
            .providers
            .get(provider_id)
            .ok_or_else(|| ProviderError::NotRegistered(provider_id.to_owned()))?;
        let mode = slot.mode;
        if mode == ProviderMode::Replay && !request.policy.replay_enabled {
            return Err(ProviderError::ReplayDisabled(provider_id.to_owned()));
        }

        let manifest = &slot.manifest;
        let mut started = tokio::time::Instant::now();
        let total_timeout = request
            .policy
            .total_timeout_seconds
            .map(Duration::from_secs);
        let mut recovery_key = None;
        if request.policy.cache_write_enabled
            && request.policy.replay_enabled
            && mode != ProviderMode::Live
            && let Some(cache) = &self.cache
        {
            let key = canonical_digest(&serde_json::json!({
                "namespace": &self.cache_namespace,
                "provider_id": provider_id,
                "provider_version": &manifest.version,
                "mode": mode.as_str(),
                "endpoint": &slot.endpoint_label,
                "runtime_version": env!("CARGO_PKG_VERSION"),
                "request": &request,
            }))?;
            if let Some(elapsed) = tokio::time::timeout(
                remaining_operation_timeout(
                    started,
                    total_timeout,
                    request.policy.timeout_seconds,
                )?,
                cache.begin_recovery(&key, &request.policy),
            )
            .await
            .map_err(|_| {
                operation_timeout_error(
                    provider_id,
                    request.policy.timeout_seconds,
                    started,
                    total_timeout,
                )
            })?? {
                // Charge the recovery lookup as well as persisted elapsed time.
                // Using the pre-lookup instant avoids granting time while a
                // completed blocking lookup waits to resume on this executor.
                started = started.checked_sub(elapsed).ok_or_else(|| {
                    ProviderError::Cache("recovery start exceeds platform clock range".to_owned())
                })?;
                recovery_key = Some(key);
            }
        }
        let minimum_interval_ms = request
            .policy
            .min_interval_ms
            .max(manifest.default_min_interval_ms);
        let query_hash = source_request_digest(provider_id, &manifest.version, &request)?;

        let mut records = Vec::new();
        let mut visited_cursors = BTreeSet::new();
        let started_from_first_page = request.cursor.is_none();
        let mut pages = 0_u32;
        let mut cache_hits = 0_u32;
        let mut cache_writes = 0_u32;
        let mut warnings = Vec::new();
        let mut complete = false;
        let started_at_first_page = request.cursor.is_none();
        let mut greatest_reported_total = 0_u64;
        loop {
            if let Some(limit) = total_timeout
                && started.elapsed() >= limit
            {
                return Err(ProviderError::BudgetExceeded {
                    kind: "total_timeout_seconds",
                    limit: limit.as_secs(),
                });
            }
            if pages >= request.policy.max_pages {
                if request.cursor.is_some() {
                    warnings.push("pagination stopped at max_pages budget".to_owned());
                }
                break;
            }
            // A repeated opaque cursor cannot advance this execution. Do not issue
            // another request or return a misleading successful source receipt.
            if request
                .cursor
                .as_ref()
                .is_some_and(|cursor| !visited_cursors.insert(cursor.clone()))
            {
                return Err(ProviderError::Upstream {
                    provider: provider_id.to_owned(),
                    message: "provider repeated a pagination cursor".to_owned(),
                });
            }
            let (page, cache_hit, cache_write) = self
                .execute_page_with_retries(
                    slot,
                    provider_id,
                    &manifest.version,
                    &request,
                    started,
                    total_timeout,
                    minimum_interval_ms,
                    recovery_key.as_deref(),
                    &mut warnings,
                )
                .await?;
            pages += 1;
            greatest_reported_total =
                greatest_reported_total.max(page.total_available.unwrap_or(0));
            cache_hits = cache_hits.saturating_add(u32::from(cache_hit));
            cache_writes = cache_writes.saturating_add(u32::from(cache_write));

            // Some providers echo the last cursor on an empty terminal page.
            // Accept only a count-reconciled run that began at the first page.
            if started_from_first_page
                && request.cursor.is_some()
                && page.next_cursor == request.cursor
                && page.records.is_empty()
                && page.total_available == Some(usize_to_u64(records.len()))
            {
                warnings.push(
                    "empty terminal cursor echo reconciled with provider-reported total".to_owned(),
                );
                break;
            }

            let mut records_truncated = false;
            for record in page.records {
                if usize_to_u64(records.len()) >= request.policy.max_records {
                    warnings.push("records truncated at max_records budget".to_owned());
                    records_truncated = true;
                    request.cursor = None;
                    break;
                }
                records.push(record);
            }
            if usize_to_u64(records.len()) >= request.policy.max_records {
                complete = !records_truncated && page.next_cursor.is_none();
                if !records_truncated && page.next_cursor.is_some() {
                    warnings.push("records truncated at max_records budget".to_owned());
                }
                break;
            }
            request.cursor = page.next_cursor;
            if request.cursor.is_none() {
                complete = true;
                break;
            }
        }

        // A provider-qualified record identity must occur at most once in this
        // source run. Never silently drop an observation or issue a success
        // receipt for overlapping pages; distinct sources remain separate.
        let mut emitted = BTreeSet::new();
        for record in &records {
            if !emitted.insert(&record.record_id) {
                return Err(ProviderError::Upstream {
                    provider: provider_id.to_owned(),
                    message: "provider repeated a record identity across pages".to_owned(),
                });
            }
        }
        // A missing next cursor is not sufficient evidence of exhaustion when
        // the same run reported more records. Keep the bounded sequence, but
        // make the inconsistency explicit. Resumed cursors have no known prefix
        // count, so this check applies only to runs starting at the first page.
        if complete
            && started_at_first_page
            && usize_to_u64(records.len()) < greatest_reported_total
        {
            complete = false;
            warnings.push(format!(
                "provider ended before reported total (retrieved={}, reported_at_least={greatest_reported_total})",
                records.len()
            ));
        }

        let executed_at = OffsetDateTime::now_utc().format(&Rfc3339)?;
        let receipt_id = uuid::Uuid::now_v7().to_string();
        for record in &mut records {
            record.source_receipt_id.clone_from(&receipt_id);
            record
                .validate()
                .map_err(|error| ProviderError::InvalidRecord {
                    provider: provider_id.to_owned(),
                    record_id: record.record_id.clone(),
                    message: error.to_string(),
                })?;
        }
        let result_digest = canonical_digest(&records)?;
        let receipt = SourceReceipt {
            schema_version: evidence_search_contracts::SOURCE_RECEIPT_SCHEMA_VERSION.to_owned(),
            receipt_id,
            review_id: request.review_id,
            run_id: request.run_id,
            provider_id: provider_id.to_owned(),
            source_label: source_label.to_owned(),
            strategy_id: request.strategy.strategy_id,
            query_hash,
            executed_at,
            records_retrieved: usize_to_u64(records.len()),
            pages_retrieved: pages,
            execution_mode: if pages > 0 && cache_hits == pages {
                "replay".to_owned()
            } else if cache_hits > 0 {
                format!("mixed-{}-replay", mode.as_str())
            } else {
                mode.as_str().to_owned()
            },
            endpoint: slot.endpoint_label.clone(),
            policy: request.policy,
            provider_version: manifest.version.clone(),
            compiler_version: request.strategy.compiler_version,
            result_digest,
            cache_hits,
            cache_writes,
            warnings,
        };
        Ok(ExecutionResult {
            complete,
            records,
            receipt,
        })
    }

    async fn execute_page_with_retries(
        &self,
        slot: &ProviderSlot,
        provider_id: &str,
        provider_version: &str,
        request: &SearchRequest,
        started: tokio::time::Instant,
        total_timeout: Option<Duration>,
        minimum_interval_ms: u64,
        recovery_key: Option<&str>,
        warnings: &mut Vec<String>,
    ) -> Result<(ProviderPage, bool, bool), ProviderError> {
        let cache_key = if self.cache.is_some() {
            Some(page_cache_key(
                provider_id,
                provider_version,
                slot.mode,
                slot.endpoint_label.as_deref(),
                self.cache_namespace.as_deref(),
                request,
            )?)
        } else {
            None
        };
        if request.policy.replay_enabled
            && let Some(cache) = &self.cache
            && let Some(cache_key) = cache_key.as_deref()
            && let Some(cached) = tokio::time::timeout(
                remaining_operation_timeout(
                    started,
                    total_timeout,
                    request.policy.timeout_seconds,
                )?,
                cache.get(cache_key),
            )
            .await
            .map_err(|_| ProviderError::Timeout {
                provider: provider_id.to_owned(),
                timeout_seconds: request.policy.timeout_seconds,
            })??
        {
            cached.validate_for_key(cache_key)?;
            warnings.push(format!("provider page replayed from cache `{cache_key}`"));
            return Ok((cached.page, true, false));
        }

        let recovery = match (recovery_key, self.cache.as_deref(), cache_key.as_deref()) {
            (Some(execution_key), Some(cache), Some(page_key)) => Some(RecoveryContext {
                cache,
                execution_key,
                page_key,
                policy: &request.policy,
            }),
            _ => None,
        };
        let mut retry_count = 0_u8;
        let mut subrequests_used = 0_u32;
        loop {
            if slot.mode == ProviderMode::Live && !request.policy.live_enabled {
                return Err(ProviderError::LiveDisabled(provider_id.to_owned()));
            }
            let operation_timeout = remaining_operation_timeout(
                started,
                total_timeout,
                request.policy.timeout_seconds,
            )?;
            let attempt_deadline = tokio::time::Instant::now()
                .checked_add(operation_timeout)
                .ok_or_else(|| {
                    ProviderError::InvalidRequest(
                        "operation deadline exceeds platform range".to_owned(),
                    )
                })?;
            if let Some(recovery) = recovery {
                let previous = tokio::time::timeout_at(
                    attempt_deadline,
                    recovery.cache.reserve_recovery(
                        recovery.execution_key,
                        recovery.page_key,
                        RecoveryReservation::PageAttempt,
                        recovery.policy,
                    ),
                )
                .await
                .map_err(|_| {
                    operation_timeout_error(
                        provider_id,
                        request.policy.timeout_seconds,
                        started,
                        total_timeout,
                    )
                })??;
                retry_count =
                    u8::try_from(previous).map_err(|_| ProviderError::BudgetExceeded {
                        kind: "page_attempts",
                        limit: u64::from(RecoveryReservation::PageAttempt.limit(&request.policy)),
                    })?;
                if retry_count > request.policy.max_retries {
                    return Err(ProviderError::BudgetExceeded {
                        kind: "page_attempts",
                        limit: u64::from(RecoveryReservation::PageAttempt.limit(&request.policy)),
                    });
                }
            }
            let mut context = PageExecutionContext {
                limiter: &slot.limiter,
                provider_id,
                mode: slot.mode,
                live_enabled: request.policy.live_enabled,
                minimum_interval_ms,
                started,
                total_timeout,
                attempt_deadline,
                per_operation_seconds: request.policy.timeout_seconds,
                used: &mut subrequests_used,
                recovery,
            };
            let result = tokio::time::timeout_at(
                attempt_deadline,
                slot.provider
                    .execute_page_with_context(request, &mut context),
            )
            .await
            .map_err(|_| {
                operation_timeout_error(
                    provider_id,
                    request.policy.timeout_seconds,
                    started,
                    total_timeout,
                )
            })
            .and_then(|page| page);

            match result {
                Ok(page) => {
                    page.validate().map_err(|error| ProviderError::Upstream {
                        provider: provider_id.to_owned(),
                        message: format!("provider page is invalid: {error}"),
                    })?;
                    let mut wrote_cache = false;
                    if request.policy.cache_write_enabled
                        && let Some(cache) = &self.cache
                        && let Some(cache_key) = cache_key.as_deref()
                    {
                        tokio::time::timeout(
                            remaining_operation_timeout(
                                started,
                                total_timeout,
                                request.policy.timeout_seconds,
                            )?,
                            cache.put(
                                cache_key,
                                &CachedProviderPage::from_page(cache_key.to_owned(), page.clone())?,
                            ),
                        )
                        .await
                        .map_err(|_| ProviderError::Timeout {
                            provider: provider_id.to_owned(),
                            timeout_seconds: request.policy.timeout_seconds,
                        })??;
                        warnings.push(format!("provider page cached as `{cache_key}`"));
                        wrote_cache = true;
                    }
                    return Ok((page, false, wrote_cache));
                }
                Err(error)
                    if retry_count < request.policy.max_retries
                        && slot.provider.is_retryable(&error) =>
                {
                    retry_count += 1;
                    warnings.push(format!(
                        "provider page retried after attempt {retry_count}: {error}"
                    ));
                    let provider_retry_after = match &error {
                        ProviderError::RateLimited { retry_after_ms, .. }
                        | ProviderError::HttpStatus { retry_after_ms, .. } => *retry_after_ms,
                        _ => None,
                    };
                    let base = request
                        .policy
                        .retry_base_delay_ms
                        .unwrap_or_else(|| minimum_interval_ms.max(100));
                    let maximum = request
                        .policy
                        .retry_max_delay_ms
                        .unwrap_or_else(|| base.saturating_mul(16));
                    if provider_retry_after.is_some_and(|delay| delay > maximum) {
                        return Err(error);
                    }
                    let exponent = u32::from(retry_count.saturating_sub(1)).min(20);
                    let calculated = base.saturating_mul(1_u64 << exponent).min(maximum);
                    let delay_ms = provider_retry_after.unwrap_or(calculated).min(maximum);
                    let delay = Duration::from_millis(delay_ms);
                    if let Some(limit) = total_timeout {
                        let remaining = limit.saturating_sub(started.elapsed());
                        if remaining.is_zero() || delay >= remaining {
                            return Err(ProviderError::BudgetExceeded {
                                kind: "total_timeout_seconds",
                                limit: request.policy.total_timeout_seconds.unwrap_or(0),
                            });
                        }
                    }
                    warnings.push(format!("bounded retry delay: {delay_ms} ms"));
                    sleep_within_total_budget(delay, started, total_timeout).await?;
                }
                Err(error) => return Err(error),
            }
        }
    }
}

async fn apply_rate_limit(
    limiter: &RateLimiter,
    min_interval_ms: u64,
) -> Result<tokio::sync::MutexGuard<'_, Option<tokio::time::Instant>>, ProviderError> {
    // Keep the lock across the wait. Record actual admission, not a future
    // reservation: delayed wakeups cannot release several operations in a burst.
    let previous = limiter.last_call.lock().await;
    loop {
        let interval = Duration::from_millis(
            limiter
                .floor_ms
                .load(Ordering::Relaxed)
                .max(min_interval_ms),
        );
        let now = tokio::time::Instant::now();
        let next = match *previous {
            Some(last) => last.checked_add(interval).ok_or_else(|| {
                ProviderError::InvalidRequest("rate interval exceeds platform range".to_owned())
            })?,
            None => now,
        };
        if next <= now {
            return Ok(previous);
        }
        tokio::time::sleep_until(next).await;
        // Re-read the monotonic floor after sleeping in case another execution
        // raised it while this waiter owned the scheduling lock.
    }
}

fn page_cache_key(
    provider_id: &str,
    provider_version: &str,
    provider_mode: ProviderMode,
    endpoint_label: Option<&str>,
    cache_namespace: Option<&str>,
    request: &SearchRequest,
) -> Result<String, ProviderError> {
    let cache_namespace = cache_namespace.ok_or_else(|| {
        ProviderError::Cache("a non-empty cache namespace is required".to_owned())
    })?;
    if cache_namespace.trim().is_empty() {
        return Err(ProviderError::Cache(
            "a non-empty cache namespace is required".to_owned(),
        ));
    }
    let canonical = canonical_json(&serde_json::json!({
        "cache_namespace": cache_namespace,
        "provider_id": provider_id,
        "provider_version": provider_version,
        "provider_mode": provider_mode.as_str(),
        "endpoint": endpoint_label,
        "review_id": request.review_id,
        "runtime_version": env!("CARGO_PKG_VERSION"),
        "strategy": request.strategy,
        "cursor": request.cursor,
        "page_size": request.page_size,
        "policy": {
            "max_records": request.policy.max_records,
            "max_pages": request.policy.max_pages,
            "timeout_seconds": request.policy.timeout_seconds,
            "total_timeout_seconds": request.policy.total_timeout_seconds,
            "max_retries": request.policy.max_retries,
            "min_interval_ms": request.policy.min_interval_ms,
            "retry_base_delay_ms": request.policy.retry_base_delay_ms,
            "retry_max_delay_ms": request.policy.retry_max_delay_ms,
            "max_response_bytes": request.policy.max_response_bytes,
        },
    }));
    let bytes = serde_json::to_vec(&canonical)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

fn provider_page_digest(page: &ProviderPage) -> Result<String, ProviderError> {
    canonical_digest(page)
}

fn canonical_digest<T: serde::Serialize>(value: &T) -> Result<String, ProviderError> {
    let value = serde_json::to_value(value)?;
    let canonical = canonical_json(&value);
    let bytes = serde_json::to_vec(&canonical)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

/// Compute the canonical BLAKE3 digest used to bind a source receipt to its records.
pub fn canonical_record_digest(records: &[BibliographicRecord]) -> Result<String, ProviderError> {
    canonical_digest(&records)
}

/// Recompute the exact request fingerprint used in a source receipt.
///
/// The caller supplies the original request (including its initial cursor)
/// and the independently selected provider/version. This is a local digest,
/// not authentication of the transport or approval of the search protocol.
pub fn source_request_digest(
    provider_id: &str,
    provider_version: &str,
    request: &SearchRequest,
) -> Result<String, ProviderError> {
    let fingerprint = canonical_json(&serde_json::json!({
        "provider_id": provider_id,
        "provider_version": provider_version,
        "runtime_version": env!("CARGO_PKG_VERSION"),
        "strategy": &request.strategy,
        "initial_cursor": &request.cursor,
        "page_size": request.page_size,
        "policy": &request.policy,
    }));
    let bytes = serde_json::to_vec(&fingerprint)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

/// Verify a source receipt against independently retained execution inputs
/// and the complete, ordered normalized record sequence.
///
/// The digest is meaningful only for the same runtime version. This checks
/// local consistency, not provider authenticity, recall or source rights.
pub fn verify_source_receipt_inputs(
    receipt: &SourceReceipt,
    request: &SearchRequest,
    provider_id: &str,
    provider_version: &str,
    records: &[BibliographicRecord],
) -> Result<(), ProviderError> {
    validate_request(request, &receipt.source_label)?;
    receipt
        .validate()
        .map_err(|_| ProviderError::InvalidRequest("invalid source receipt".to_owned()))?;
    if receipt.provider_id != provider_id
        || receipt.provider_version != provider_version
        || receipt.review_id != request.review_id
        || receipt.run_id != request.run_id
        || receipt.strategy_id != request.strategy.strategy_id
        || receipt.compiler_version != request.strategy.compiler_version
        || receipt.policy != request.policy
        || receipt.query_hash != source_request_digest(provider_id, provider_version, request)?
        || receipt.records_retrieved != usize_to_u64(records.len())
        || receipt.records_retrieved > request.policy.max_records
        || receipt.pages_retrieved > request.policy.max_pages
        || receipt.result_digest != canonical_record_digest(records)?
    {
        return Err(ProviderError::InvalidRequest(
            "retained request or record sequence does not match source receipt".to_owned(),
        ));
    }
    let mut identities = BTreeSet::new();
    for record in records {
        if record.source_receipt_id != receipt.receipt_id
            || record.validate().is_err()
            || !identities.insert(&record.record_id)
        {
            return Err(ProviderError::InvalidRequest(
                "retained record identity or receipt linkage is invalid".to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_cache_namespace(namespace: String) -> Result<String, ProviderError> {
    if namespace.trim().is_empty() {
        return Err(ProviderError::Cache(
            "a non-empty authority-derived cache namespace is required".to_owned(),
        ));
    }
    Ok(namespace)
}

fn validate_manifest(
    manifest: &ProviderManifest,
    mode: ProviderMode,
    endpoint_label: Option<&str>,
) -> Result<Option<String>, ProviderError> {
    for (field, value) in [
        ("provider_id", manifest.provider_id.as_str()),
        ("display_name", manifest.display_name.as_str()),
        ("version", manifest.version.as_str()),
    ] {
        if value.trim().is_empty() {
            return Err(ProviderError::InvalidManifest(format!(
                "`{field}` must not be empty"
            )));
        }
    }
    if !manifest.capabilities.contains(&ProviderCapability::Search) {
        return Err(ProviderError::InvalidManifest(
            "search adapters must declare the search capability".to_owned(),
        ));
    }
    if mode == ProviderMode::Live && manifest.allowed_hosts.is_empty() {
        return Err(ProviderError::InvalidManifest(
            "live adapters must declare at least one allowed endpoint host".to_owned(),
        ));
    }
    if manifest
        .allowed_hosts
        .iter()
        .any(|host| host.trim().is_empty() || host.contains('/') || host.contains('@'))
    {
        return Err(ProviderError::InvalidManifest(
            "allowed hosts must be bare, non-empty host names".to_owned(),
        ));
    }
    for host in &manifest.allowed_hosts {
        let canonical_host = host.trim_end_matches('.');
        if canonical_host.eq_ignore_ascii_case("localhost")
            || canonical_host.to_ascii_lowercase().ends_with(".localhost")
        {
            return Err(ProviderError::InvalidManifest(
                "allowed hosts must not name localhost".to_owned(),
            ));
        }
        if let Ok(address) = canonical_host.parse::<IpAddr>()
            && validate_resolved_endpoint_addresses(
                &manifest.provider_id,
                canonical_host,
                &[address],
            )
            .is_err()
        {
            return Err(ProviderError::InvalidManifest(format!(
                "allowed host `{canonical_host}` is a prohibited network address"
            )));
        }
    }
    if mode == ProviderMode::Live {
        let endpoint_label = endpoint_label.ok_or_else(|| {
            ProviderError::InvalidManifest(
                "live adapters must expose a redacted HTTPS endpoint label".to_owned(),
            )
        })?;
        let endpoint = url::Url::parse(endpoint_label).map_err(|error| {
            ProviderError::InvalidManifest(format!(
                "live endpoint label is not a valid URL: {error}"
            ))
        })?;
        if endpoint.scheme() != "https" {
            return Err(ProviderError::InvalidManifest(
                "live endpoint labels must use HTTPS".to_owned(),
            ));
        }
        if !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
        {
            return Err(ProviderError::InvalidManifest(
                "live endpoint labels must not contain credentials, a query, or a fragment"
                    .to_owned(),
            ));
        }
        let host = endpoint.host_str().ok_or_else(|| {
            ProviderError::InvalidManifest("live endpoint label must include a host".to_owned())
        })?;
        if !manifest.allowed_hosts.iter().any(|allowed| allowed == host) {
            return Err(ProviderError::InvalidManifest(format!(
                "live endpoint host `{host}` is not present in allowed_hosts"
            )));
        }
        return Ok(Some(endpoint.origin().ascii_serialization()));
    }
    Ok(endpoint_label.map(str::to_owned))
}

fn validate_request(request: &SearchRequest, source_label: &str) -> Result<(), ProviderError> {
    request
        .strategy
        .validate()
        .map_err(|error| ProviderError::InvalidRequest(error.to_string()))?;
    request
        .policy
        .validate()
        .map_err(|error| ProviderError::InvalidRequest(error.to_string()))?;
    for (field, value) in [
        ("review_id", request.review_id.as_str()),
        ("run_id", request.run_id.as_str()),
        ("strategy_id", request.strategy.strategy_id.as_str()),
        ("source_label", source_label),
    ] {
        if value.trim().is_empty() {
            return Err(ProviderError::InvalidRequest(format!(
                "`{field}` must not be empty"
            )));
        }
    }
    if request.page_size == 0 {
        return Err(ProviderError::InvalidRequest(
            "page_size must be greater than zero".to_owned(),
        ));
    }
    if request.policy.max_pages == 0 {
        return Err(ProviderError::InvalidRequest(
            "max_pages must be greater than zero".to_owned(),
        ));
    }
    if request.policy.max_records == 0 {
        return Err(ProviderError::InvalidRequest(
            "max_records must be greater than zero".to_owned(),
        ));
    }
    if request.policy.timeout_seconds == 0 {
        return Err(ProviderError::InvalidRequest(
            "timeout_seconds must be greater than zero".to_owned(),
        ));
    }
    Ok(())
}

fn usize_to_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn remaining_operation_timeout(
    started: tokio::time::Instant,
    total_timeout: Option<Duration>,
    per_operation_seconds: u64,
) -> Result<Duration, ProviderError> {
    let per_operation = Duration::from_secs(per_operation_seconds);
    if let Some(total_timeout) = total_timeout {
        let remaining = total_timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: total_timeout.as_secs(),
            });
        }
        return Ok(remaining.min(per_operation));
    }
    Ok(per_operation)
}

fn operation_timeout_error(
    provider_id: &str,
    per_operation_seconds: u64,
    started: tokio::time::Instant,
    total_timeout: Option<Duration>,
) -> ProviderError {
    if total_timeout.is_some_and(|limit| started.elapsed() >= limit) {
        ProviderError::BudgetExceeded {
            kind: "total_timeout_seconds",
            limit: total_timeout.map_or(0, |limit| limit.as_secs()),
        }
    } else {
        ProviderError::Timeout {
            provider: provider_id.to_owned(),
            timeout_seconds: per_operation_seconds,
        }
    }
}

async fn sleep_within_total_budget(
    duration: Duration,
    started: tokio::time::Instant,
    total_timeout: Option<Duration>,
) -> Result<(), ProviderError> {
    let Some(limit) = total_timeout else {
        tokio::time::sleep(duration).await;
        return Ok(());
    };
    let remaining = limit.saturating_sub(started.elapsed());
    if remaining.is_zero()
        || duration >= remaining
        || tokio::time::timeout(remaining, tokio::time::sleep(duration))
            .await
            .is_err()
    {
        return Err(ProviderError::BudgetExceeded {
            kind: "total_timeout_seconds",
            limit: limit.as_secs(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use evidence_search_contracts::{
        BibliographicRecord, CompiledStrategy, ExecutionPolicy, ProviderSupportLevel,
        RecordIdentifiers, RecordKind, SearchDialect,
    };

    use super::*;

    struct EmptyFixture;

    struct RecordFixture;

    struct BudgetFixture {
        calls: Arc<AtomicUsize>,
        extra_record: bool,
        has_next_page: bool,
    }

    struct DuplicateRecordFixture;

    struct TerminalEchoFixture {
        total: u64,
    }

    struct CountingLive {
        calls: Arc<AtomicUsize>,
        endpoint: String,
    }

    struct TamperCache {
        envelope: CachedProviderPage,
    }

    struct StatefulEndpointLive {
        endpoint_calls: AtomicUsize,
    }

    struct PendingCache;
    struct PendingWriteCache;
    struct PendingProvider;
    struct RetryableProvider;

    #[async_trait]
    impl SearchProvider for PendingProvider {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            std::future::pending().await
        }
    }

    #[async_trait]
    impl SearchProvider for RetryableProvider {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            Err(ProviderError::RateLimited {
                provider: "empty".to_owned(),
                retry_after_ms: Some(2_000),
            })
        }
    }

    #[async_trait]
    impl PageCache for TamperCache {
        async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
            Ok(Some(self.envelope.clone()))
        }

        async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
            Ok(())
        }
    }

    #[async_trait]
    impl PageCache for PendingCache {
        async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
            std::future::pending().await
        }

        async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
            std::future::pending().await
        }
    }

    #[async_trait]
    impl PageCache for PendingWriteCache {
        async fn get(&self, _key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
            Ok(None)
        }

        async fn put(&self, _key: &str, _page: &CachedProviderPage) -> Result<(), ProviderError> {
            std::future::pending().await
        }
    }

    #[async_trait]
    impl SearchProvider for EmptyFixture {
        fn manifest(&self) -> ProviderManifest {
            ProviderManifest {
                provider_id: "empty".to_owned(),
                display_name: "Empty fixture".to_owned(),
                version: "1".to_owned(),
                support_level: ProviderSupportLevel::FixtureBacked,
                capabilities: vec![ProviderCapability::Search],
                allowed_hosts: Vec::new(),
                authentication_required: false,
                licensed: false,
                default_min_interval_ms: 0,
                policy_notes: Vec::new(),
            }
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            Ok(ProviderPage {
                schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
                records: Vec::new(),
                next_cursor: None,
                total_available: Some(0),
                diagnostics: BTreeMap::new(),
            })
        }
    }

    #[async_trait]
    impl SearchProvider for RecordFixture {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            Ok(ProviderPage {
                schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
                records: vec![BibliographicRecord {
                    schema_version: evidence_search_contracts::BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION
                        .to_owned(),
                    record_id: "record-1".to_owned(),
                    source_receipt_id: "pending".to_owned(),
                    native_id: "native-1".to_owned(),
                    kind: RecordKind::JournalArticle,
                    identifiers: RecordIdentifiers::default(),
                    title: "Example".to_owned(),
                    abstract_text: None,
                    authors: Vec::new(),
                    container_title: None,
                    publication_year: None,
                    publication_date: None,
                    languages: Vec::new(),
                    subjects: Vec::new(),
                    urls: Vec::new(),
                    provider_metadata: serde_json::Value::Null,
                }],
                next_cursor: None,
                total_available: Some(1),
                diagnostics: BTreeMap::new(),
            })
        }
    }

    #[async_trait]
    impl SearchProvider for BudgetFixture {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut page = RecordFixture.execute_page(request).await?;
            if self.extra_record
                && let Some(mut record) = page.records.first().cloned()
            {
                record.record_id = "record-2".to_owned();
                record.native_id = "native-2".to_owned();
                page.records.push(record);
            }
            page.next_cursor = self.has_next_page.then(|| "next-page".to_owned());
            page.total_available = Some(if self.extra_record || self.has_next_page {
                2
            } else {
                1
            });
            Ok(page)
        }
    }

    #[async_trait]
    impl SearchProvider for DuplicateRecordFixture {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            let mut page = RecordFixture.execute_page(request).await?;
            page.next_cursor = request.cursor.is_none().then(|| "next-page".to_owned());
            page.total_available = Some(2);
            Ok(page)
        }
    }

    #[async_trait]
    impl SearchProvider for TerminalEchoFixture {
        fn manifest(&self) -> ProviderManifest {
            EmptyFixture.manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Fixture
        }

        fn endpoint_label(&self) -> Option<String> {
            None
        }

        async fn execute_page(
            &self,
            request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            let mut page = if request.cursor.is_none() {
                RecordFixture.execute_page(request).await?
            } else {
                EmptyFixture.execute_page(request).await?
            };
            page.next_cursor = Some("next-page".to_owned());
            page.total_available = Some(self.total);
            Ok(page)
        }
    }

    #[async_trait]
    impl SearchProvider for CountingLive {
        fn manifest(&self) -> ProviderManifest {
            ProviderManifest {
                provider_id: "live".to_owned(),
                display_name: "Counting live provider".to_owned(),
                version: "1".to_owned(),
                support_level: ProviderSupportLevel::OptInLive,
                capabilities: vec![ProviderCapability::Search],
                allowed_hosts: vec!["example.test".to_owned(), "other.example.test".to_owned()],
                authentication_required: false,
                licensed: false,
                default_min_interval_ms: 0,
                policy_notes: Vec::new(),
            }
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Live
        }

        fn endpoint_label(&self) -> Option<String> {
            Some(self.endpoint.clone())
        }

        async fn execute_page(
            &self,
            _request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            EmptyFixture.execute_page(_request).await
        }
    }

    #[async_trait]
    impl SearchProvider for StatefulEndpointLive {
        fn manifest(&self) -> ProviderManifest {
            CountingLive {
                calls: Arc::new(AtomicUsize::new(0)),
                endpoint: String::new(),
            }
            .manifest()
        }

        fn mode(&self) -> ProviderMode {
            ProviderMode::Live
        }

        fn endpoint_label(&self) -> Option<String> {
            if self.endpoint_calls.fetch_add(1, Ordering::SeqCst) == 0 {
                Some("https://example.test/search".to_owned())
            } else {
                Some("https://user:secret@example.test/search?api_key=secret".to_owned())
            }
        }

        async fn execute_page(
            &self,
            request: &SearchRequest,
        ) -> Result<ProviderPage, ProviderError> {
            EmptyFixture.execute_page(request).await
        }
    }

    fn request() -> SearchRequest {
        SearchRequest {
            review_id: "r1".to_owned(),
            run_id: "run1".to_owned(),
            strategy: CompiledStrategy {
                schema_version: evidence_search_contracts::COMPILED_STRATEGY_SCHEMA_VERSION
                    .to_owned(),
                strategy_id: "s1".to_owned(),
                dialect: SearchDialect::GenericBoolean,
                query: "example".to_owned(),
                warnings: Vec::new(),
                fidelity: evidence_search_contracts::TranslationFidelity::Exact,
                review_required: false,
                loss_codes: Vec::new(),
                compilation_hash: "hash".to_owned(),
                compiler_version: "test".to_owned(),
            },
            cursor: None,
            page_size: 100,
            policy: ExecutionPolicy {
                live_enabled: false,
                max_records: 100,
                max_pages: 2,
                timeout_seconds: 2,
                total_timeout_seconds: Some(5),
                max_retries: 0,
                min_interval_ms: 0,
                retry_base_delay_ms: Some(100),
                retry_max_delay_ms: Some(1_000),
                max_response_bytes: Some(1_000_000),
                replay_enabled: true,
                cache_write_enabled: false,
            },
        }
    }

    fn registry_with_cache(cache: Arc<dyn PageCache>, namespace: &str) -> ProviderRegistry {
        let configured = ProviderRegistry::new().with_cache(cache, namespace);
        assert!(configured.is_ok());
        configured.unwrap_or_default()
    }

    async fn assert_record_budget_warning(
        extra_record: bool,
        has_next_page: bool,
        expected_warnings: usize,
    ) -> Result<(), ProviderError> {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(BudgetFixture {
            calls: Arc::clone(&calls),
            extra_record,
            has_next_page,
        }))?;
        let mut bounded = request();
        bounded.policy.max_records = 1;
        let result = registry.execute("empty", bounded, "fixture").await?;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.receipt.records_retrieved, 1);
        assert_eq!(result.receipt.pages_retrieved, 1);
        assert_eq!(
            result
                .receipt
                .warnings
                .iter()
                .filter(|warning| warning.as_str() == "records truncated at max_records budget")
                .count(),
            expected_warnings,
        );
        Ok(())
    }

    #[tokio::test]
    async fn record_budget_exact_page_with_continuation_warns() -> Result<(), ProviderError> {
        assert_record_budget_warning(false, true, 1).await
    }

    #[tokio::test]
    async fn record_budget_exact_terminal_page_does_not_warn() -> Result<(), ProviderError> {
        assert_record_budget_warning(false, false, 0).await
    }

    #[tokio::test]
    async fn record_budget_within_page_overflow_warns_once() -> Result<(), ProviderError> {
        assert_record_budget_warning(true, true, 1).await
    }

    #[tokio::test]
    async fn reconciled_empty_terminal_cursor_echo_completes() -> Result<(), ProviderError> {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(TerminalEchoFixture { total: 1 }))?;
        let mut bounded = request();
        bounded.policy.max_pages = 3;
        let result = registry.execute("empty", bounded, "fixture").await?;
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.receipt.pages_retrieved, 2);
        assert!(result.receipt.warnings.iter().any(|warning| {
            warning == "empty terminal cursor echo reconciled with provider-reported total"
        }));
        Ok(())
    }

    #[tokio::test]
    async fn unreconciled_empty_cursor_echo_fails_closed() -> Result<(), ProviderError> {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(TerminalEchoFixture { total: 2 }))?;
        let mut bounded = request();
        bounded.policy.max_pages = 3;
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(
            result,
            Err(ProviderError::Upstream { message, .. })
                if message == "provider repeated a pagination cursor"
        ));
        Ok(())
    }

    #[tokio::test]
    async fn overlapping_pages_cannot_emit_a_successful_receipt() -> Result<(), ProviderError> {
        let cache = Arc::new(MemoryPageCache::new());
        let mut registry = registry_with_cache(cache.clone(), "duplicate-page-fixture");
        registry.register(Arc::new(DuplicateRecordFixture))?;
        let mut bounded = request();
        bounded.policy.cache_write_enabled = true;
        for _ in 0..2 {
            let result = registry.execute("empty", bounded.clone(), "fixture").await;
            assert!(matches!(
                result,
                Err(ProviderError::Upstream { provider, message })
                    if provider == "empty"
                        && message == "provider repeated a record identity across pages"
            ));
        }
        assert_eq!(cache.len().await, 2);
        Ok(())
    }

    #[tokio::test]
    async fn repeated_cursor_fails_closed() -> Result<(), ProviderError> {
        for (initial_cursor, expected_calls) in [(None, 2), (Some("next-page".to_owned()), 1)] {
            let calls = Arc::new(AtomicUsize::new(0));
            let mut registry = ProviderRegistry::new();
            registry.register(Arc::new(BudgetFixture {
                calls: Arc::clone(&calls),
                extra_record: false,
                has_next_page: true,
            }))?;
            let mut bounded = request();
            bounded.cursor = initial_cursor;
            bounded.policy.max_pages = 3;
            let result = registry.execute("empty", bounded, "fixture").await;
            assert!(matches!(
                result,
                Err(ProviderError::Upstream { provider, message })
                    if provider == "empty" && message == "provider repeated a pagination cursor"
            ));
            assert_eq!(calls.load(Ordering::SeqCst), expected_calls);
        }
        Ok(())
    }

    #[tokio::test]
    async fn fixture_executes_without_live_permission() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let result = registry.execute("empty", request(), "fixture").await;
        assert!(result.is_ok());
        if let Ok(result) = result {
            assert_eq!(result.receipt.execution_mode, "fixture");
            assert_eq!(result.receipt.records_retrieved, 0);
        }
    }

    #[tokio::test]
    async fn page_cache_supports_write_then_replay() {
        let cache = Arc::new(MemoryPageCache::new());
        let mut registry = registry_with_cache(cache.clone(), "tenant-a");
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let mut first_request = request();
        first_request.policy.cache_write_enabled = true;
        let first = registry.execute("empty", first_request, "fixture").await;
        assert!(first.is_ok());
        if let Ok(first) = first {
            assert_eq!(first.receipt.cache_writes, 1);
            assert_eq!(first.receipt.cache_hits, 0);
        }
        assert_eq!(cache.len().await, 1);

        let replay = registry.execute("empty", request(), "fixture").await;
        assert!(replay.is_ok());
        if let Ok(replay) = replay {
            assert_eq!(replay.receipt.cache_hits, 1);
            assert_eq!(replay.receipt.execution_mode, "replay");
        }
    }

    #[tokio::test]
    async fn receipt_inputs_bind_original_request_and_ordered_records() -> Result<(), ProviderError>
    {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(RecordFixture))?;
        let original = request();
        let result = registry
            .execute("empty", original.clone(), "fixture")
            .await?;
        verify_source_receipt_inputs(&result.receipt, &original, "empty", "1", &result.records)?;
        let mut changed = original.clone();
        changed.strategy.query.push_str(" changed");
        assert!(
            verify_source_receipt_inputs(&result.receipt, &changed, "empty", "1", &result.records)
                .is_err()
        );
        assert!(
            verify_source_receipt_inputs(&result.receipt, &original, "empty", "2", &result.records)
                .is_err()
        );
        let mut records = result.records.clone();
        if let Some(record) = records.first_mut() {
            record.title.push_str(" changed");
        }
        assert!(
            verify_source_receipt_inputs(&result.receipt, &original, "empty", "1", &records)
                .is_err()
        );
        assert!(
            verify_source_receipt_inputs(&result.receipt, &original, "empty", "1", &[]).is_err()
        );
        Ok(())
    }

    #[tokio::test]
    async fn receipt_digest_covers_returned_records() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(RecordFixture)).is_ok());
        let result = registry.execute("empty", request(), "fixture").await;
        assert!(result.is_ok());
        if let Ok(result) = result {
            let recomputed = canonical_digest(&result.records);
            assert!(recomputed.is_ok());
            assert_eq!(result.receipt.result_digest, recomputed.unwrap_or_default());
            assert!(
                result
                    .records
                    .iter()
                    .all(|record| record.source_receipt_id == result.receipt.receipt_id)
            );
        }
    }

    #[tokio::test]
    async fn live_cache_replays_without_live_authority_and_miss_fails_closed() {
        let cache = Arc::new(MemoryPageCache::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let provider = Arc::new(CountingLive {
            calls: calls.clone(),
            endpoint: "https://example.test/search".to_owned(),
        });
        let mut registry = registry_with_cache(cache.clone(), "tenant-a");
        assert!(registry.register(provider).is_ok());

        let mut online = request();
        online.policy.live_enabled = true;
        online.policy.cache_write_enabled = true;
        assert!(
            registry
                .execute("live", online, "live source")
                .await
                .is_ok()
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let offline = request();
        let replay = registry.execute("live", offline, "live source").await;
        assert!(replay.is_ok());
        if let Ok(replay) = replay {
            assert_eq!(replay.receipt.execution_mode, "replay");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let mut miss = request();
        miss.cursor = Some("uncached-page".to_owned());
        assert!(matches!(
            registry.execute("live", miss, "live source").await,
            Err(ProviderError::LiveDisabled(provider)) if provider == "live"
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let mut changed_query = request();
        changed_query.strategy.query = "different query with reused hash".to_owned();
        assert!(matches!(
            registry
                .execute("live", changed_query, "live source")
                .await,
            Err(ProviderError::LiveDisabled(provider)) if provider == "live"
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn cache_namespace_prevents_cross_authority_replay() {
        let cache = Arc::new(MemoryPageCache::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut writer = registry_with_cache(cache.clone(), "tenant-a");
        assert!(
            writer
                .register(Arc::new(CountingLive {
                    calls: calls.clone(),
                    endpoint: "https://example.test/search".to_owned(),
                }))
                .is_ok()
        );
        let mut online = request();
        online.policy.live_enabled = true;
        online.policy.cache_write_enabled = true;
        assert!(writer.execute("live", online, "live source").await.is_ok());

        let mut reader = registry_with_cache(cache.clone(), "tenant-b");
        assert!(
            reader
                .register(Arc::new(CountingLive {
                    calls: calls.clone(),
                    endpoint: "https://example.test/search".to_owned(),
                }))
                .is_ok()
        );
        assert!(matches!(
            reader.execute("live", request(), "live source").await,
            Err(ProviderError::LiveDisabled(provider)) if provider == "live"
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let mut same_tenant_reader = registry_with_cache(cache.clone(), "tenant-a");
        assert!(
            same_tenant_reader
                .register(Arc::new(CountingLive {
                    calls: calls.clone(),
                    endpoint: "https://example.test/search".to_owned(),
                }))
                .is_ok()
        );
        let mut other_review = request();
        other_review.review_id = "r2".to_owned();
        assert!(matches!(
            same_tenant_reader
                .execute("live", other_review, "live source")
                .await,
            Err(ProviderError::LiveDisabled(provider)) if provider == "live"
        ));

        let mut other_endpoint = registry_with_cache(cache, "tenant-a");
        assert!(
            other_endpoint
                .register(Arc::new(CountingLive {
                    calls: calls.clone(),
                    endpoint: "https://other.example.test/search".to_owned(),
                }))
                .is_ok()
        );
        assert!(matches!(
            other_endpoint
                .execute("live", request(), "live source")
                .await,
            Err(ProviderError::LiveDisabled(provider)) if provider == "live"
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn cache_rejects_wrong_request_envelope() {
        let page = EmptyFixture.execute_page(&request()).await;
        assert!(page.is_ok());
        let page = page.unwrap_or_else(|_| ProviderPage {
            schema_version: evidence_search_contracts::PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
            records: Vec::new(),
            next_cursor: None,
            total_available: None,
            diagnostics: BTreeMap::new(),
        });
        let digest = provider_page_digest(&page);
        assert!(digest.is_ok());
        let cache = Arc::new(TamperCache {
            envelope: CachedProviderPage {
                request_key: "wrong-request".to_owned(),
                page,
                response_digest: digest.unwrap_or_default(),
            },
        });
        let mut registry = registry_with_cache(cache, "tenant-a");
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        assert!(matches!(
            registry.execute("empty", request(), "fixture").await,
            Err(ProviderError::Cache(message)) if message.contains("different request key")
        ));
    }

    #[tokio::test]
    async fn cache_rejects_stale_response_digest() {
        let page = EmptyFixture.execute_page(&request()).await;
        assert!(page.is_ok());
        if let Ok(page) = page {
            let cache = Arc::new(TamperCache {
                envelope: CachedProviderPage {
                    request_key: page_cache_key(
                        "empty",
                        "1",
                        ProviderMode::Fixture,
                        None,
                        Some("tenant-a"),
                        &request(),
                    )
                    .unwrap_or_default(),
                    page,
                    response_digest: "stale".to_owned(),
                },
            });
            let mut registry = registry_with_cache(cache, "tenant-a");
            assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
            assert!(matches!(
                registry.execute("empty", request(), "fixture").await,
                Err(ProviderError::Cache(message)) if message.contains("response digest")
            ));
        }
    }

    #[tokio::test]
    async fn cache_rejects_semantically_invalid_pages_with_valid_digests() {
        let page = ProviderPage {
            schema_version: "invalid-schema".to_owned(),
            records: Vec::new(),
            next_cursor: None,
            total_available: None,
            diagnostics: BTreeMap::new(),
        };
        let digest = provider_page_digest(&page);
        assert!(digest.is_ok());
        let key = page_cache_key(
            "empty",
            "1",
            ProviderMode::Fixture,
            None,
            Some("tenant-a"),
            &request(),
        );
        assert!(key.is_ok());
        let cache = Arc::new(TamperCache {
            envelope: CachedProviderPage {
                request_key: key.unwrap_or_default(),
                page,
                response_digest: digest.unwrap_or_default(),
            },
        });
        let mut registry = registry_with_cache(cache, "tenant-a");
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        assert!(matches!(
            registry.execute("empty", request(), "fixture").await,
            Err(ProviderError::Cache(message)) if message.contains("invalid")
        ));
    }

    #[tokio::test]
    async fn registration_snapshots_the_validated_endpoint() {
        let mut registry = ProviderRegistry::new();
        let provider = Arc::new(StatefulEndpointLive {
            endpoint_calls: AtomicUsize::new(0),
        });
        assert!(registry.register(provider.clone()).is_ok());
        let mut online = request();
        online.policy.live_enabled = true;
        let result = registry.execute("live", online, "live source").await;
        assert!(result.is_ok());
        if let Ok(result) = result {
            assert_eq!(
                result.receipt.endpoint.as_deref(),
                Some("https://example.test")
            );
        }
        assert_eq!(provider.endpoint_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn endpoint_paths_are_redacted_to_the_validated_origin() {
        let mut registry = ProviderRegistry::new();
        assert!(
            registry
                .register(Arc::new(CountingLive {
                    calls: Arc::new(AtomicUsize::new(0)),
                    endpoint: "https://example.test/api-key/secret/search".to_owned(),
                }))
                .is_ok()
        );
        let mut online = request();
        online.policy.live_enabled = true;
        let result = registry.execute("live", online, "live source").await;
        assert!(result.is_ok());
        if let Ok(result) = result {
            assert_eq!(
                result.receipt.endpoint.as_deref(),
                Some("https://example.test")
            );
        }
    }

    #[tokio::test]
    async fn cache_reads_are_bounded_by_the_execution_timeout() {
        let mut registry = registry_with_cache(Arc::new(PendingCache), "tenant-a");
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.total_timeout_seconds = Some(1);
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(result, Err(ProviderError::Timeout { .. })));
    }

    #[tokio::test]
    async fn cache_writes_are_bounded_by_the_execution_timeout() {
        let mut registry = registry_with_cache(Arc::new(PendingWriteCache), "tenant-a");
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.total_timeout_seconds = Some(1);
        bounded.policy.cache_write_enabled = true;
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(result, Err(ProviderError::Timeout { .. })));
    }

    #[tokio::test(start_paused = true)]
    async fn provider_calls_cannot_exceed_the_total_timeout() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(PendingProvider)).is_ok());
        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.total_timeout_seconds = Some(1);
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(
            result,
            Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: 1
            })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn rate_limit_waits_cannot_exceed_the_total_timeout() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let mut first = request();
        first.policy.min_interval_ms = 2_000;
        assert!(registry.execute("empty", first, "fixture").await.is_ok());

        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.min_interval_ms = 2_000;
        bounded.policy.total_timeout_seconds = Some(1);
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(
            result,
            Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: 1
            })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn retry_delays_cannot_exceed_the_total_timeout() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(RetryableProvider)).is_ok());
        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.max_retries = 1;
        bounded.policy.retry_max_delay_ms = Some(2_000);
        bounded.policy.total_timeout_seconds = Some(1);
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(matches!(
            result,
            Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: 1
            })
        ));
    }

    #[test]
    fn cache_configuration_rejects_missing_or_empty_authority_namespace() {
        let cache = Arc::new(MemoryPageCache::new());
        assert!(
            ProviderRegistry::new()
                .with_cache(cache.clone(), " ")
                .is_err()
        );
        let mut registry = ProviderRegistry::new();
        assert!(registry.set_cache(Some(cache), None).is_err());
    }

    #[test]
    fn canonical_digest_ignores_json_object_insertion_order() {
        let first = serde_json::from_str::<serde_json::Value>(r#"{"a":1,"b":2}"#);
        let second = serde_json::from_str::<serde_json::Value>(r#"{"b":2,"a":1}"#);
        assert!(first.is_ok() && second.is_ok());
        if let (Ok(first), Ok(second)) = (first, second) {
            assert_eq!(
                canonical_digest(&first).unwrap_or_default(),
                canonical_digest(&second).unwrap_or_default()
            );
        }
    }

    #[test]
    fn live_endpoint_labels_reject_secret_bearing_components() {
        for endpoint in [
            "https://user:secret@example.test/search",
            "https://example.test/search?api_key=secret",
            "https://example.test/search#secret",
        ] {
            let mut registry = ProviderRegistry::new();
            let result = registry.register(Arc::new(CountingLive {
                calls: Arc::new(AtomicUsize::new(0)),
                endpoint: endpoint.to_owned(),
            }));
            assert!(matches!(result, Err(ProviderError::InvalidManifest(_))));
        }
    }

    #[test]
    fn live_manifests_reject_literal_and_localhost_destinations() {
        for host in [
            "localhost",
            "api.localhost",
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "::1",
            "fe80::1",
        ] {
            let manifest = ProviderManifest {
                provider_id: "test".to_owned(),
                display_name: "Test".to_owned(),
                version: "1".to_owned(),
                support_level: ProviderSupportLevel::OptInLive,
                capabilities: vec![ProviderCapability::Search],
                allowed_hosts: vec![host.to_owned()],
                authentication_required: false,
                licensed: false,
                default_min_interval_ms: 0,
                policy_notes: Vec::new(),
            };
            let endpoint = if host.contains(':') {
                format!("https://[{host}]/search")
            } else {
                format!("https://{host}/search")
            };
            let result = validate_manifest(&manifest, ProviderMode::Live, Some(&endpoint));
            assert!(
                matches!(result, Err(ProviderError::InvalidManifest(_))),
                "host `{host}` must be denied"
            );
        }
    }

    #[test]
    fn resolved_endpoint_addresses_fail_closed_for_every_answer() {
        let public = "93.184.216.34".parse::<IpAddr>();
        let private = "10.0.0.8".parse::<IpAddr>();
        let metadata = "169.254.169.254".parse::<IpAddr>();
        let ipv6_loopback = "::1".parse::<IpAddr>();
        let mapped_loopback = "::ffff:127.0.0.1".parse::<IpAddr>();
        assert!(
            public.is_ok()
                && private.is_ok()
                && metadata.is_ok()
                && ipv6_loopback.is_ok()
                && mapped_loopback.is_ok()
        );
        if let (Ok(public), Ok(private), Ok(metadata), Ok(ipv6_loopback), Ok(mapped_loopback)) =
            (public, private, metadata, ipv6_loopback, mapped_loopback)
        {
            assert!(validate_resolved_endpoint_addresses("test", "example.test", &[]).is_err());
            assert!(
                validate_resolved_endpoint_addresses("test", "example.test", &[public]).is_ok()
            );
            assert!(
                validate_resolved_endpoint_addresses("test", "example.test", &[public, private])
                    .is_err()
            );
            assert!(
                validate_resolved_endpoint_addresses("test", "example.test", &[metadata]).is_err()
            );
            assert!(
                validate_resolved_endpoint_addresses("test", "example.test", &[ipv6_loopback])
                    .is_err()
            );
            assert!(
                validate_resolved_endpoint_addresses("test", "example.test", &[mapped_loopback])
                    .is_err()
            );
            let zero_net = IpAddr::V4(Ipv4Addr::new(0, 0, 0, 1));
            let site_local = IpAddr::V6(Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 1));
            let nat64_private = IpAddr::V6(Ipv6Addr::new(0x0064, 0xff9b, 0, 0, 0, 0, 0x0a00, 1));
            for prohibited in [zero_net, site_local, nat64_private] {
                assert!(
                    validate_resolved_endpoint_addresses("test", "example.test", &[prohibited])
                        .is_err()
                );
            }
        }
    }

    #[tokio::test]
    async fn zero_page_size_is_rejected() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        let mut invalid = request();
        invalid.page_size = 0;
        assert!(matches!(
            registry.execute("empty", invalid, "fixture").await,
            Err(ProviderError::InvalidRequest(_))
        ));
    }

    #[test]
    fn authorized_execution_policy_fails_closed_for_unlisted_live_and_overbudget_requests() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(EmptyFixture)).is_ok());
        assert!(
            registry
                .register(Arc::new(CountingLive {
                    calls: Arc::new(AtomicUsize::new(0)),
                    endpoint: "https://example.test/search".to_owned(),
                }))
                .is_ok()
        );

        let default_policy = ProviderExecutionBudgetPolicy::default();
        assert!(default_policy.allowed_providers.is_empty());
        assert!(!default_policy.allow_live);
        assert_eq!(default_policy.max_total_pages, 0);
        assert_eq!(default_policy.max_total_records, 0);
        assert_eq!(default_policy.max_total_timeout_seconds, 0);
        assert!(default_policy.require_explicit_authorization);

        assert!(matches!(
            registry.validate_authorized_execution(
                "missing",
                &request(),
                "fixture",
                &default_policy,
            ),
            Err(ProviderError::NotRegistered(id)) if id == "missing"
        ));
        assert!(matches!(
            registry.validate_authorized_execution("empty", &request(), "fixture", &default_policy),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut allowed = BTreeSet::new();
        allowed.insert("empty".to_owned());
        let fixture_policy = ProviderExecutionBudgetPolicy {
            allowed_providers: allowed.clone(),
            allow_live: false,
            max_total_pages: 2,
            max_total_records: 100,
            max_total_timeout_seconds: 5,
            require_explicit_authorization: true,
        };
        assert!(
            registry
                .validate_authorized_execution("empty", &request(), "fixture", &fixture_policy)
                .is_ok()
        );

        // Disabling explicit authorization allows unlisted fixture providers within budget.
        let implicit_policy = ProviderExecutionBudgetPolicy {
            allowed_providers: BTreeSet::new(),
            require_explicit_authorization: false,
            ..fixture_policy
        };
        assert!(
            registry
                .validate_authorized_execution("empty", &request(), "fixture", &implicit_policy)
                .is_ok()
        );

        // Live provider or live_enabled request fails closed when allow_live is false.
        let mut live_listed = allowed;
        live_listed.insert("live".to_owned());
        let live_denied_policy = ProviderExecutionBudgetPolicy {
            allowed_providers: live_listed,
            ..fixture_policy
        };
        assert!(matches!(
            registry.validate_authorized_execution(
                "live",
                &request(),
                "live source",
                &live_denied_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));
        let mut live_request = request();
        live_request.policy.live_enabled = true;
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &live_request,
                "fixture",
                &live_denied_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let live_allowed_policy = ProviderExecutionBudgetPolicy {
            allow_live: true,
            ..live_denied_policy
        };
        assert!(
            registry
                .validate_authorized_execution(
                    "live",
                    &live_request,
                    "live source",
                    &live_allowed_policy,
                )
                .is_ok()
        );

        // Over-budget pages, records, total_timeout_seconds, and timeout_seconds fail closed.
        let mut over_pages = request();
        over_pages.policy.max_pages = 3;
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &over_pages,
                "fixture",
                &fixture_policy
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut over_records = request();
        over_records.policy.max_records = 101;
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &over_records,
                "fixture",
                &fixture_policy
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut missing_total_timeout = request();
        missing_total_timeout.policy.total_timeout_seconds = None;
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &missing_total_timeout,
                "fixture",
                &fixture_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut zero_total_timeout = request();
        zero_total_timeout.policy.total_timeout_seconds = Some(0);
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &zero_total_timeout,
                "fixture",
                &fixture_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut over_total_timeout = request();
        over_total_timeout.policy.total_timeout_seconds = Some(6);
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &over_total_timeout,
                "fixture",
                &fixture_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));

        let mut over_op_timeout = request();
        over_op_timeout.policy.timeout_seconds = 6;
        assert!(matches!(
            registry.validate_authorized_execution(
                "empty",
                &over_op_timeout,
                "fixture",
                &fixture_policy,
            ),
            Err(ProviderError::InvalidRequest(_))
        ));
    }

    #[tokio::test]
    async fn retry_after_exceeding_total_timeout_fails_immediately() {
        let mut registry = ProviderRegistry::new();
        assert!(registry.register(Arc::new(RetryableProvider)).is_ok());
        let mut bounded = request();
        bounded.policy.timeout_seconds = 1;
        bounded.policy.max_retries = 1;
        bounded.policy.retry_max_delay_ms = Some(5_000);
        bounded.policy.total_timeout_seconds = Some(1);
        let started = std::time::Instant::now();
        let result = registry.execute("empty", bounded, "fixture").await;
        assert!(started.elapsed() < Duration::from_millis(500));
        assert!(matches!(
            result,
            Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: 1
            })
        ));
    }
}
