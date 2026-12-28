//! Immutable, restart-readable page cache for a trusted local review store.

use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use evidence_search_core::{CachedProviderPage, PageCache, ProviderError, RecoveryReservation};
use searchright_contracts::ExecutionPolicy;
use serde::{Deserialize, Serialize};

use super::{FileReviewStore, TemporaryFile, sync_directory};

const MAXIMUM_CACHE_BYTES: u64 = 64 * 1024 * 1024;
const MAXIMUM_RECOVERY_BYTES: u64 = 1024 * 1024;
const RECOVERY_SCHEMA_VERSION: u32 = 1;
/// Schema version for persisted provider pagination checkpoints.
pub const PAGINATION_CHECKPOINT_SCHEMA_VERSION: u32 = 1;

/// Resumable provider pagination state persisted atomically under the local review store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaginationCheckpoint {
    /// Schema version matching [`PAGINATION_CHECKPOINT_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Stable run identifier owning this pagination sequence.
    pub run_id: String,
    /// Provider identifier whose pagination state is recorded.
    pub provider_id: String,
    /// Lowercase 64-character hex digest binding the active execution policy.
    pub policy_digest: String,
    /// Opaque provider cursor for the next page, or `None` when pagination is complete.
    pub next_cursor: Option<String>,
    /// Number of completed pages recorded in this checkpoint.
    pub completed_pages: u32,
    /// Unique, non-blank record identifiers already emitted across completed pages.
    pub emitted_record_ids: Vec<String>,
    /// Total count of emitted records, matching `emitted_record_ids.len()`.
    pub cumulative_records: u64,
    /// Unix timestamp in nanoseconds when this checkpoint was recorded.
    pub updated_unix_ns: u64,
}

impl PaginationCheckpoint {
    /// Return `true` when `record_id` has already been emitted in this checkpoint.
    #[must_use]
    pub fn contains_emitted_id(&self, record_id: &str) -> bool {
        self.emitted_record_ids.iter().any(|id| id == record_id)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredPaginationCheckpoint {
    checkpoint: PaginationCheckpoint,
    digest: String,
}

/// A derived, local page cache. It never changes canonical review state.
///
/// The registry derives keys from the exact request and trusted authority
/// namespace. Entries are immutable; interrupted publication cannot expose a
/// partial JSON file. This detects corruption, not malicious storage forgery.
/// Writable fixture/replay runs also retain bounded admission checkpoints under
/// the existing review-store writer lock. An interrupted admission is consumed,
/// and total deadlines include downtime. Wall-clock rollback observed against a
/// checkpoint fails closed; a trusted local clock and storage remain necessary.
/// Directory durability remains platform-specific. This is not device-crash
/// qualification, and abandoned writer locks require the existing verified
/// recovery procedure.
#[derive(Debug, Clone)]
pub struct FilePageCache {
    directory: PathBuf,
    store: FileReviewStore,
}

impl FilePageCache {
    /// Select a cache directory without creating files or granting authority.
    #[must_use]
    pub fn new(store: &FileReviewStore) -> Self {
        Self {
            directory: store.root().join("provider-page-cache"),
            store: store.clone(),
        }
    }

    fn path(&self, key: &str) -> Result<PathBuf, ProviderError> {
        validate_key(key)?;
        Ok(self.directory.join(format!("{key}.json")))
    }

    fn recovery_path(&self, key: &str) -> Result<PathBuf, ProviderError> {
        validate_key(key)?;
        Ok(self
            .store
            .root()
            .join("provider-execution-progress")
            .join(format!("{key}.json")))
    }

    fn pagination_checkpoint_path(
        &self,
        run_id: &str,
        provider_id: &str,
    ) -> Result<PathBuf, ProviderError> {
        validate_nonblank(run_id, "provider pagination checkpoint run_id is blank")?;
        validate_nonblank(
            provider_id,
            "provider pagination checkpoint provider_id is blank",
        )?;
        let key = blake3::hash(format!("{run_id}\n{provider_id}").as_bytes()).to_hex();
        Ok(self
            .store
            .root()
            .join("provider-pagination-checkpoints")
            .join(format!("{key}.json")))
    }

    /// Validate and atomically persist a provider pagination checkpoint under the store writer lock.
    pub fn save_pagination_checkpoint(
        &self,
        checkpoint: &PaginationCheckpoint,
    ) -> Result<(), ProviderError> {
        validate_pagination_checkpoint(checkpoint)?;
        let target =
            self.pagination_checkpoint_path(&checkpoint.run_id, &checkpoint.provider_id)?;
        let _lock = self
            .store
            .acquire_write_lock("pagination-checkpoint")
            .map_err(|_| {
                cache_error("cannot acquire provider pagination checkpoint writer lock")
            })?;
        let payload = serde_json::to_vec(checkpoint)?;
        let bytes = serde_json::to_vec(&StoredPaginationCheckpoint {
            checkpoint: checkpoint.clone(),
            digest: blake3::hash(&payload).to_hex().to_string(),
        })?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_RECOVERY_BYTES {
            return Err(cache_error(
                "provider pagination checkpoint exceeds size limit",
            ));
        }
        let directory = target
            .parent()
            .ok_or_else(|| cache_error("invalid provider pagination checkpoint directory"))?;
        fs::create_dir_all(directory)
            .map_err(|_| cache_error("cannot create provider pagination checkpoint directory"))?;
        sync_directory(directory.parent())
            .map_err(|_| cache_error("cannot sync provider pagination checkpoint parent"))?;
        let mut temporary = TemporaryFile {
            path: directory.join(format!(".{}.tmp", uuid::Uuid::now_v7())),
            committed: false,
        };
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary.path)
                .map_err(|_| {
                    cache_error("cannot create provider pagination checkpoint temporary file")
                })?;
            file.write_all(&bytes)
                .and_then(|()| file.sync_all())
                .map_err(|_| cache_error("cannot sync provider pagination checkpoint"))?;
        }
        fs::rename(&temporary.path, &target)
            .map_err(|_| cache_error("cannot replace provider pagination checkpoint"))?;
        sync_directory(Some(directory))
            .map_err(|_| cache_error("cannot sync provider pagination checkpoint directory"))?;
        temporary.committed = true;
        Ok(())
    }

