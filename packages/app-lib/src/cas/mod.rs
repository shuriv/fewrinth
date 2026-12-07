//! Content-addressable storage (CAS) for immutable game assets.
//!
//! Every immutable asset (mods, resource packs, shader packs) is stored exactly
//! once under `caches/cas/<prefix>/<sha512>`. Installing an asset into an
//! instance creates a hard link to the CAS object; when the target lives on a
//! different volume (or the filesystem refuses hard links) the object is copied
//! instead. Mutable state such as worlds, configs and options is never routed
//! through the CAS.
pub mod gc;
mod hash;
pub mod sources;

pub use hash::{
    CasHash, HASH_CHUNK_SIZE, SHA1_HEX_LEN, SHA512_HEX_LEN, Sha1Hash,
    StreamingSha1, StreamingSha512, hash_bytes, hash_bytes_sha1, hash_file,
    hash_file_sha1, hash_reader, hash_reader_sha1,
};

use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

/// Directory name of the CAS, relative to the launcher caches directory.
pub const CAS_DIR_NAME: &str = "cas";
/// Directory holding in-flight downloads. Kept inside the CAS so that moving a
/// completed object into place is a same-volume (atomic) rename.
pub const CAS_TMP_DIR_NAME: &str = ".tmp";
/// Number of leading hex characters used to shard the CAS.
pub const CAS_PREFIX_LEN: usize = 2;

/// Age after which a leftover `.tmp` file is treated as orphaned.
pub const CAS_TMP_MAX_AGE: std::time::Duration =
    std::time::Duration::from_secs(60 * 60);

/// Buffered read/write size while streaming an object into the CAS.
const IO_BUFFER_SIZE: usize = 256 * 1024;

/// How an object was placed into an instance directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterializeMethod {
    /// The instance file shares its inode with the CAS object.
    HardLink,
    /// The CAS object was copied because a hard link was not possible.
    Copy,
}

/// Result of inserting an object into the CAS.
#[derive(Debug, Clone)]
pub struct InsertResult {
    /// The SHA-512 key the object is stored under.
    pub hash: CasHash,
    /// The size of the stored object in bytes.
    pub size: u64,
    /// True if the object already existed and was not written again.
    pub already_present: bool,
}

/// Digests and size a caller expects an incoming stream to have.
///
/// At least one of `sha512`/`sha1` is normally set. `file_size`, when present,
/// aborts the stream as soon as it exceeds the expected length and is checked
/// again once the stream ends.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExpectedDigests<'a> {
    /// Expected SHA-512, checked after the whole stream is read.
    pub sha512: Option<&'a CasHash>,
    /// Expected SHA-1, checked after the whole stream is read.
    pub sha1: Option<&'a Sha1Hash>,
    /// Expected size in bytes.
    pub file_size: Option<u64>,
}

impl<'a> ExpectedDigests<'a> {
    /// Expects only a specific SHA-512.
    pub fn sha512(hash: &'a CasHash) -> Self {
        Self {
            sha512: Some(hash),
            ..Self::default()
        }
    }

    /// Expects only a specific SHA-1 (used for CurseForge, which has no SHA-512).
    pub fn sha1(hash: &'a Sha1Hash) -> Self {
        Self {
            sha1: Some(hash),
            ..Self::default()
        }
    }

    /// Adds an expected size.
    pub fn with_size(mut self, size: u64) -> Self {
        self.file_size = Some(size);
        self
    }
}

/// Removes a partial temporary file when dropped, unless disarmed.
struct TmpGuard {
    path: PathBuf,
    armed: bool,
}

impl TmpGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    /// Stops the guard from deleting the file (the caller keeps ownership).
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TmpGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// A handle to the CAS rooted at `caches/cas`.
#[derive(Debug, Clone)]
pub struct CasStore {
    root: PathBuf,
}

impl CasStore {
    /// Creates a store rooted inside the given launcher caches directory.
    pub fn new(caches_dir: &Path) -> Self {
        Self {
            root: caches_dir.join(CAS_DIR_NAME),
        }
    }

    /// Creates a store from an explicit root directory.
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The CAS root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The directory used for in-flight downloads.
    pub fn tmp_dir(&self) -> PathBuf {
        self.root.join(CAS_TMP_DIR_NAME)
    }

    /// Absolute path of the object with the given hash.
    pub fn entry_path(&self, hash: &CasHash) -> PathBuf {
        self.root
            .join(hash.prefix(CAS_PREFIX_LEN))
            .join(hash.as_str())
    }

