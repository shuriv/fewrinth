//! Watch a user's download folder for files that match expected hashes.
//!
//! Some sources (notably CurseForge with third-party downloads disabled) cannot
//! be fetched by the launcher. In that case the user downloads the files in a
//! browser, and this watcher promotes them into the CAS once they appear.
//!
//! Matching is cheap by design: the file extension is checked, then its size is
//! compared against the expected sizes, and only fully stabilised, size-matching
//! files are hashed. Files that do not match are never written to the CAS.
use crate::cas::{CasHash, CasStore, ExpectedDigests, Sha1Hash};
use crate::manifest::ManifestFile;
use notify::{RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tokio::fs;
use tokio_util::sync::CancellationToken;

/// Extensions the watcher is willing to consider.
const ACCEPTED_EXTENSIONS: &[&str] = &["jar", "zip"];

/// What the watcher is looking for.
#[derive(Debug, Clone)]
pub struct WatchRequest {
    /// Expected SHA-512, if known.
    pub sha512: Option<CasHash>,
    /// Expected SHA-1, if known.
    pub sha1: Option<Sha1Hash>,
    /// Expected size in bytes, if known.
    pub file_size: Option<u64>,
}

impl WatchRequest {
    /// Builds a request from a manifest entry.
    pub fn from_manifest_file(file: &ManifestFile) -> crate::Result<Self> {
        let sha512 = file
            .sha512
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let sha1 = file
            .sha1
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        Ok(Self {
            sha512: sha512.map(CasHash::from_hex).transpose()?,
            sha1: sha1.map(Sha1Hash::from_hex).transpose()?,
            file_size: (file.file_size > 0).then_some(file.file_size),
        })
    }

    /// True if the request carries a hash to match against.
    fn is_matchable(&self) -> bool {
        self.sha512.is_some() || self.sha1.is_some()
    }
}

/// A matched download that has been copied into the CAS.
#[derive(Debug, Clone)]
pub struct FoundDownload {
    /// The CAS hash the file was stored under.
    pub hash: CasHash,
    /// The original path in the user's download folder.
    pub path: PathBuf,
}

/// A match mapped back to the request that it satisfied.
#[derive(Debug, Clone)]
pub struct MatchedDownload {
    /// Index into the request slice passed to [`DownloadsWatcher::wait_for_all`].
    pub request_index: usize,
    /// The matched download.
    pub found: FoundDownload,
}

/// Watches one or more download folders for matching files.
#[derive(Debug, Clone)]
pub struct DownloadsWatcher {
    /// Folders to watch (non-recursively).
    pub dirs: Vec<PathBuf>,
    /// Total time to wait for a single request before giving up.
    pub overall_timeout: Duration,
    /// How long a file's size and mtime must be unchanged before hashing it.
    pub stable_for: Duration,
}

impl Default for DownloadsWatcher {
    fn default() -> Self {
        Self {
            dirs: downloads_dirs(),
            overall_timeout: Duration::from_secs(15 * 60),
            stable_for: Duration::from_millis(400),
        }
    }
}

impl DownloadsWatcher {
    /// Watches for a single matching file, copies it into the CAS, and returns it.
    ///
    /// Returns `Ok(None)` on timeout or cancel.
    pub async fn wait_for(
        &self,
        store: &CasStore,
        request: &WatchRequest,
        cancel: Option<&CancellationToken>,
    ) -> crate::Result<Option<FoundDownload>> {
        let matches = self
            .wait_for_all(
                store,
                std::slice::from_ref(request),
                self.overall_timeout,
                cancel,
            )
            .await?;

        Ok(matches.into_iter().next().map(|matched| matched.found))
    }

    /// Watches for any of several matching files, copying each into the CAS.
    ///
    /// Returns as soon as every request has been satisfied, or when the timeout
    /// elapses (returning whatever was matched so far). The timeout restarts
    /// every time a file is matched, so a user downloading several files is not
    /// cut off in the middle of a batch.
    pub async fn wait_for_all(
        &self,
        store: &CasStore,
        requests: &[WatchRequest],
        timeout: Duration,
        cancel: Option<&CancellationToken>,
    ) -> crate::Result<Vec<MatchedDownload>> {
        self.wait_for_all_with_progress(
            store,
            requests,
            timeout,
            cancel,
            |_| {},
        )
        .await
    }

    /// Same as [`wait_for_all`], invoking `on_match` immediately whenever a
    /// downloaded file matches a pending request.
    pub async fn wait_for_all_with_progress(
        &self,
        store: &CasStore,
        requests: &[WatchRequest],
        timeout: Duration,
        cancel: Option<&CancellationToken>,
        mut on_match: impl FnMut(&MatchedDownload),
    ) -> crate::Result<Vec<MatchedDownload>> {
        let mut remaining: Vec<usize> = requests
            .iter()
            .enumerate()
            .filter(|(_, request)| request.is_matchable())
            .map(|(index, _)| index)
            .collect();
        let mut matched: Vec<MatchedDownload> = Vec::new();

        if remaining.is_empty() {
            return Ok(matched);
        }

        // Subscribe before scanning: closes the race with a file that lands
        // between the scan and the subscription.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<PathBuf>();
        let mut watchers = Vec::new();

        for dir in &self.dirs {
            if !dir.is_dir() {
                continue;
            }

            let sender = tx.clone();
            let mut watcher = notify::recommended_watcher(
                move |result: Result<notify::Event, notify::Error>| {
                    if let Ok(event) = result {
                        for path in event.paths {
                            let _ = sender.send(path);
                        }
                    }
                },
            )
            .map_err(crate::ErrorKind::NotifyError)?;

            watcher
                .watch(dir, RecursiveMode::NonRecursive)
                .map_err(crate::ErrorKind::NotifyError)?;

            watchers.push(watcher);
        }

        drop(tx);
        let _watchers = watchers;

        let mut rejected_cache: HashMap<PathBuf, (u64, Option<SystemTime>)> =
            HashMap::new();

        // A file may already be present.
        for dir in &self.dirs {
            self.scan_dir(
                store,
                dir,
                requests,
                &mut remaining,
                &mut matched,
                &mut rejected_cache,
                &mut on_match,
            )
            .await;
        }

        if remaining.is_empty() {
            return Ok(matched);
        }

        let mut deadline = tokio::time::Instant::now() + timeout;
        let mut rescan = tokio::time::interval(
            self.stable_for.max(Duration::from_millis(50)),
        );
        rescan.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        enum Wake {
            Event(Option<PathBuf>),
            Rescan,
            Stop,
        }

        loop {
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return Ok(matched);
            }
            let remaining_time = deadline - now;

            let wake = tokio::select! {
                maybe = rx.recv() => Wake::Event(maybe),
                _ = rescan.tick() => Wake::Rescan,
                () = tokio::time::sleep(remaining_time) => Wake::Stop,
                () = wait_cancelled(cancel) => Wake::Stop,
            };

            let matched_before = matched.len();

            match wake {
                Wake::Event(Some(path)) => {
                    self.try_path(
                        store,
                        &path,
                        requests,
                        &mut remaining,
                        &mut matched,
                        &mut rejected_cache,
                        &mut on_match,
                    )
                    .await;
                }
                Wake::Event(None) => return Ok(matched),
                Wake::Rescan => {
                    for dir in &self.dirs {
                        self.scan_dir(
                            store,
                            dir,
                            requests,
                            &mut remaining,
                            &mut matched,
                            &mut rejected_cache,
                            &mut on_match,
                        )
                        .await;
                    }
                }
                Wake::Stop => return Ok(matched),
            }

            if matched.len() > matched_before {
                // Reset the timeout only when a new download matches.
                deadline = tokio::time::Instant::now() + timeout;
            }

            if remaining.is_empty() {
                return Ok(matched);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn scan_dir(
        &self,
        store: &CasStore,
        dir: &Path,
        requests: &[WatchRequest],
        remaining: &mut Vec<usize>,
        matched: &mut Vec<MatchedDownload>,
        rejected_cache: &mut HashMap<PathBuf, (u64, Option<SystemTime>)>,
        on_match: &mut impl FnMut(&MatchedDownload),
    ) {
        let Ok(mut entries) = fs::read_dir(dir).await else {
            return;
        };

        while let Ok(Some(entry)) = entries.next_entry().await {
            if remaining.is_empty() {
                return;
            }
            self.try_path(
                store,
                &entry.path(),
                requests,
                remaining,
                matched,
                rejected_cache,
                on_match,
            )
            .await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_path(
        &self,
        store: &CasStore,
        path: &Path,
        requests: &[WatchRequest],
        remaining: &mut Vec<usize>,
        matched: &mut Vec<MatchedDownload>,
        rejected_cache: &mut HashMap<PathBuf, (u64, Option<SystemTime>)>,
        on_match: &mut impl FnMut(&MatchedDownload),
    ) {
        if remaining.is_empty() {
            return;
        }

        // Try each still-pending request against this file.
        let pending: Vec<WatchRequest> = remaining
            .iter()
            .map(|index| requests[*index].clone())
            .collect();

        if let Some((position, found)) = match_candidate(
            store,
            path,
            &pending,
            self.stable_for,
            rejected_cache,
        )
        .await
        {
            let request_index = remaining.remove(position);
            let item = MatchedDownload {
                request_index,
                found,
            };
            on_match(&item);
            matched.push(item);
        }
    }
}

async fn wait_cancelled(cancel: Option<&CancellationToken>) {
    match cancel {
        Some(token) => token.cancelled().await,
        None => std::future::pending::<()>().await,
    }
}

/// Checks a single path against the pending requests, ingesting the first match.
async fn match_candidate(
    store: &CasStore,
    path: &Path,
    requests: &[WatchRequest],
    stable_for: Duration,
    rejected_cache: &mut HashMap<PathBuf, (u64, Option<SystemTime>)>,
) -> Option<(usize, FoundDownload)> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !ACCEPTED_EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }

    let meta = fs::metadata(path).await.ok()?;
    if !meta.is_file() {
        return None;
    }

    let fingerprint = (meta.len(), meta.modified().ok());
    if rejected_cache.get(path) == Some(&fingerprint) {
        return None;
    }

    // Cheap pre-filter: keep only requests whose size matches (or is unknown).
    let candidates: Vec<usize> = requests
        .iter()
        .enumerate()
        .filter(|(_, request)| {
            request.file_size.is_none_or(|size| size == meta.len())
        })
        .map(|(index, _)| index)
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // The file must have stopped growing, or we may hash a partial download.
    if !is_stable(path, stable_for).await {
        return None;
    }

    for index in candidates {
        let request = &requests[index];
        let expected = ExpectedDigests {
            sha512: request.sha512.as_ref(),
            sha1: request.sha1.as_ref(),
            file_size: request.file_size,
        };

        // `insert_file` verifies before storing, so a non-matching file is never
        // added to the CAS.
        if let Ok(result) = store.insert_file(path, expected).await {
            return Some((
                index,
                FoundDownload {
                    hash: result.hash,
                    path: path.to_path_buf(),
                },
            ));
        }
    }

    if let Ok(post_meta) = fs::metadata(path).await {
        rejected_cache.insert(
            path.to_path_buf(),
            (post_meta.len(), post_meta.modified().ok()),
        );
    }

    None
}

/// True if the file's size and mtime are unchanged over `stable_for`.
async fn is_stable(path: &Path, stable_for: Duration) -> bool {
    let Ok(first) = fs::metadata(path).await else {
        return false;
    };
    let length = first.len();
    let modified = first.modified().ok();

    tokio::time::sleep(stable_for).await;

    let Ok(second) = fs::metadata(path).await else {
        return false;
    };

    second.len() == length && second.modified().ok() == modified
}

/// Candidate download folders, de-duplicated.
fn downloads_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(dir) = dirs::download_dir() {
        dirs.push(dir);
    }

    if let Some(home) = dirs::home_dir() {
        let fallback = home.join("Downloads");
        if !dirs.contains(&fallback) {
            dirs.push(fallback);
        }
    }

    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::hash_bytes;

    fn request(payload: &[u8]) -> WatchRequest {
        WatchRequest {
            sha512: Some(hash_bytes(payload)),
            sha1: None,
            file_size: Some(payload.len() as u64),
        }
    }

    #[tokio::test]
    async fn finds_pre_existing_matching_file() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let payload = b"downloaded mod content";
        let expected = hash_bytes(payload);
        let file_path = downloads.path().join("some-mod-1.0.jar");
        fs::write(&file_path, payload).await.unwrap();

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_secs(5),
            stable_for: Duration::from_millis(5),
        };

        let found = watcher
            .wait_for(&store, &request(payload), None)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(found.hash, expected);
        assert!(store.contains(&expected).await);
        // The original download is left untouched.
        assert!(file_path.exists());
    }

    #[tokio::test]
    async fn ignores_wrong_size_and_temp_extensions() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let payload = b"expected content";
        let expected = hash_bytes(payload);

        fs::write(downloads.path().join("wrong-size.jar"), b"tiny")
            .await
            .unwrap();
        fs::write(downloads.path().join("partial.jar.crdownload"), payload)
            .await
            .unwrap();

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_millis(200),
            stable_for: Duration::from_millis(5),
        };

        let found = watcher
            .wait_for(&store, &request(payload), None)
            .await
            .unwrap();
        assert!(found.is_none());
        assert!(!store.contains(&expected).await);
    }

    #[tokio::test]
    async fn picks_up_a_new_file() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let payload = b"late arriving mod";

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_secs(10),
            stable_for: Duration::from_millis(10),
        };

        let dir = downloads.path().to_path_buf();
        let writer = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            fs::write(dir.join("late.jar"), payload).await.unwrap();
        });

        let found = watcher
            .wait_for(&store, &request(payload), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.hash, hash_bytes(payload));
        writer.await.unwrap();
    }

    #[tokio::test]
    async fn wait_for_all_matches_multiple_in_any_order() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let first = b"first mod payload";
        let second = b"second mod payload";

        // Both already present, in the reverse order of the requests.
        fs::write(downloads.path().join("b.jar"), second)
            .await
            .unwrap();
        fs::write(downloads.path().join("a.jar"), first)
            .await
            .unwrap();

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_secs(5),
            stable_for: Duration::from_millis(5),
        };

        let requests = vec![request(first), request(second)];
        let matched = watcher
            .wait_for_all(&store, &requests, Duration::from_secs(5), None)
            .await
            .unwrap();

        assert_eq!(matched.len(), 2);
        let mut indices: Vec<usize> =
            matched.iter().map(|m| m.request_index).collect();
        indices.sort();
        assert_eq!(indices, vec![0, 1]);
        assert!(store.contains(&hash_bytes(first)).await);
        assert!(store.contains(&hash_bytes(second)).await);
    }

    #[tokio::test]
    async fn cancellation_stops_waiting() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_secs(30),
            stable_for: Duration::from_millis(10),
        };
        let request = WatchRequest {
            sha512: Some(hash_bytes(b"never appears")),
            sha1: None,
            file_size: None,
        };

        let token = CancellationToken::new();
        let clone = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            clone.cancel();
        });

        let found = watcher
            .wait_for(&store, &request, Some(&token))
            .await
            .unwrap();
        assert!(found.is_none());
    }
}