    /// Load and verify a persisted provider pagination checkpoint, failing closed on tamper or drift.
    pub fn load_pagination_checkpoint(
        &self,
        run_id: &str,
        provider_id: &str,
        expected_policy_digest: &str,
    ) -> Result<Option<PaginationCheckpoint>, ProviderError> {
        let target = self.pagination_checkpoint_path(run_id, provider_id)?;
        validate_key(expected_policy_digest)?;
        let file = match File::open(&target) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(cache_error("cannot open provider pagination checkpoint")),
        };
        let mut bytes = Vec::new();
        file.take(MAXIMUM_RECOVERY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| cache_error("cannot read provider pagination checkpoint"))?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_RECOVERY_BYTES {
            return Err(cache_error(
                "provider pagination checkpoint exceeds size limit",
            ));
        }
        let stored: StoredPaginationCheckpoint = serde_json::from_slice(&bytes)
            .map_err(|_| cache_error("invalid provider pagination checkpoint JSON"))?;
        if blake3::hash(&serde_json::to_vec(&stored.checkpoint)?)
            .to_hex()
            .as_str()
            != stored.digest
        {
            return Err(cache_error(
                "provider pagination checkpoint failed its digest check",
            ));
        }
        validate_pagination_checkpoint(&stored.checkpoint)?;
        if stored.checkpoint.run_id != run_id
            || stored.checkpoint.provider_id != provider_id
            || stored.checkpoint.policy_digest != expected_policy_digest
        {
            return Err(cache_error(
                "provider pagination checkpoint binding is invalid",
            ));
        }
        Ok(Some(stored.checkpoint))
    }

    fn update_recovery(
        &self,
        key: &str,
        policy: &ExecutionPolicy,
        reservation: Option<(&str, RecoveryReservation)>,
    ) -> Result<(Duration, u32), ProviderError> {
        let target = self.recovery_path(key)?;
        let _lock = self
            .store
            .acquire_write_lock("provider-recovery")
            .map_err(|_| cache_error("cannot acquire provider recovery writer lock"))?;
        let now = unix_nanos()?;
        let policy_digest = blake3::hash(&serde_json::to_vec(policy)?)
            .to_hex()
            .to_string();
        let mut progress = match read_progress(&target)? {
            Some(progress) => progress,
            None if reservation.is_none() => RecoveryProgress {
                schema_version: RECOVERY_SCHEMA_VERSION,
                execution_key: key.to_owned(),
                policy_digest: policy_digest.clone(),
                started_unix_ns: now,
                observed_unix_ns: now,
                pages: BTreeMap::new(),
            },
            None => return Err(cache_error("provider recovery checkpoint is missing")),
        };
        progress.validate(key, &policy_digest, policy, now)?;
        let previous = if let Some((page_key, kind)) = reservation {
            validate_key(page_key)?;
            if !progress.pages.contains_key(page_key) {
                if kind == RecoveryReservation::Subrequest {
                    return Err(cache_error(
                        "provider subrequest has no reserved page attempt",
                    ));
                }
                if u64::try_from(progress.pages.len()).unwrap_or(u64::MAX)
                    >= u64::from(policy.max_pages)
                {
                    return Err(ProviderError::BudgetExceeded {
                        kind: "max_pages",
                        limit: u64::from(policy.max_pages),
                    });
                }
            }
            let page = progress.pages.entry(page_key.to_owned()).or_default();
            let (count, budget) = match kind {
                RecoveryReservation::PageAttempt => (&mut page.attempts, "page_attempts"),
                RecoveryReservation::Subrequest if page.attempts > 0 => {
                    (&mut page.subrequests, "subrequests_per_page")
                }
                RecoveryReservation::Subrequest => {
                    return Err(cache_error(
                        "provider subrequest has no reserved page attempt",
                    ));
                }
            };
            if *count >= kind.limit(policy) {
                return Err(ProviderError::BudgetExceeded {
                    kind: budget,
                    limit: u64::from(kind.limit(policy)),
                });
            }
            let previous = *count;
            *count += 1;
            previous
        } else {
            0
        };
        progress.observed_unix_ns = now;
        write_progress(&target, &progress)?;
        // Include metadata I/O in elapsed time, and recheck rollback/expiry
        // before the caller is allowed to construct an adapter operation.
        let elapsed = progress.elapsed(policy, unix_nanos()?)?;
        Ok((elapsed, previous))
    }
}

