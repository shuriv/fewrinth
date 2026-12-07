//! CAS statistics and garbage collection.
use super::{CAS_TMP_DIR_NAME, CAS_TMP_MAX_AGE, CasHash, CasStore};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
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

/// Detailed CAS storage and deduplication summary across installed instances.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CasUsageSummary {
    pub objects: u64,
    pub total_bytes: u64,
    pub referenced_objects: u64,
    pub referenced_bytes: u64,
    pub unreferenced_objects: u64,
    pub unreferenced_bytes: u64,
    pub dedup_saved_bytes: u64,
    pub total_links: u64,
    pub manifest_instances: u64,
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

/// Computes CAS object counts, unreferenced bytes, and hard-link deduplication
/// savings across all instances that have a `fewrinth.json` manifest.
pub async fn usage_summary(
    store: &CasStore,
    profiles_dir: &Path,
) -> crate::Result<CasUsageSummary> {
    let mut ref_counts: HashMap<CasHash, u64> = HashMap::new();
    let mut manifest_instances = 0u64;
    let mut total_links = 0u64;

    if let Ok(mut entries) = fs::read_dir(profiles_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }

            if let Ok(Some(manifest)) =
                crate::manifest::FewrinthManifest::load(&entry.path()).await
            {
                manifest_instances += 1;
                for file in &manifest.files {
                    if !file.uses_cas() {
                        continue;
                    }
                    let Some(sha512) = file
                        .sha512
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                    else {
                        continue;
                    };
                    if let Ok(hash) = CasHash::from_hex(sha512) {
                        *ref_counts.entry(hash).or_insert(0) += 1;
                        total_links += 1;
                    }
                }
            }
        }
    }

    let mut summary = CasUsageSummary {
        total_links,
        manifest_instances,
        ..CasUsageSummary::default()
    };

    for_each_object(store, |hash, size| {
        summary.objects += 1;
        summary.total_bytes += size;
        let refs = ref_counts.get(hash).copied().unwrap_or(0);
        if refs > 0 {
            summary.referenced_objects += 1;
            summary.referenced_bytes += size;
            if refs > 1 {
                summary.dedup_saved_bytes += (refs - 1).saturating_mul(size);
            }
        } else {
            summary.unreferenced_objects += 1;
            summary.unreferenced_bytes += size;
        }
    })
    .await?;

    Ok(summary)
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

        let cas_dir = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_dir.path());
        store
            .insert_bytes(payload, ExpectedDigests::default())
            .await
            .unwrap();
        store
            .insert_bytes(b"unused", ExpectedDigests::default())
            .await
            .unwrap();

        let second = profiles.path().join("instance-2");
        tokio::fs::create_dir_all(&second).await.unwrap();
        manifest.save(&second).await.unwrap();

        let summary = usage_summary(&store, profiles.path()).await.unwrap();
        assert_eq!(summary.objects, 2);
        assert_eq!(summary.referenced_objects, 1);
        assert_eq!(summary.unreferenced_objects, 1);
        assert_eq!(summary.total_links, 2);
        assert_eq!(summary.manifest_instances, 2);
        assert_eq!(summary.dedup_saved_bytes, payload.len() as u64);
    }
}