    /// Ensures the CAS root and temporary directory exist.
    pub async fn ensure_dirs(&self) -> crate::Result<()> {
        fs::create_dir_all(&self.root).await.map_err(|error| {
            fs_error("Failed to create CAS root", &self.root, error)
        })?;

        let tmp = self.tmp_dir();
        fs::create_dir_all(&tmp).await.map_err(|error| {
            fs_error("Failed to create CAS temporary directory", &tmp, error)
        })?;

        Ok(())
    }

    /// True if a regular file with this hash is already stored.
    pub async fn contains(&self, hash: &CasHash) -> bool {
        fs::metadata(self.entry_path(hash))
            .await
            .map(|meta| meta.is_file())
            .unwrap_or(false)
    }

    /// Inserts an in-memory buffer. Intended for small payloads and tests.
    pub async fn insert_bytes(
        &self,
        bytes: &[u8],
        expected: ExpectedDigests<'_>,
    ) -> crate::Result<InsertResult> {
        let mut slice: &[u8] = bytes;
        self.insert_reader(&mut slice, expected).await
    }

    /// Inserts a file from disk, streaming it without buffering the whole file.
    pub async fn insert_file(
        &self,
        src: &Path,
        expected: ExpectedDigests<'_>,
    ) -> crate::Result<InsertResult> {
        let mut file = fs::File::open(src).await.map_err(|error| {
            fs_error("Failed to open file for CAS insert", src, error)
        })?;

        self.insert_reader(&mut file, expected).await
    }