fn validate_nonblank(value: &str, message: &str) -> Result<(), ProviderError> {
    if value.trim().is_empty() {
        return Err(cache_error(message));
    }
    Ok(())
}

fn validate_pagination_checkpoint(checkpoint: &PaginationCheckpoint) -> Result<(), ProviderError> {
    if checkpoint.schema_version != PAGINATION_CHECKPOINT_SCHEMA_VERSION {
        return Err(cache_error(
            "provider pagination checkpoint schema version is invalid",
        ));
    }
    validate_nonblank(
        &checkpoint.run_id,
        "provider pagination checkpoint run_id is blank",
    )?;
    validate_nonblank(
        &checkpoint.provider_id,
        "provider pagination checkpoint provider_id is blank",
    )?;
    validate_key(&checkpoint.policy_digest)?;
    if Some(checkpoint.cumulative_records)
        != u64::try_from(checkpoint.emitted_record_ids.len()).ok()
    {
        return Err(cache_error(
            "provider pagination checkpoint cumulative_records count is invalid",
        ));
    }
    let mut seen = HashSet::with_capacity(checkpoint.emitted_record_ids.len());
    for record_id in &checkpoint.emitted_record_ids {
        if record_id.trim().is_empty() {
            return Err(cache_error(
                "provider pagination checkpoint emitted_record_ids contains a blank ID",
            ));
        }
        if !seen.insert(record_id.as_str()) {
            return Err(cache_error(
                "provider pagination checkpoint emitted_record_ids contains a duplicate ID",
            ));
        }
    }
    Ok(())
}

fn validate_key(key: &str) -> Result<(), ProviderError> {
    if key.len() != 64
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(cache_error("invalid provider cache or recovery key"));
    }
    Ok(())
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageProgress {
    attempts: u32,
    subrequests: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryProgress {
    schema_version: u32,
    execution_key: String,
    policy_digest: String,
    started_unix_ns: u64,
    observed_unix_ns: u64,
    pages: BTreeMap<String, PageProgress>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryCheckpoint {
    progress: RecoveryProgress,
    digest: String,
}

impl RecoveryProgress {
    fn validate(
        &self,
        key: &str,
        policy_digest: &str,
        policy: &ExecutionPolicy,
        now: u64,
    ) -> Result<(), ProviderError> {
        if self.schema_version != RECOVERY_SCHEMA_VERSION
            || self.execution_key != key
            || self.policy_digest != policy_digest
            || u64::try_from(self.pages.len()).unwrap_or(u64::MAX) > u64::from(policy.max_pages)
        {
            return Err(cache_error(
                "provider recovery checkpoint binding is invalid",
            ));
        }
        for (page_key, page) in &self.pages {
            validate_key(page_key)?;
            if page.attempts == 0
                || page.attempts > RecoveryReservation::PageAttempt.limit(policy)
                || page.subrequests > RecoveryReservation::Subrequest.limit(policy)
            {
                return Err(cache_error(
                    "provider recovery checkpoint counters are invalid",
                ));
            }
        }
        self.elapsed(policy, now).map(|_| ())
    }

    fn elapsed(&self, policy: &ExecutionPolicy, now: u64) -> Result<Duration, ProviderError> {
        if self.started_unix_ns > self.observed_unix_ns || now < self.observed_unix_ns {
            return Err(cache_error("provider recovery clock moved backwards"));
        }
        let elapsed = Duration::from_nanos(now - self.started_unix_ns);
        if let Some(seconds) = policy.total_timeout_seconds
            && elapsed >= Duration::from_secs(seconds)
        {
            return Err(ProviderError::BudgetExceeded {
                kind: "total_timeout_seconds",
                limit: seconds,
            });
        }
        Ok(elapsed)
    }
}

fn unix_nanos() -> Result<u64, ProviderError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| cache_error("provider recovery clock precedes Unix epoch"))?;
    u64::try_from(elapsed.as_nanos())
        .map_err(|_| cache_error("provider recovery clock exceeds supported range"))
}

fn read_progress(path: &Path) -> Result<Option<RecoveryProgress>, ProviderError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(cache_error("cannot open provider recovery checkpoint")),
    };
    let mut bytes = Vec::new();
    file.take(MAXIMUM_RECOVERY_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| cache_error("cannot read provider recovery checkpoint"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_RECOVERY_BYTES {
        return Err(cache_error(
            "provider recovery checkpoint exceeds size limit",
        ));
    }
    let checkpoint: RecoveryCheckpoint = serde_json::from_slice(&bytes)
        .map_err(|_| cache_error("invalid provider recovery checkpoint JSON"))?;
    if blake3::hash(&serde_json::to_vec(&checkpoint.progress)?)
        .to_hex()
        .as_str()
        != checkpoint.digest
    {
        return Err(cache_error(
            "provider recovery checkpoint failed its digest check",
        ));
    }
    Ok(Some(checkpoint.progress))
}

fn write_progress(path: &Path, progress: &RecoveryProgress) -> Result<(), ProviderError> {
    let payload = serde_json::to_vec(progress)?;
    let bytes = serde_json::to_vec(&serde_json::json!({
        "progress": progress,
        "digest": blake3::hash(&payload).to_hex().to_string(),
    }))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_RECOVERY_BYTES {
        return Err(cache_error(
            "provider recovery checkpoint exceeds size limit",
        ));
    }
    let directory = path
        .parent()
        .ok_or_else(|| cache_error("invalid provider recovery directory"))?;
    fs::create_dir_all(directory)
        .map_err(|_| cache_error("cannot create provider recovery directory"))?;
    sync_directory(directory.parent())
        .map_err(|_| cache_error("cannot sync provider recovery parent"))?;
    let mut temporary = TemporaryFile {
        path: directory.join(format!(".{}.tmp", uuid::Uuid::now_v7())),
        committed: false,
    };
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary.path)
            .map_err(|_| cache_error("cannot create provider recovery temporary file"))?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| cache_error("cannot sync provider recovery checkpoint"))?;
    }
    fs::rename(&temporary.path, path)
        .map_err(|_| cache_error("cannot replace provider recovery checkpoint"))?;
    sync_directory(Some(directory))
        .map_err(|_| cache_error("cannot sync provider recovery directory"))?;
    temporary.committed = true;
    Ok(())
}

