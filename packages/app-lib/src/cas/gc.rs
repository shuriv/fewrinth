//! CAS statistics and garbage collection.
use super::{CAS_TMP_DIR_NAME, CAS_TMP_MAX_AGE, CasHash, CasStore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tokio::fs;

/// Number and total size of the objects stored in the CAS.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CasStats {
    /// Number of stored objects.
    pub objects: u64,
    /// Total size of stored objects, in bytes.
    pub total_bytes: u64,
}

/// What a garbage collection pass removed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GcReport {
    /// Number of unreferenced objects removed.
    pub removed: u64,
    /// Bytes reclaimed by removing unreferenced objects.
    pub freed_bytes: u64,
    /// Bytes reclaimed from orphaned temporary files.
    pub tmp_freed_bytes: u64,
}

impl CasStore {
    /// Counts the objects in the CAS and totals their size.
    pub async fn stats(&self) -> crate::Result<CasStats> {
        let mut stats = CasStats::default();

        for_each_object(self, |hash, size| {
            let _ = hash;
            stats.objects += 1;
            stats.total_bytes += size;
        })
        .await?;

        Ok(stats)
    }

    /// Removes objects that are not referenced and are older than `min_age`.
    ///
    /// The age check avoids deleting an object that a concurrent task is still
    /// writing or is about to link. Also sweeps orphaned temporary files.
    pub async fn gc(
        &self,
        referenced_hashes: &BTreeSet<CasHash>,
        min_age: Duration,
    ) -> crate::Result<GcReport> {
        let mut report = GcReport::default();
        let now = SystemTime::now();

        let root = self.root().to_path_buf();

        let mut shards = match fs::read_dir(&root).await {
            Ok(shards) => shards,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                report.tmp_freed_bytes =
                    self.sweep_tmp(CAS_TMP_MAX_AGE).await?;
                return Ok(report);
            }
            Err(error) => {
                return Err(crate::ErrorKind::FSError(format!(
                    "Failed to read CAS root {}: {error}",
                    root.display()
                ))
                .into());
            }
        };

        while let Ok(Some(shard)) = shards.next_entry().await {
            if shard.file_name().to_string_lossy() == CAS_TMP_DIR_NAME {
                continue;
            }

            let Ok(file_type) = shard.file_type().await else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }

            let mut files = match fs::read_dir(shard.path()).await {
                Ok(files) => files,
                Err(_) => continue,
            };

            while let Ok(Some(file)) = files.next_entry().await {
                let name = file.file_name().to_string_lossy().to_string();
                let Ok(hash) = CasHash::from_hex(&name) else {
                    continue;
                };

                if referenced_hashes.contains(&hash) {
                    continue;
                }

                let Ok(meta) = file.metadata().await else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }

                let Ok(modified) = meta.modified() else {
                    continue;
                };
                let Ok(age) = now.duration_since(modified) else {
                    continue;
                };
                if age < min_age {
                    continue;
                }

                match fs::remove_file(file.path()).await {
                    Ok(()) => {
                        report.removed += 1;
                        report.freed_bytes += meta.len();
                    }
                    Err(error)
                        if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        tracing::debug!(
                            "Failed to remove unreferenced CAS object {}: {error}",
                            file.path().display()
                        );
                    }
                }
            }
        }

        report.tmp_freed_bytes = self.sweep_tmp(CAS_TMP_MAX_AGE).await?;

        Ok(report)
    }
}

/// Visits every stored object, calling `visit` with its hash and size.
async fn for_each_object(
    store: &CasStore,
    mut visit: impl FnMut(&CasHash, u64),
) -> crate::Result<()> {
    let root = store.root().to_path_buf();

    let mut shards = match fs::read_dir(&root).await {
        Ok(shards) => shards,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(());
        }
        Err(error) => {
            return Err(crate::ErrorKind::FSError(format!(
                "Failed to read CAS root {}: {error}",
                root.display()
            ))
            .into());
        }
    };

    while let Ok(Some(shard)) = shards.next_entry().await {
        if shard.file_name().to_string_lossy() == CAS_TMP_DIR_NAME {
            continue;
        }

        let Ok(file_type) = shard.file_type().await else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }

        let mut files = match fs::read_dir(shard.path()).await {
            Ok(files) => files,
            Err(_) => continue,
        };

        while let Ok(Some(file)) = files.next_entry().await {
            let name = file.file_name().to_string_lossy().to_string();
            let Ok(hash) = CasHash::from_hex(&name) else {
                continue;
            };

            let Ok(meta) = file.metadata().await else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }

            visit(&hash, meta.len());
        }
    }

    Ok(())
}