    /// Streams a reader straight into the CAS, hashing as it goes.
    ///
    /// The data is written to `cas/.tmp/` first (same volume, so the final move
    /// is atomic) and only moved into place after the expected digests and size
    /// have been verified. Nothing is buffered fully in memory. A temporary file
    /// is removed on every exit path, including cancellation.
    pub async fn insert_reader<R: AsyncRead + Unpin>(
        &self,
        reader: &mut R,
        expected: ExpectedDigests<'_>,
    ) -> crate::Result<InsertResult> {
        self.ensure_dirs().await?;

        let (hash, size, tmp_path) = self
            .write_temp_verified(&self.tmp_dir(), reader, expected)
            .await?;
        let _guard = TmpGuard::new(tmp_path.clone());

        let final_path = self.entry_path(&hash);

        match fs::metadata(&final_path).await {
            Ok(meta) if meta.is_file() && meta.len() == size => {
                return Ok(InsertResult {
                    hash,
                    size,
                    already_present: true,
                });
            }
            Ok(_) => {
                // A truncated, partial or non-file object under a valid name:
                // replace it.
                let _ = fs::remove_file(&final_path).await;
            }
            Err(_) => {}
        }

        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent).await.map_err(|error| {
                fs_error("Failed to create CAS shard directory", parent, error)
            })?;
        }

        match fs::rename(&tmp_path, &final_path).await {
            Ok(()) => Ok(InsertResult {
                hash,
                size,
                already_present: false,
            }),
            Err(error) => {
                // Another writer may have produced the object concurrently; if
                // so, the object is present and that is what matters.
                if let Ok(meta) = fs::metadata(&final_path).await
                    && meta.is_file()
                    && meta.len() == size
                {
                    return Ok(InsertResult {
                        hash,
                        size,
                        already_present: true,
                    });
                }

                Err(fs_error(
                    "Failed to move object into the CAS",
                    &final_path,
                    error,
                ))
            }
        }
    }

    /// Streams a reader into a fresh temporary file in `temp_dir`, verifying the
    /// expected digests and size.
    ///
    /// Returns the temporary path (still on disk) plus the computed hash and
    /// size. The caller owns the temporary file; it is removed if verification
    /// fails. Used both to stage CAS objects and to stage files that are written
    /// directly into an instance (configs, options, and the like).
    pub async fn write_temp_verified<R: AsyncRead + Unpin>(
        &self,
        temp_dir: &Path,
        reader: &mut R,
        expected: ExpectedDigests<'_>,
    ) -> crate::Result<(CasHash, u64, PathBuf)> {
        fs::create_dir_all(temp_dir).await.map_err(|error| {
            fs_error("Failed to create temporary directory", temp_dir, error)
        })?;

        let tmp_path =
            temp_dir.join(format!("{}.part", uuid::Uuid::new_v4().simple()));

        // Armed for the duration of the stream: a cancelled future (or any
        // error) removes the partial file. Disarmed once the caller takes it.
        let mut guard = TmpGuard::new(tmp_path.clone());

        match self.stream_into_tmp(reader, &tmp_path, expected).await {
            Ok((hash, size)) => {
                guard.disarm();
                Ok((hash, size, tmp_path))
            }
            Err(error) => Err(error),
        }
    }

    async fn stream_into_tmp<R: AsyncRead + Unpin>(
        &self,
        reader: &mut R,
        tmp_path: &Path,
        expected: ExpectedDigests<'_>,
    ) -> crate::Result<(CasHash, u64)> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(tmp_path)
            .await
            .map_err(|error| {
                fs_error("Failed to create CAS temporary file", tmp_path, error)
            })?;

        let mut sha512 = StreamingSha512::new();
        // Only compute SHA-1 when it is actually needed for verification.
        let mut sha1 = expected.sha1.map(|_| StreamingSha1::new());
        let mut buffer = vec![0u8; IO_BUFFER_SIZE];
        let mut size: u64 = 0;

        loop {
            let read = reader.read(&mut buffer).await?;
            if read == 0 {
                break;
            }

            let chunk = &buffer[..read];
            sha512.update(chunk);
            if let Some(hasher) = sha1.as_mut() {
                hasher.update(chunk);
            }

            file.write_all(chunk).await.map_err(|error| {
                fs_error("Failed to write CAS temporary file", tmp_path, error)
            })?;

            size += read as u64;

            if let Some(expected_size) = expected.file_size
                && size > expected_size
            {
                return Err(crate::ErrorKind::CasError(format!(
                    "Stream exceeds the expected size of {expected_size} bytes"
                ))
                .into());
            }
        }

        // Flush to the OS, then to the disk, so a crash cannot leave a
        // truncated file under a valid content-addressed name.
        file.sync_all().await.map_err(|error| {
            fs_error("Failed to sync CAS temporary file", tmp_path, error)
        })?;
        drop(file);

        if let Some(expected_size) = expected.file_size
            && expected_size != size
        {
            return Err(crate::ErrorKind::CasError(format!(
                "File size mismatch: expected {expected_size} bytes, got {size} bytes"
            ))
            .into());
        }

        let computed = sha512.finish();

        if let Some(expected_hash) = expected.sha512
            && expected_hash != &computed
        {
            return Err(crate::ErrorKind::Sha512Error(
                expected_hash.to_string(),
                computed.to_string(),
            )
            .into());
        }

        if let Some(expected_sha1) = expected.sha1 {
            let computed_sha1 = sha1
                .expect("SHA-1 hasher is created whenever a SHA-1 is expected")
                .finish();

            if expected_sha1 != &computed_sha1 {
                return Err(crate::ErrorKind::Sha1Error(
                    expected_sha1.to_string(),
                    computed_sha1.to_string(),
                )
                .into());
            }
        }

        Ok((computed, size))
    }

    /// Reports whether `target` already holds the object's content.
    ///
    /// Without `verify` this never reads file contents: on Unix a shared
    /// device+inode (an existing hard link) is recognised instantly, and files
    /// that live on a different volume (or on Windows) are accepted on a length
    /// match. With `verify`, the target is re-hashed whenever the fast path
    /// cannot prove equality.
    pub async fn is_materialized(
        &self,
        hash: &CasHash,
        target: &Path,
        verify: bool,
    ) -> crate::Result<bool> {
        let source = self.entry_path(hash);

        let Ok(source_meta) = fs::metadata(&source).await else {
            return Ok(false);
        };
        if !source_meta.is_file() {
            return Ok(false);
        }

        // Use symlink metadata so that a symlink (including a dangling one) is
        // treated as "not materialized" rather than followed.
        let Ok(target_meta) = fs::symlink_metadata(target).await else {
            return Ok(false);
        };
        if !target_meta.is_file() {
            return Ok(false);
        }

        if source_meta.len() != target_meta.len() {
            return Ok(false);
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;

            if source_meta.dev() == target_meta.dev() {
                // Same volume: a valid materialization is a hard link.
                if source_meta.ino() == target_meta.ino() {
                    return Ok(true);
                }

                return if verify {
                    Ok(&hash_file(target).await? == hash)
                } else {
                    Ok(false)
                };
            }
            // Different volume: the object was copied; fall through to the
            // length-based check below.
        }

        #[cfg(not(unix))]
        if !verify && same_file::is_same_file(&source, target).unwrap_or(false)
        {
            return Ok(true);
        }

        if verify {
            return Ok(&hash_file(target).await? == hash);
        }

        Ok(true)
    }

    /// Ensures `target` holds the object's content, replacing it if needed.
    ///
    /// The new content is staged next to the target (so the final rename is
    /// same-volume and atomic) and the existing target is only replaced once a
    /// replacement exists. A failed link or copy therefore never destroys the
    /// previous file. If a hard link is impossible (different volume, or a
    /// filesystem without hard link support) the object is copied instead.
    pub async fn materialize(
        &self,
        hash: &CasHash,
        target: &Path,
    ) -> crate::Result<MaterializeMethod> {
        let source = self.entry_path(hash);

        let source_meta = fs::metadata(&source).await.map_err(|error| {
            fs_error("CAS object is missing", &source, error)
        })?;
        if !source_meta.is_file() {
            return Err(crate::ErrorKind::CasError(format!(
                "CAS object {hash} is not a file"
            ))
            .into());
        }

        if source == target {
            return Ok(MaterializeMethod::HardLink);
        }

        let parent = match target.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                parent.to_path_buf()
            }
            _ => PathBuf::from("."),
        };
        fs::create_dir_all(&parent).await.map_err(|error| {
            fs_error("Failed to create target directory", &parent, error)
        })?;

        let staged = parent
            .join(format!(".cas-staged-{}", uuid::Uuid::new_v4().simple()));
        // Mirrors the .tmp guard: a cancelled materialize must not leave a
        // staged file behind in the instance directory.
        let _staged_guard = TmpGuard::new(staged.clone());

        let method = match fs::hard_link(&source, &staged).await {
            Ok(()) => MaterializeMethod::HardLink,
            Err(error) => {
                if is_cross_device(&error) {
                    tracing::debug!(
                        "Hard link for {} spans devices; copying instead",
                        target.display()
                    );
                } else {
                    tracing::warn!(
                        "Hard link for {} failed ({error}); copying instead",
                        target.display()
                    );
                }

                crate::util::io::copy(&source, &staged).await?;

                // Make the copied bytes durable before the rename exposes them.
                let copied =
                    fs::File::open(&staged).await.map_err(|error| {
                        fs_error("Failed to reopen staged copy", &staged, error)
                    })?;
                copied.sync_all().await.map_err(|error| {
                    fs_error("Failed to sync staged copy", &staged, error)
                })?;
                drop(copied);

                MaterializeMethod::Copy
            }
        };

        if let Err(error) = fs::rename(&staged, target).await {
            if error.kind() == std::io::ErrorKind::PermissionDenied
                && let Ok(meta) = fs::metadata(target).await
                && meta.permissions().readonly()
            {
                let mut perms = meta.permissions();
                perms.set_readonly(false);
                let _ = fs::set_permissions(target, perms).await;
                fs::rename(&staged, target).await.map_err(|err| {
                    fs_error("Failed to replace target file", target, err)
                })?;
            } else {
                return Err(fs_error(
                    "Failed to replace target file",
                    target,
                    error,
                ));
            }
        }

        Ok(method)
    }

    /// Re-hashes the stored object and checks it against its key.
    pub async fn verify(&self, hash: &CasHash) -> crate::Result<bool> {
        let path = self.entry_path(hash);

        if fs::metadata(&path)
            .await
            .map(|m| !m.is_file())
            .unwrap_or(true)
        {
            return Ok(false);
        }

        Ok(&hash_file(&path).await? == hash)
    }

    /// Removes orphaned temporary files older than `max_age` from `cas/.tmp`.
    ///
    /// Covers downloads abandoned by a hard process kill or power loss. Returns
    /// the number of bytes reclaimed. Best-effort: individual failures are
    /// logged and skipped.
    pub async fn sweep_tmp(
        &self,
        max_age: std::time::Duration,
    ) -> crate::Result<u64> {
        let tmp = self.tmp_dir();

        let mut entries = match fs::read_dir(&tmp).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(0);
            }
            Err(error) => {
                return Err(fs_error(
                    "Failed to read CAS temporary directory",
                    &tmp,
                    error,
                ));
            }
        };

        let now = std::time::SystemTime::now();
        let mut freed = 0u64;

        while let Some(entry) = entries.next_entry().await.map_err(|error| {
            fs_error(
                "Failed to read CAS temporary directory entry",
                &tmp,
                error,
            )
        })? {
            let path = entry.path();

            let Ok(meta) = entry.metadata().await else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }

            // Skip files whose age cannot be determined or that are too fresh.
            let Ok(modified) = meta.modified() else {
                continue;
            };
            let Ok(age) = now.duration_since(modified) else {
                continue;
            };
            if age < max_age {
                continue;
            }

            match fs::remove_file(&path).await {
                Ok(()) => freed += meta.len(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::debug!(
                        "Failed to remove stale CAS temp file {}: {error}",
                        path.display()
                    );
                }
            }
        }

        Ok(freed)
    }
}

