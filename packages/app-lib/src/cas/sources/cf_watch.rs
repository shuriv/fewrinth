//! Watch a user's download folder for a file that matches an expected hash.
//!
//! Some sources (notably CurseForge with third-party downloads disabled) cannot
//! be fetched by the launcher. In that case the user downloads the file in a
//! browser, and this watcher promotes it into the CAS once it appears.
//!
//! Matching is cheap by design: the file extension is checked, then its size is
//! compared against the expected size, and only fully stabilised, size-matching
//! files are hashed. Files that do not match are never written to the CAS.
use crate::cas::{CasHash, CasStore, ExpectedDigests, Sha1Hash};
use crate::manifest::ManifestFile;
use notify::{RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::time::Duration;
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
    ///
    /// Returns `Ok` even when only one hash is available; [`DownloadsWatcher::wait_for`]
    /// refuses to run with no hash at all.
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
}

/// A matched download that has been copied into the CAS.
#[derive(Debug, Clone)]
pub struct FoundDownload {
    /// The CAS hash the file was stored under.
    pub hash: CasHash,
    /// The original path in the user's download folder.
    pub path: PathBuf,
}

/// Watches one or more download folders for a matching file.
#[derive(Debug, Clone)]
pub struct DownloadsWatcher {
    /// Folders to watch (non-recursively).
    pub dirs: Vec<PathBuf>,
    /// Total time to wait before giving up.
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
    /// Watches `dirs` for a matching file, copies it into the CAS, and returns it.
    ///
    /// Subscribes to filesystem events *before* scanning so an existing or
    /// racing file cannot be missed. Returns `Ok(None)` on timeout or cancel.
    pub async fn wait_for(
        &self,
        store: &CasStore,
        request: &WatchRequest,
        cancel: Option<&CancellationToken>,
    ) -> crate::Result<Option<FoundDownload>> {
        if request.sha512.is_none() && request.sha1.is_none() {
            return Ok(None);
        }

        // Subscribe first, then scan: closes the race with a file that lands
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

        // Only the watchers keep a sender now.
        drop(tx);
        // Keep the watchers alive for the whole call.
        let _watchers = watchers;

        // A file may already be present.
        for dir in &self.dirs {
            if let Some(found) =
                scan_dir(store, dir, request, self.stable_for).await
            {
                return Ok(Some(found));
            }
        }

        let deadline = tokio::time::Instant::now() + self.overall_timeout;

        // Re-scan periodically: an event may arrive while a file is still
        // growing, and some downloaders stop emitting events afterwards.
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
                return Ok(None);
            }
            let remaining = deadline - now;

            let wake = tokio::select! {
                maybe = rx.recv() => Wake::Event(maybe),
                _ = rescan.tick() => Wake::Rescan,
                () = tokio::time::sleep(remaining) => Wake::Stop,
                () = wait_cancelled(cancel) => Wake::Stop,
            };

            match wake {
                Wake::Event(Some(path)) => {
                    if let Some(found) =
                        try_candidate(store, &path, request, self.stable_for)
                            .await
                    {
                        return Ok(Some(found));
                    }
                }
                Wake::Event(None) => return Ok(None),
                Wake::Rescan => {
                    for dir in &self.dirs {
                        if let Some(found) =
                            scan_dir(store, dir, request, self.stable_for).await
                        {
                            return Ok(Some(found));
                        }
                    }
                }
                Wake::Stop => return Ok(None),
            }
        }
    }
}

async fn wait_cancelled(cancel: Option<&CancellationToken>) {
    match cancel {
        Some(token) => token.cancelled().await,
        None => std::future::pending::<()>().await,
    }
}

async fn scan_dir(
    store: &CasStore,
    dir: &Path,
    request: &WatchRequest,
    stable_for: Duration,
) -> Option<FoundDownload> {
    let mut entries = fs::read_dir(dir).await.ok()?;

    while let Ok(Some(entry)) = entries.next_entry().await {
        if let Some(found) =
            try_candidate(store, &entry.path(), request, stable_for).await
        {
            return Some(found);
        }
    }

    None
}

/// Checks a single path, and ingests it into the CAS if it matches.
async fn try_candidate(
    store: &CasStore,
    path: &Path,
    request: &WatchRequest,
    stable_for: Duration,
) -> Option<FoundDownload> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !ACCEPTED_EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }

    let meta = fs::metadata(path).await.ok()?;
    if !meta.is_file() {
        return None;
    }

    // Cheap pre-filter: never hash a file whose size already rules it out.
    if let Some(expected) = request.file_size
        && meta.len() != expected
    {
        return None;
    }

    // The file must have stopped growing, or we may hash a partial download.
    if !is_stable(path, stable_for).await {
        return None;
    }

    let expected = ExpectedDigests {
        sha512: request.sha512.as_ref(),
        sha1: request.sha1.as_ref(),
        file_size: request.file_size,
    };

    // `insert_file` verifies before storing, so a non-matching file is never
    // added to the CAS.
    store
        .insert_file(path, expected)
        .await
        .ok()
        .map(|result| FoundDownload {
            hash: result.hash,
            path: path.to_path_buf(),
        })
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
        let request = WatchRequest {
            sha512: Some(expected.clone()),
            sha1: None,
            file_size: Some(payload.len() as u64),
        };

        let found = watcher
            .wait_for(&store, &request, None)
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

        // Wrong size, accepted extension.
        fs::write(downloads.path().join("wrong-size.jar"), b"tiny")
            .await
            .unwrap();
        // Correct size, rejected extension.
        fs::write(downloads.path().join("partial.jar.crdownload"), payload)
            .await
            .unwrap();

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_millis(200),
            stable_for: Duration::from_millis(5),
        };
        let request = WatchRequest {
            sha512: Some(expected.clone()),
            sha1: None,
            file_size: Some(payload.len() as u64),
        };

        let found = watcher.wait_for(&store, &request, None).await.unwrap();
        assert!(found.is_none());
        assert!(!store.contains(&expected).await);
    }

    #[tokio::test]
    async fn picks_up_a_new_file() {
        let downloads = tempfile::tempdir().unwrap();
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());

        let payload = b"late arriving mod";
        let expected = hash_bytes(payload);

        let watcher = DownloadsWatcher {
            dirs: vec![downloads.path().to_path_buf()],
            overall_timeout: Duration::from_secs(10),
            stable_for: Duration::from_millis(10),
        };
        let request = WatchRequest {
            sha512: Some(expected.clone()),
            sha1: None,
            file_size: Some(payload.len() as u64),
        };

        let dir = downloads.path().to_path_buf();
        let writer = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            fs::write(dir.join("late.jar"), payload).await.unwrap();
        });

        let found = watcher
            .wait_for(&store, &request, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.hash, expected);
        writer.await.unwrap();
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