fn cache_error(message: &str) -> ProviderError {
    ProviderError::Cache(message.to_owned())
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, ProviderError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(cache_error("cannot open provider page cache entry")),
    };
    let mut bytes = Vec::new();
    file.take(MAXIMUM_CACHE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| cache_error("cannot read provider page cache entry"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_CACHE_BYTES {
        return Err(cache_error("provider page cache entry exceeds size limit"));
    }
    Ok(Some(bytes))
}

fn publish_entry(directory: &Path, target: &Path, bytes: &[u8]) -> Result<(), ProviderError> {
    fs::create_dir_all(directory)
        .map_err(|_| cache_error("cannot create provider page cache directory"))?;
    sync_directory(directory.parent())
        .map_err(|_| cache_error("cannot sync provider page cache parent"))?;
    let mut temporary = TemporaryFile {
        path: directory.join(format!(".{}.tmp", uuid::Uuid::now_v7())),
        committed: false,
    };
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary.path)
            .map_err(|_| cache_error("cannot create provider page cache temporary file"))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| cache_error("cannot sync provider page cache entry"))?;
    }
    match fs::hard_link(&temporary.path, target) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if read_bytes(target)?.as_deref() != Some(bytes) {
                return Err(cache_error(
                    "conflicting immutable provider page cache entry",
                ));
            }
        }
        Err(_) => return Err(cache_error("cannot publish provider page cache entry")),
    }
    sync_directory(Some(directory))
        .map_err(|_| cache_error("cannot sync provider page cache directory"))?;
    fs::remove_file(&temporary.path)
        .map_err(|_| cache_error("cannot remove provider page cache temporary file"))?;
    temporary.committed = true;
    Ok(())
}

#[async_trait]
impl PageCache for FilePageCache {
    async fn get(&self, key: &str) -> Result<Option<CachedProviderPage>, ProviderError> {
        let target = self.path(key)?;
        let key = key.to_owned();
        tokio::task::spawn_blocking(move || {
            let Some(bytes) = read_bytes(&target)? else {
                return Ok(None);
            };
            let envelope: CachedProviderPage = serde_json::from_slice(&bytes)
                .map_err(|_| cache_error("invalid provider page cache JSON"))?;
            envelope.validate_for_key(&key)?;
            Ok(Some(envelope))
        })
        .await
        .map_err(|_| cache_error("provider page cache read task failed"))?
    }

    async fn put(&self, key: &str, page: &CachedProviderPage) -> Result<(), ProviderError> {
        let target = self.path(key)?;
        page.validate_for_key(key)?;
        let directory = self.directory.clone();
        let bytes = serde_json::to_vec(page)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAXIMUM_CACHE_BYTES {
            return Err(cache_error("provider page cache entry exceeds size limit"));
        }
        tokio::task::spawn_blocking(move || publish_entry(&directory, &target, &bytes))
            .await
            .map_err(|_| cache_error("provider page cache write task failed"))?
    }

    async fn begin_recovery(
        &self,
        execution_key: &str,
        policy: &ExecutionPolicy,
    ) -> Result<Option<Duration>, ProviderError> {
        let cache = self.clone();
        let key = execution_key.to_owned();
        let policy = policy.clone();
        tokio::task::spawn_blocking(move || {
            cache
                .update_recovery(&key, &policy, None)
                .map(|(elapsed, _)| Some(elapsed))
        })
        .await
        .map_err(|_| cache_error("provider recovery start task failed"))?
    }

