//! Immutable, restart-readable page cache for a trusted local review store.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use evidence_search_core::{CachedProviderPage, PageCache, ProviderError};

use super::{FileReviewStore, TemporaryFile, sync_directory};

const MAXIMUM_CACHE_BYTES: u64 = 64 * 1024 * 1024;

/// A derived, local page cache. It never changes canonical review state.
///
/// The registry derives keys from the exact request and trusted authority
/// namespace. Entries are immutable; interrupted publication cannot expose a
/// partial JSON file. This detects corruption, not malicious storage forgery.
/// Directory durability remains platform-specific.
#[derive(Debug, Clone)]
pub struct FilePageCache {
    directory: PathBuf,
}

impl FilePageCache {
    /// Select a cache directory without creating files or granting authority.
    #[must_use]
    pub fn new(store: &FileReviewStore) -> Self {
        Self {
            directory: store.root().join("provider-page-cache"),
        }
    }

    fn path(&self, key: &str) -> Result<PathBuf, ProviderError> {
        if key.len() != 64
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err(cache_error("invalid provider page cache key"));
        }
        Ok(self.directory.join(format!("{key}.json")))
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use searchright_contracts::{PROVIDER_PAGE_SCHEMA_VERSION, ProviderPage};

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
            diagnostics: std::collections::BTreeMap::new(),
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
}