fn fs_error(action: &str, path: &Path, error: std::io::Error) -> crate::Error {
    crate::ErrorKind::FSError(format!("{action} {}: {error}", path.display()))
        .into()
}

/// True if the error indicates a cross-device link attempt.
fn is_cross_device(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::CrossesDevices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expect_sha512(hash: &CasHash) -> ExpectedDigests<'_> {
        ExpectedDigests::sha512(hash)
    }

    #[tokio::test]
    async fn inserts_materializes_and_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let bytes = b"hello cas".to_vec();
        let expected = hash_bytes(&bytes);

        let result = store
            .insert_bytes(&bytes, expect_sha512(&expected))
            .await
            .unwrap();
        assert_eq!(result.hash, expected);
        assert_eq!(result.size, bytes.len() as u64);
        assert!(!result.already_present);
        assert!(store.contains(&expected).await);
        assert!(store.verify(&expected).await.unwrap());

        // The object lives under the two-character shard.
        let entry = store.entry_path(&expected);
        assert!(entry.starts_with(store.root().join(expected.prefix(2))));

        let target = dir.path().join("instance").join("mods").join("a.jar");
        let method = store.materialize(&expected, &target).await.unwrap();
        assert!(matches!(
            method,
            MaterializeMethod::HardLink | MaterializeMethod::Copy
        ));
        assert_eq!(fs::read(&target).await.unwrap(), bytes);
        assert!(
            store
                .is_materialized(&expected, &target, false)
                .await
                .unwrap()
        );
        assert!(
            store
                .is_materialized(&expected, &target, true)
                .await
                .unwrap()
        );

        // Re-inserting the same content is a no-op.
        let again = store
            .insert_bytes(&bytes, expect_sha512(&expected))
            .await
            .unwrap();
        assert!(again.already_present);
    }

    #[tokio::test]
    async fn materialize_replaces_existing_target() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let bytes = b"new content".to_vec();
        let expected = hash_bytes(&bytes);
        store
            .insert_bytes(&bytes, expect_sha512(&expected))
            .await
            .unwrap();

        let target = dir.path().join("mods").join("a.jar");
        fs::create_dir_all(target.parent().unwrap()).await.unwrap();
        fs::write(&target, b"old content").await.unwrap();

        store.materialize(&expected, &target).await.unwrap();
        assert_eq!(fs::read(&target).await.unwrap(), bytes);
    }

    #[tokio::test]
    async fn detects_foreign_target_content() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let bytes = b"hello cas".to_vec();
        let expected = hash_bytes(&bytes);
        store
            .insert_bytes(&bytes, expect_sha512(&expected))
            .await
            .unwrap();

        let target = dir.path().join("a.jar");
        // Same length, different content.
        fs::write(&target, b"HELLO CAS").await.unwrap();

        assert!(
            !store
                .is_materialized(&expected, &target, true)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn rejects_mismatched_hash_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let wrong = hash_bytes(b"something else");

        assert!(
            store
                .insert_bytes(b"hello cas", expect_sha512(&wrong))
                .await
                .is_err()
        );

        // The temporary directory must not accumulate partial files.
        let mut entries = fs::read_dir(store.tmp_dir()).await.unwrap();
        assert!(entries.next_entry().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_mismatched_size() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let mut reader: &[u8] = b"hello cas";

        let result = store
            .insert_reader(
                &mut reader,
                ExpectedDigests {
                    file_size: Some(999),
                    ..ExpectedDigests::default()
                },
            )
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn verifies_sha1_streams() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let payload = b"curseforge payload".to_vec();
        let sha1 = hash_bytes_sha1(&payload);
        let mut reader: &[u8] = &payload;

        let result = store
            .insert_reader(
                &mut reader,
                ExpectedDigests::sha1(&sha1).with_size(payload.len() as u64),
            )
            .await
            .unwrap();

        assert_eq!(result.size, payload.len() as u64);
        assert!(store.verify(&result.hash).await.unwrap());
    }

    #[tokio::test]
    async fn sweeps_stale_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        store.ensure_dirs().await.unwrap();

        let stale = store.tmp_dir().join("stale.part");
        fs::write(&stale, b"partial").await.unwrap();

        // A zero max age treats every file as stale.
        let freed = store.sweep_tmp(std::time::Duration::ZERO).await.unwrap();
        assert_eq!(freed, b"partial".len() as u64);
        assert!(!stale.exists());

        // A fresh file is kept when the max age is large.
        let fresh = store.tmp_dir().join("fresh.part");
        fs::write(&fresh, b"fresh").await.unwrap();
        let freed = store.sweep_tmp(CAS_TMP_MAX_AGE).await.unwrap();
        assert_eq!(freed, 0);
        assert!(fresh.exists());
    }
}