    async fn reserve_recovery(
        &self,
        execution_key: &str,
        page_key: &str,
        reservation: RecoveryReservation,
        policy: &ExecutionPolicy,
    ) -> Result<u32, ProviderError> {
        let cache = self.clone();
        let execution_key = execution_key.to_owned();
        let page_key = page_key.to_owned();
        let policy = policy.clone();
        tokio::task::spawn_blocking(move || {
            cache
                .update_recovery(&execution_key, &policy, Some((&page_key, reservation)))
                .map(|(_, previous)| previous)
        })
        .await
        .map_err(|_| cache_error("provider recovery reservation task failed"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use evidence_search_core::{
        PageExecutionContext, ProviderMode, ProviderRegistry, SearchProvider,
        canonical_record_digest,
    };
    use searchright_contracts::{
        BibliographicRecord, CompiledStrategy, PROVIDER_PAGE_SCHEMA_VERSION, ProviderCapability,
        ProviderManifest, ProviderPage, ProviderSupportLevel, RecordIdentifiers, RecordKind,
        SearchDialect, SearchRequest, TranslationFidelity,
    };
    use tokio::sync::Notify;

    struct TestDirectory(PathBuf);

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _result = fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn immutable_cache_survives_reopen_and_rejects_tampering()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = TestDirectory(
            std::env::temp_dir().join(format!("searchright-page-cache-{}", uuid::Uuid::now_v7())),
        );
        let store = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&store);
        let key = "a".repeat(64);
        let page = ProviderPage {
            schema_version: PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
            records: Vec::new(),
            next_cursor: Some("next".to_owned()),
            total_available: Some(1),
            diagnostics: BTreeMap::new(),
        };
        let envelope = CachedProviderPage::from_page(key.clone(), page.clone())?;
        assert!(cache.get(&key).await?.is_none());
        assert!(cache.get("../escape").await.is_err());
        cache.put(&key, &envelope).await?;
        cache.put(&key, &envelope).await?;
        let reopened = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&reopened);
        let retained = cache.get(&key).await?.ok_or("missing cached page")?;
        assert_eq!(retained.page, page);
        assert_eq!(retained.response_digest, envelope.response_digest);
        let mut changed_page = page;
        changed_page.next_cursor = None;
        let changed = CachedProviderPage::from_page(key.clone(), changed_page)?;
        assert!(cache.put(&key, &changed).await.is_err());
        assert!(cache.get(&key).await?.is_some());
        fs::write(cache.path(&key)?, serde_json::to_vec(&changed)?)?;
        // A malicious store can replace both payload and digest, so the local
        // envelope does not authenticate an otherwise valid replacement.
        assert!(cache.get(&key).await?.is_some());
        let mut corrupt = changed;
        corrupt.page.total_available = Some(9);
        fs::write(cache.path(&key)?, serde_json::to_vec(&corrupt)?)?;
        assert!(cache.get(&key).await.is_err());
        Ok(())
    }

    fn recovery_request() -> SearchRequest {
        SearchRequest {
            review_id: "recovery-review".to_owned(),
            run_id: "recovery-run".to_owned(),
            strategy: CompiledStrategy {
                schema_version: searchright_contracts::COMPILED_STRATEGY_SCHEMA_VERSION.to_owned(),
                strategy_id: "recovery-strategy".to_owned(),
                dialect: SearchDialect::GenericBoolean,
                query: "synthetic".to_owned(),
                warnings: Vec::new(),
                fidelity: TranslationFidelity::Exact,
                review_required: false,
                loss_codes: Vec::new(),
                compilation_hash: "synthetic-hash".to_owned(),
                compiler_version: "fixture".to_owned(),
            },
            cursor: None,
            page_size: 10,
            policy: ExecutionPolicy {
                live_enabled: false,
                max_records: 10,
                max_pages: 2,
                timeout_seconds: 10,
                total_timeout_seconds: Some(60),
                max_retries: 1,
                min_interval_ms: 0,
                retry_base_delay_ms: Some(1),
                retry_max_delay_ms: Some(1),
                max_response_bytes: Some(1_000_000),
                replay_enabled: true,
                cache_write_enabled: true,
            },
        }
    }

    struct RecoveryFixture {
        calls: Arc<AtomicUsize>,
        pause_second: Option<Arc<Notify>>,
        steps: u32,
        cancel: bool,
    }

    impl RecoveryFixture {
        fn new(calls: &Arc<AtomicUsize>) -> Self {
            Self {
                calls: Arc::clone(calls),
                pause_second: None,
                steps: 1,
                cancel: false,
            }
        }
    }

