//! Fewrinth manifest, CAS storage, and instance-sync API.
//!
//! Thin wrappers over the `cas`, `cas::gc`, `cas::sources`, and `manifest`
//! modules that resolve paths from the launcher state.
use crate::api::pack::install_from::PackFormat;
use crate::cas::CasStore;
use crate::cas::gc::{CasStats, GcReport};
use crate::cas::sources::{ApplyOpts, ApplyReport, sync_instance};
use crate::manifest::{FewrinthManifest, FileSide};
use crate::state::State;
use crate::{ErrorKind, Result};
use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tokio_util::compat::FuturesAsyncWriteCompatExt;

/// File name of the mrpack index inside a `.mrpack` archive.
const MRPACK_INDEX_FILE: &str = "modrinth.index.json";

/// Options for [`manifest_sync_instance`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncOptions {
    /// Which side to build for.
    pub side: FileSide,
    /// Overwrite existing `cas: false` files (configs, options, ...).
    pub overwrite_non_cas: bool,
    /// Do not write anything; only report.
    pub dry_run: bool,
    /// Re-hash files instead of trusting size/inode shortcuts.
    pub verify: bool,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            side: FileSide::Both,
            overwrite_non_cas: false,
            dry_run: false,
            verify: false,
        }
    }
}

/// Returns the number and total size of CAS objects.
pub async fn cas_stats() -> Result<CasStats> {
    let state = State::get().await?;
    let store = CasStore::new(&state.directories.caches_dir());
    Ok(store.stats().await?)
}

/// Removes CAS objects that no installed instance references and that are older
/// than `min_age_secs`.
pub async fn cas_gc(min_age_secs: u64) -> Result<GcReport> {
    let state = State::get().await?;
    let store = CasStore::new(&state.directories.caches_dir());
    let referenced = crate::cas::gc::collect_referenced_hashes(
        &state.directories.instances_dir(),
    )
    .await?;

    Ok(store
        .gc(&referenced, Duration::from_secs(min_age_secs))
        .await?)
}

/// Reads an instance's `fewrinth.json`, if present.
pub async fn manifest_load(
    profile_path: &str,
) -> Result<Option<FewrinthManifest>> {
    let state = State::get().await?;
    let instance_dir = state.directories.instances_dir().join(profile_path);
    Ok(FewrinthManifest::load(&instance_dir).await?)
}

/// Syncs an instance with its `fewrinth.json`, refreshing any computed hashes.
pub async fn manifest_sync_instance(
    profile_path: &str,
    options: SyncOptions,
) -> Result<ApplyReport> {
    let state = State::get().await?;
    let instance_dir = state.directories.instances_dir().join(profile_path);
    let store = CasStore::new(&state.directories.caches_dir());

    let opts = ApplyOpts {
        side: options.side,
        verify: options.verify,
        dry_run: options.dry_run,
        overwrite_non_cas: options.overwrite_non_cas,
        allow_http: false,
        timeout: Duration::from_secs(300),
        wait_timeout: Duration::from_secs(15 * 60),
    };

    Ok(sync_instance(
        &store,
        &instance_dir,
        &opts,
        &state.fetch_semaphore,
        None,
        |event| tracing::debug!("apply event: {event:?}"),
    )
    .await?)
}

/// Writes an instance's `fewrinth.json` as a `.mrpack` (index only; the files
/// themselves are downloaded on install).
pub async fn manifest_export_mrpack(
    profile_path: &str,
    output_path: &Path,
) -> Result<()> {
    let state = State::get().await?;
    let instance_dir = state.directories.instances_dir().join(profile_path);
    let manifest =
        FewrinthManifest::load(&instance_dir)
            .await?
            .ok_or_else(|| {
                ErrorKind::ManifestError(format!(
                    "No fewrinth.json in {}",
                    instance_dir.display()
                ))
            })?;

    let pack = crate::manifest::to_pack_format(&manifest)?;
    let index = serde_json::to_vec_pretty(&pack)?;

    if let Some(parent) = output_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let file = File::create(output_path).await?;
    let mut writer = ZipFileWriter::with_tokio(file);
    let mut stream = writer
        .write_entry_stream(
            ZipEntryBuilder::new(
                MRPACK_INDEX_FILE.into(),
                Compression::Deflate,
            )
            .build(),
        )
        .await?
        .compat_write();

    stream.write_all(&index).await?;
    stream.into_inner().close().await?;
    writer.close().await?;

    Ok(())
}

/// Reads a `.mrpack` file's index and converts it into a manifest.
///
/// Only the index is read; the referenced files are downloaded when the
/// manifest is applied.
pub async fn manifest_import_mrpack(
    input_path: &Path,
) -> Result<FewrinthManifest> {
    let input_path = input_path.to_path_buf();
    let pack = tokio::task::spawn_blocking(move || -> Result<PackFormat> {
        use std::io::Read;

        let file = std::fs::File::open(&input_path)?;
        let mut archive = zip::ZipArchive::new(file).map_err(|error| {
            ErrorKind::InputError(format!(
                "{} is not a valid .mrpack archive: {error}",
                input_path.display()
            ))
        })?;

        let mut entry = archive.by_name(MRPACK_INDEX_FILE).map_err(|_| {
            ErrorKind::InputError(format!(
                "The .mrpack is missing {MRPACK_INDEX_FILE}"
            ))
        })?;

        let mut text = String::new();
        entry.read_to_string(&mut text).map_err(|error| {
            ErrorKind::InputError(format!(
                "Failed to read the .mrpack index: {error}"
            ))
        })?;

        Ok(serde_json::from_str(&text)?)
    })
    .await??;

    Ok(crate::manifest::from_pack_format(&pack)?)
}