/// Collects the SHA-512 hashes referenced by every `fewrinth.json` in a
/// profiles directory.
pub async fn collect_referenced_hashes(
    profiles_dir: &Path,
) -> crate::Result<BTreeSet<CasHash>> {
    let mut referenced = BTreeSet::new();

    let mut entries = match fs::read_dir(profiles_dir).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(referenced);
        }
        Err(error) => {
            return Err(crate::ErrorKind::FSError(format!(
                "Failed to read profiles directory {}: {error}",
                profiles_dir.display()
            ))
            .into());
        }
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }

        if let Some(manifest) =
            crate::manifest::FewrinthManifest::load(&entry.path()).await?
        {
            for file in &manifest.files {
                let Some(sha512) = file
                    .sha512
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                else {
                    continue;
                };

                if let Ok(hash) = CasHash::from_hex(sha512) {
                    referenced.insert(hash);
                }
            }
        }
    }

    Ok(referenced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::{ExpectedDigests, hash_bytes};

    #[tokio::test]
    async fn stats_and_gc() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());

        let keep = store
            .insert_bytes(b"keep me", ExpectedDigests::default())
            .await
            .unwrap()
            .hash;
        let drop_hash = store
            .insert_bytes(b"drop me", ExpectedDigests::default())
            .await
            .unwrap()
            .hash;

        assert!(store.contains(&keep).await);
        assert!(store.contains(&drop_hash).await);

        let stats = store.stats().await.unwrap();
        assert_eq!(stats.objects, 2);
        assert_eq!(
            stats.total_bytes,
            (b"keep me".len() + b"drop me".len()) as u64
        );

        let mut referenced = BTreeSet::new();
        referenced.insert(keep.clone());

        // Zero min age removes everything unreferenced immediately.
        let report = store.gc(&referenced, Duration::ZERO).await.unwrap();

        assert_eq!(report.removed, 1);
        assert!(report.freed_bytes > 0);
        assert!(store.contains(&keep).await);
        assert!(!store.contains(&drop_hash).await);
    }

    #[tokio::test]
    async fn gc_keeps_young_objects() {
        let dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(dir.path());
        let hash = store
            .insert_bytes(b"fresh", ExpectedDigests::default())
            .await
            .unwrap()
            .hash;

        let report = store
            .gc(&BTreeSet::new(), Duration::from_secs(3600))
            .await
            .unwrap();

        assert_eq!(report.removed, 0);
        assert!(store.contains(&hash).await);
    }

    #[tokio::test]
    async fn collects_referenced_hashes() {
        use crate::manifest::{FewrinthManifest, MANIFEST_FORMAT_VERSION};
        use path_util::SafeRelativeUtf8UnixPathBuf;

        let profiles = tempfile::tempdir().unwrap();
        let instance = profiles.path().join("instance");
        tokio::fs::create_dir_all(&instance).await.unwrap();

        let payload = b"referenced object";
        let hash = hash_bytes(payload);

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: Default::default(),
            files: vec![crate::manifest::ManifestFile {
                path: SafeRelativeUtf8UnixPathBuf::try_from(
                    "mods/x.jar".to_string(),
                )
                .unwrap(),
                sha512: Some(hash.as_str().to_string()),
                sha1: None,
                file_size: payload.len() as u64,
                side: Default::default(),
                sources: Vec::new(),
                cas: true,
                env: Default::default(),
            }],
        };
        manifest.save(&instance).await.unwrap();

        let referenced =
            collect_referenced_hashes(profiles.path()).await.unwrap();
        assert!(referenced.contains(&hash));
    }
}