    #[async_trait]
    impl SearchProvider for RecoveryFixture {
        fn manifest(&self) -> ProviderManifest {
            ProviderManifest {
                provider_id: "recovery-fixture".to_owned(),
                display_name: "Synthetic recovery fixture".to_owned(),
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
            Err(ProviderError::InvalidRequest(
                "fixture requires admission context".to_owned(),
            ))
        }

        async fn execute_page_with_context(
            &self,
            request: &SearchRequest,
            context: &mut PageExecutionContext<'_>,
        ) -> Result<ProviderPage, ProviderError> {
            for _ in 0..self.steps {
                context
                    .run_subrequest(|| async {
                        self.calls.fetch_add(1, Ordering::SeqCst);
                        if request.cursor.is_some()
                            && let Some(notify) = &self.pause_second
                        {
                            notify.notify_one();
                            std::future::pending::<()>().await;
                        }
                        Ok(())
                    })
                    .await?;
            }
            if self.cancel {
                return Err(ProviderError::Cancelled {
                    provider: "recovery-fixture".to_owned(),
                });
            }
            let id = if request.cursor.is_none() { "1" } else { "2" };
            Ok(ProviderPage {
                schema_version: PROVIDER_PAGE_SCHEMA_VERSION.to_owned(),
                records: vec![BibliographicRecord {
                    schema_version: searchright_contracts::BIBLIOGRAPHIC_RECORD_SCHEMA_VERSION
                        .to_owned(),
                    record_id: format!("recovery:{id}"),
                    source_receipt_id: "pending".to_owned(),
                    native_id: id.to_owned(),
                    kind: RecordKind::JournalArticle,
                    identifiers: RecordIdentifiers::default(),
                    title: format!("Synthetic record {id}"),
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
                next_cursor: request.cursor.is_none().then(|| "next".to_owned()),
                total_available: Some(2),
                diagnostics: BTreeMap::new(),
            })
        }
    }

    fn recovery_registry(
        store: &FileReviewStore,
        fixture: RecoveryFixture,
    ) -> Result<ProviderRegistry, ProviderError> {
        let mut registry = ProviderRegistry::new()
            .with_cache(Arc::new(FilePageCache::new(store)), "synthetic-recovery")?;
        registry.register(Arc::new(fixture))?;
        Ok(registry)
    }

    fn recovery_directory() -> TestDirectory {
        TestDirectory(
            std::env::temp_dir().join(format!("searchright-recovery-{}", uuid::Uuid::now_v7())),
        )
    }

    #[tokio::test]
    async fn aborted_attempt_reopens_only_with_remaining_retry_budget()
    -> Result<(), Box<dyn std::error::Error>> {
        for retries in [0, 1] {
            let directory = recovery_directory();
            let store = FileReviewStore::open(&directory.0)?;
            let calls = Arc::new(AtomicUsize::new(0));
            let entered = Arc::new(Notify::new());
            let mut fixture = RecoveryFixture::new(&calls);
            fixture.pause_second = Some(Arc::clone(&entered));
            let registry = recovery_registry(&store, fixture)?;
            let mut request = recovery_request();
            request.policy.max_retries = retries;
            let interrupted_request = request.clone();
            let task = tokio::spawn(async move {
                registry
                    .execute("recovery-fixture", interrupted_request, "fixture")
                    .await
            });
            tokio::time::timeout(Duration::from_secs(5), entered.notified()).await?;
            task.abort();
            assert!(task.await.is_err_and(|error| error.is_cancelled()));
            assert_eq!(calls.load(Ordering::SeqCst), 2);

            let reopened = FileReviewStore::open(&directory.0)?;
            let registry = recovery_registry(&reopened, RecoveryFixture::new(&calls))?;
            let result = registry
                .execute("recovery-fixture", request, "fixture")
                .await;
            if retries == 0 {
                assert!(matches!(
                    result,
                    Err(ProviderError::BudgetExceeded {
                        kind: "page_attempts",
                        limit: 1,
                    })
                ));
                assert_eq!(calls.load(Ordering::SeqCst), 2);
                assert_eq!(
                    fs::read_dir(store.root().join("provider-page-cache"))?.count(),
                    1
                );
            } else {
                let recovered = result?;
                assert_eq!(calls.load(Ordering::SeqCst), 3);
                assert_eq!(recovered.receipt.cache_hits, 1);
                assert_eq!(recovered.receipt.cache_writes, 1);
                assert_eq!(recovered.receipt.pages_retrieved, 2);
                assert_eq!(recovered.receipt.records_retrieved, 2);
                assert_eq!(
                    recovered
                        .records
                        .iter()
                        .map(|record| record.native_id.as_str())
                        .collect::<Vec<_>>(),
                    ["1", "2"]
                );
                assert_eq!(
                    recovered.receipt.result_digest,
                    canonical_record_digest(&recovered.records)?
                );
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn subrequest_budget_survives_reopened_attempt() -> Result<(), Box<dyn std::error::Error>>
    {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let calls = Arc::new(AtomicUsize::new(0));
        let mut request = recovery_request();
        request.policy.total_timeout_seconds = Some(120);
        request.policy.timeout_seconds = 60;
        let mut fixture = RecoveryFixture::new(&calls);
        fixture.steps = RecoveryReservation::Subrequest.limit(&request.policy);
        fixture.cancel = true;
        let registry = recovery_registry(&store, fixture)?;
        assert!(matches!(
            registry
                .execute("recovery-fixture", request.clone(), "fixture")
                .await,
            Err(ProviderError::Cancelled { .. })
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 32);
        drop(registry);
        let reopened = FileReviewStore::open(&directory.0)?;
        let registry = recovery_registry(&reopened, RecoveryFixture::new(&calls))?;
        assert!(matches!(
            registry
                .execute("recovery-fixture", request, "fixture")
                .await,
            Err(ProviderError::BudgetExceeded {
                kind: "subrequests_per_page",
                limit: 32
            })
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 32);
        Ok(())
    }

    #[tokio::test]
    async fn invalid_or_expired_progress_refuses_adapter_admission()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let calls = Arc::new(AtomicUsize::new(0));
        let mut fixture = RecoveryFixture::new(&calls);
        fixture.cancel = true;
        let registry = recovery_registry(&store, fixture)?;
        let request = recovery_request();
        assert!(matches!(
            registry
                .execute("recovery-fixture", request.clone(), "fixture")
                .await,
            Err(ProviderError::Cancelled { .. })
        ));
        let path = fs::read_dir(store.root().join("provider-execution-progress"))?
            .next()
            .ok_or("missing recovery checkpoint")??
            .path();
        let original = fs::read(&path)?;
        for case in [
            "expired",
            "rollback",
            "counter",
            "binding",
            "digest",
            "oversized",
            "json",
        ] {
            let mut checkpoint: RecoveryCheckpoint = serde_json::from_slice(&original)?;
            match case {
                "expired" => {
                    checkpoint.progress.started_unix_ns = unix_nanos()? - 61_000_000_000;
                    checkpoint.progress.observed_unix_ns = checkpoint.progress.started_unix_ns;
                    write_progress(&path, &checkpoint.progress)?;
                }
                "rollback" => {
                    checkpoint.progress.observed_unix_ns = unix_nanos()? + 60_000_000_000;
                    write_progress(&path, &checkpoint.progress)?;
                }
                "counter" => {
                    checkpoint
                        .progress
                        .pages
                        .values_mut()
                        .next()
                        .ok_or("missing page progress")?
                        .attempts = 3;
                    write_progress(&path, &checkpoint.progress)?;
                }
                "binding" => {
                    checkpoint.progress.execution_key = "f".repeat(64);
                    write_progress(&path, &checkpoint.progress)?;
                }
                "digest" => {
                    checkpoint.digest = "0".repeat(64);
                    fs::write(&path, serde_json::to_vec(&checkpoint)?)?;
                }
                "oversized" => fs::write(
                    &path,
                    vec![b' '; usize::try_from(MAXIMUM_RECOVERY_BYTES)? + 1],
                )?,
                _ => fs::write(&path, b"{partial")?,
            }
            let before = fs::read(&path)?;
            let reopened = FileReviewStore::open(&directory.0)?;
            let registry = recovery_registry(&reopened, RecoveryFixture::new(&calls))?;
            let result = registry
                .execute("recovery-fixture", request.clone(), "fixture")
                .await;
            if case == "expired" {
                assert!(matches!(
                    result,
                    Err(ProviderError::BudgetExceeded {
                        kind: "total_timeout_seconds",
                        limit: 60,
                    })
                ));
            } else {
                assert!(
                    matches!(result, Err(ProviderError::Cache(_))),
                    "{case}: {result:?}"
                );
            }
            assert_eq!(calls.load(Ordering::SeqCst), 1, "{case}");
            assert_eq!(fs::read(&path)?, before, "{case}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn read_only_replay_does_not_write_recovery_progress()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let calls = Arc::new(AtomicUsize::new(0));
        let mut request = recovery_request();
        request.policy.cache_write_enabled = false;
        let registry = recovery_registry(&store, RecoveryFixture::new(&calls))?;
        registry
            .execute("recovery-fixture", request.clone(), "fixture")
            .await?;
        assert!(!store.root().join("provider-execution-progress").exists());
        assert!(!store.root().join("provider-page-cache").exists());

        request.policy.cache_write_enabled = true;
        registry
            .execute("recovery-fixture", request.clone(), "fixture")
            .await?;
        let path = fs::read_dir(store.root().join("provider-execution-progress"))?
            .next()
            .ok_or("missing recovery checkpoint")??
            .path();
        let before = fs::read(&path)?;
        let calls_before = calls.load(Ordering::SeqCst);
        request.policy.cache_write_enabled = false;
        let reopened = FileReviewStore::open(&directory.0)?;
        let registry = recovery_registry(&reopened, RecoveryFixture::new(&calls))?;
        let result = registry
            .execute("recovery-fixture", request, "fixture")
            .await?;
        assert_eq!(result.receipt.cache_hits, 2);
        assert_eq!(result.receipt.cache_writes, 0);
        assert_eq!(calls.load(Ordering::SeqCst), calls_before);
        assert_eq!(fs::read(&path)?, before);
        assert_eq!(
            fs::read_dir(store.root().join("provider-execution-progress"))?.count(),
            1
        );
        Ok(())
    }

    fn sample_pagination_checkpoint(policy_digest: String) -> PaginationCheckpoint {
        PaginationCheckpoint {
            schema_version: PAGINATION_CHECKPOINT_SCHEMA_VERSION,
            run_id: "run-pagination-1".to_owned(),
            provider_id: "fixture-provider".to_owned(),
            policy_digest,
            next_cursor: Some("cursor-page-2".to_owned()),
            completed_pages: 1,
            emitted_record_ids: vec!["rec-1".to_owned(), "rec-2".to_owned()],
            cumulative_records: 2,
            updated_unix_ns: 1_700_000_000_000_000_000,
        }
    }

    #[test]
    fn pagination_checkpoint_survives_restart_and_prevents_duplicate_emission()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&store);
        let policy_digest = "a".repeat(64);
        assert!(
            cache
                .load_pagination_checkpoint("run-pagination-1", "fixture-provider", &policy_digest)?
                .is_none()
        );

        let initial = sample_pagination_checkpoint(policy_digest.clone());
        cache.save_pagination_checkpoint(&initial)?;

        let reopened = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&reopened);
        let loaded = cache
            .load_pagination_checkpoint("run-pagination-1", "fixture-provider", &policy_digest)?
            .ok_or("missing pagination checkpoint after restart")?;
        assert_eq!(loaded, initial);
        assert!(loaded.contains_emitted_id("rec-1"));
        assert!(loaded.contains_emitted_id("rec-2"));
        assert!(!loaded.contains_emitted_id("rec-3"));

        let incoming_page_2 = ["rec-2", "rec-3"];
        let mut updated = loaded;
        for record_id in incoming_page_2 {
            if !updated.contains_emitted_id(record_id) {
                updated.emitted_record_ids.push(record_id.to_owned());
            }
        }
        updated.next_cursor = None;
        updated.completed_pages = 2;
        updated.cumulative_records = u64::try_from(updated.emitted_record_ids.len())?;
        updated.updated_unix_ns = 1_700_000_001_000_000_000;
        cache.save_pagination_checkpoint(&updated)?;

        let reopened = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&reopened);
        let reloaded = cache
            .load_pagination_checkpoint("run-pagination-1", "fixture-provider", &policy_digest)?
            .ok_or("missing updated pagination checkpoint")?;
        assert_eq!(reloaded, updated);
        assert_eq!(reloaded.emitted_record_ids, vec!["rec-1", "rec-2", "rec-3"]);
        assert_eq!(reloaded.cumulative_records, 3);
        assert!(reloaded.contains_emitted_id("rec-3"));
        Ok(())
    }

    #[test]
    fn pagination_checkpoint_rejects_tampering_and_policy_drift()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&store);
        let policy_digest = "b".repeat(64);
        let checkpoint = sample_pagination_checkpoint(policy_digest.clone());
        cache.save_pagination_checkpoint(&checkpoint)?;

        let drifted_policy = "c".repeat(64);
        assert!(matches!(
            cache.load_pagination_checkpoint(
                &checkpoint.run_id,
                &checkpoint.provider_id,
                &drifted_policy,
            ),
            Err(ProviderError::Cache(_))
        ));

        let path = cache.pagination_checkpoint_path(&checkpoint.run_id, &checkpoint.provider_id)?;
        let original = fs::read(&path)?;

        let mut digest_tampered: StoredPaginationCheckpoint = serde_json::from_slice(&original)?;
        digest_tampered.checkpoint.completed_pages = 99;
        fs::write(&path, serde_json::to_vec(&digest_tampered)?)?;
        assert!(matches!(
            cache.load_pagination_checkpoint(
                &checkpoint.run_id,
                &checkpoint.provider_id,
                &policy_digest,
            ),
            Err(ProviderError::Cache(_))
        ));

        let mut swapped_run = checkpoint.clone();
        swapped_run.run_id = "other-run".to_owned();
        let swapped_bytes = serde_json::to_vec(&StoredPaginationCheckpoint {
            digest: blake3::hash(&serde_json::to_vec(&swapped_run)?)
                .to_hex()
                .to_string(),
            checkpoint: swapped_run,
        })?;
        fs::write(&path, swapped_bytes)?;
        assert!(matches!(
            cache.load_pagination_checkpoint(
                &checkpoint.run_id,
                &checkpoint.provider_id,
                &policy_digest,
            ),
            Err(ProviderError::Cache(_))
        ));

        let mut bad_schema = checkpoint.clone();
        bad_schema.schema_version = PAGINATION_CHECKPOINT_SCHEMA_VERSION + 1;
        assert!(matches!(
            cache.save_pagination_checkpoint(&bad_schema),
            Err(ProviderError::Cache(_))
        ));

        let mut bad_count = checkpoint.clone();
        bad_count.cumulative_records = 99;
        assert!(matches!(
            cache.save_pagination_checkpoint(&bad_count),
            Err(ProviderError::Cache(_))
        ));

        let mut blank_id = checkpoint;
        blank_id.emitted_record_ids.push("   ".to_owned());
        blank_id.cumulative_records = 3;
        assert!(matches!(
            cache.save_pagination_checkpoint(&blank_id),
            Err(ProviderError::Cache(_))
        ));

        fs::write(&path, b"{corrupt")?;
        assert!(matches!(
            cache.load_pagination_checkpoint(
                "run-pagination-1",
                "fixture-provider",
                &policy_digest
            ),
            Err(ProviderError::Cache(_))
        ));

        fs::write(
            &path,
            vec![b' '; usize::try_from(MAXIMUM_RECOVERY_BYTES)? + 1],
        )?;
        assert!(matches!(
            cache.load_pagination_checkpoint(
                "run-pagination-1",
                "fixture-provider",
                &policy_digest
            ),
            Err(ProviderError::Cache(_))
        ));

        Ok(())
    }

    #[test]
    fn pagination_checkpoint_rejects_duplicate_emitted_record_ids()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = recovery_directory();
        let store = FileReviewStore::open(&directory.0)?;
        let cache = FilePageCache::new(&store);
        let policy_digest = "d".repeat(64);
        let mut checkpoint = sample_pagination_checkpoint(policy_digest.clone());
        checkpoint.emitted_record_ids = vec!["rec-1".to_owned(), "rec-1".to_owned()];
        checkpoint.cumulative_records = 2;

        assert!(matches!(
            cache.save_pagination_checkpoint(&checkpoint),
            Err(ProviderError::Cache(_))
        ));

        let path = cache.pagination_checkpoint_path(&checkpoint.run_id, &checkpoint.provider_id)?;
        let parent = path.parent().ok_or("missing checkpoint parent")?;
        fs::create_dir_all(parent)?;
        let payload = serde_json::to_vec(&checkpoint)?;
        let tampered_bytes = serde_json::to_vec(&StoredPaginationCheckpoint {
            checkpoint: checkpoint.clone(),
            digest: blake3::hash(&payload).to_hex().to_string(),
        })?;
        fs::write(&path, tampered_bytes)?;

        assert!(matches!(
            cache.load_pagination_checkpoint(
                &checkpoint.run_id,
                &checkpoint.provider_id,
                &policy_digest,
            ),
            Err(ProviderError::Cache(_))
        ));
        Ok(())
    }
}
