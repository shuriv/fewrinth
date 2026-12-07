//! Fewrinth manifest, CAS storage, CurseForge pack import, and instance-sync API.
//!
//! Thin wrappers over the `cas`, `cas::gc`, `cas::sources`, and `manifest`
//! modules that resolve paths from the launcher state.
use crate::api::instance;
use crate::api::pack::install_from::PackFormat;
use crate::cas::gc::{CasStats, CasUsageSummary, GcReport};
use crate::cas::sources::{
    ApplyEvent, ApplyOpts, ApplyReport, SOURCES_CLIENT, apply_manifest,
    sync_instance,
};
use crate::cas::{CasStore, ExpectedDigests};
use crate::manifest::{
    CAS_DIRECTORIES, FewrinthManifest, FileSide, FileSource,
    MANIFEST_FORMAT_VERSION, ManifestFile, SharedFolders, canonical_path_key,
};
use crate::state::{InstanceInstallStage, InstanceLink, ModLoader, State};
use crate::{ErrorKind, Result};
use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use futures::{StreamExt, stream};
use path_util::SafeRelativeUtf8UnixPathBuf;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::fs::{self, File};
use tokio::io::AsyncWriteExt;
use tokio_util::compat::FuturesAsyncWriteCompatExt;
use tokio_util::sync::CancellationToken;

/// File name of the mrpack index inside a `.mrpack` archive.
const MRPACK_INDEX_FILE: &str = "modrinth.index.json";
/// File name of the CurseForge manifest inside a CurseForge `.zip` pack.
const CURSEFORGE_MANIFEST_FILE: &str = "manifest.json";

/// Options for [`manifest_sync_instance`] and [`manifest_sync_for_instance`].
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

/// Summary returned after indexing installed instances into the CAS.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CasIndexReport {
    pub instances_indexed: usize,
    pub files_indexed: usize,
    pub hard_linked: usize,
    pub summary: CasUsageSummary,
}

/// Summary returned after importing a `.fewrinth.json`, `.mrpack`, or CurseForge `.zip`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestImportResult {
    pub instance_id: String,
    pub instance_name: String,
    pub report: ApplyReport,
    pub overrides_copied: usize,
}

/// Returns the number and total size of CAS objects.
pub async fn cas_stats() -> Result<CasStats> {
    let state = State::get().await?;
    let store = CasStore::new(&state.directories.caches_dir());
    store.stats().await
}

/// Returns detailed CAS statistics including deduplication savings across instances.
pub async fn cas_usage_summary() -> Result<CasUsageSummary> {
    let state = State::get().await?;
    let store = CasStore::new(&state.directories.caches_dir());
    crate::cas::gc::usage_summary(&store, &state.directories.instances_dir())
        .await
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

    store
        .gc(&referenced, Duration::from_secs(min_age_secs))
        .await
}

/// Indexes all installed instances into the CAS (generating/updating their
/// `fewrinth.json` manifests and replacing duplicate immutable assets with
/// hard links into the CAS).
pub async fn cas_index_all_instances() -> Result<CasIndexReport> {
    let instances = instance::list().await?;
    let mut report = CasIndexReport::default();

    for meta in instances {
        if meta.instance.install_stage != InstanceInstallStage::Installed {
            continue;
        }
        match manifest_generate_for_instance(&meta.instance.id, true).await {
            Ok((manifest, linked)) => {
                report.instances_indexed += 1;
                report.files_indexed += manifest.files.len();
                report.hard_linked += linked;
            }
            Err(error) => {
                tracing::warn!(
                    "Failed to index instance {} into CAS: {error}",
                    meta.instance.id
                );
            }
        }
    }

    report.summary = cas_usage_summary().await?;
    Ok(report)
}

/// Reads an instance's `fewrinth.json`, if present (by directory name).
pub async fn manifest_load(
    profile_path: &str,
) -> Result<Option<FewrinthManifest>> {
    let state = State::get().await?;
    let instance_dir = state.directories.instances_dir().join(profile_path);
    FewrinthManifest::load(&instance_dir).await
}

/// Reads an instance's `fewrinth.json`, if present (by instance ID).
pub async fn manifest_load_for_instance(
    instance_id: &str,
) -> Result<Option<FewrinthManifest>> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    FewrinthManifest::load(&instance_dir).await
}

/// Generates (and saves) `fewrinth.json` for an existing instance.
///
/// Known Modrinth assets receive their CDN URLs and metadata; local assets
/// under `mods/`, `resourcepacks/`, and `shaderpacks/` are hashed into the CAS.
/// When `link_into_cas` is true, immutable files are materialized as hard links
/// from the CAS to deduplicate disk space across instances.
pub async fn manifest_generate_for_instance(
    instance_id: &str,
    link_into_cas: bool,
) -> Result<(FewrinthManifest, usize)> {
    let state = State::get().await?;
    let meta = instance::get(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = instance::get_full_path(instance_id).await?;
    let store = CasStore::new(&state.directories.caches_dir());

    let mut manifest = match instance::create_mrpack_json(
        &meta,
        "1.0.0".to_string(),
        None,
    )
    .await
    {
        Ok(pack) => crate::manifest::from_pack_format(&pack)
            .unwrap_or_else(|_| empty_manifest_for_instance(&meta)),
        Err(error) => {
            tracing::debug!(
                "Falling back to local-only manifest scan for {instance_id}: {error}"
            );
            empty_manifest_for_instance(&meta)
        }
    };

    manifest.name = Some(meta.instance.name.clone());
    manifest.game_version = Some(meta.applied_content_set.game_version.clone());
    manifest.loader = (meta.applied_content_set.loader != ModLoader::Vanilla)
        .then_some(meta.applied_content_set.loader);
    manifest.loader_version = meta.applied_content_set.loader_version.clone();

    let mut seen_keys: HashSet<String> = manifest
        .files
        .iter()
        .map(|file| canonical_path_key(&file.path).to_ascii_lowercase())
        .collect();

    let mut hard_linked = 0usize;

    // Ensure every file listed in the manifest that exists on disk is present
    // in the CAS (and optionally deduplicated via hard link).
    for file in &mut manifest.files {
        let key = canonical_path_key(&file.path);
        let target = instance_dir.join(&key);
        let Ok(file_meta) = fs::metadata(&target).await else {
            continue;
        };
        if !file_meta.is_file() {
            continue;
        }
        if file.uses_cas() {
            if let Ok(inserted) =
                store.insert_file(&target, ExpectedDigests::default()).await
            {
                file.sha512 = Some(inserted.hash.as_str().to_string());
                file.file_size = inserted.size;
                if link_into_cas
                    && !store
                        .is_materialized(&inserted.hash, &target, false)
                        .await
                        .unwrap_or(false)
                    && let Ok(crate::cas::MaterializeMethod::HardLink) =
                        store.materialize(&inserted.hash, &target).await
                {
                    hard_linked += 1;
                }
            }
        }
    }

    // Also pick up any local immutable assets under mods/resourcepacks/shaderpacks.
    for dir_name in CAS_DIRECTORIES {
        let dir_path = instance_dir.join(dir_name);
        let Ok(mut entries) = fs::read_dir(&dir_path).await else {
            continue;
        };

        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.') || file_name.ends_with(".disabled") {
                continue;
            }

            let rel_str = format!("{dir_name}/{file_name}");
            let Ok(rel_path) = SafeRelativeUtf8UnixPathBuf::try_from(rel_str)
            else {
                continue;
            };
            let key = canonical_path_key(&rel_path).to_ascii_lowercase();
            if !seen_keys.insert(key) {
                continue;
            }

            let full_path = entry.path();
            let Ok(inserted) = store
                .insert_file(&full_path, ExpectedDigests::default())
                .await
            else {
                continue;
            };

            if link_into_cas
                && !store
                    .is_materialized(&inserted.hash, &full_path, false)
                    .await
                    .unwrap_or(false)
                && let Ok(crate::cas::MaterializeMethod::HardLink) =
                    store.materialize(&inserted.hash, &full_path).await
            {
                hard_linked += 1;
            }

            manifest.files.push(ManifestFile {
                path: rel_path,
                sha512: Some(inserted.hash.as_str().to_string()),
                sha1: None,
                file_size: inserted.size,
                side: FileSide::Both,
                sources: Vec::new(),
                cas: true,
                env: BTreeMap::new(),
            });
        }
    }

    manifest.normalize();
    manifest.save(&instance_dir).await?;
    Ok((manifest, hard_linked))
}

fn empty_manifest_for_instance(
    meta: &crate::state::InstanceMetadata,
) -> FewrinthManifest {
    FewrinthManifest {
        format_version: MANIFEST_FORMAT_VERSION,
        name: Some(meta.instance.name.clone()),
        game_version: Some(meta.applied_content_set.game_version.clone()),
        loader: (meta.applied_content_set.loader != ModLoader::Vanilla)
            .then_some(meta.applied_content_set.loader),
        loader_version: meta.applied_content_set.loader_version.clone(),
        shared: SharedFolders::default(),
        files: Vec::new(),
    }
}

/// Generates (if needed) and exports an instance's `fewrinth.json` to `output_path`.
pub async fn manifest_export_json(
    instance_id: &str,
    output_path: &Path,
) -> Result<FewrinthManifest> {
    let (manifest, _) =
        manifest_generate_for_instance(instance_id, false).await?;
    let json = manifest.to_json_string()?;

    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).await?;
    }

    fs::write(output_path, json.as_bytes()).await?;
    Ok(manifest)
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

    sync_instance(
        &store,
        &instance_dir,
        &opts,
        &state.fetch_semaphore,
        None,
        |event| tracing::debug!("apply event: {event:?}"),
    )
    .await
}

/// Syncs an instance (by ID) with its `fewrinth.json`, forwarding live progress
/// and `cf_watch` download events to `on_event`.
pub async fn manifest_sync_for_instance(
    instance_id: &str,
    options: SyncOptions,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> Result<ApplyReport> {
    let state = State::get().await?;
    let instance_dir = instance::get_full_path(instance_id).await?;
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

    let report = sync_instance(
        &store,
        &instance_dir,
        &opts,
        &state.fetch_semaphore,
        cancel,
        on_event,
    )
    .await?;

    if !options.dry_run {
        let _ = instance::sync_content_files(instance_id).await;
    }

    Ok(report)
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

    write_mrpack_index(&manifest, output_path).await
}

/// Exports an instance (by ID) as a lightweight `.mrpack` derived from its `fewrinth.json`.
pub async fn manifest_export_mrpack_for_instance(
    instance_id: &str,
    output_path: &Path,
) -> Result<()> {
    let (manifest, _) =
        manifest_generate_for_instance(instance_id, false).await?;
    write_mrpack_index(&manifest, output_path).await
}

async fn write_mrpack_index(
    manifest: &FewrinthManifest,
    output_path: &Path,
) -> Result<()> {
    let pack = crate::manifest::to_pack_format(manifest)?;
    let index = serde_json::to_vec_pretty(&pack)?;

    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).await?;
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

    crate::manifest::from_pack_format(&pack)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgePackManifest {
    name: Option<String>,
    version: Option<String>,
    minecraft: CurseForgeMinecraft,
    #[serde(default)]
    overrides: Option<String>,
    #[serde(default)]
    files: Vec<CurseForgePackFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeMinecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<CurseForgeModLoader>,
}

#[derive(Debug, Deserialize)]
struct CurseForgeModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgePackFile {
    #[serde(rename = "projectID")]
    project_id: u32,
    #[serde(rename = "fileID")]
    file_id: u32,
    #[serde(default = "default_required")]
    required: bool,
}

fn default_required() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct CurseToolsFileResponse {
    data: CurseToolsFileData,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseToolsFileData {
    file_name: Option<String>,
    file_length: Option<u64>,
    download_url: Option<String>,
    #[serde(default)]
    hashes: Vec<CurseToolsHash>,
}

#[derive(Debug, Deserialize)]
struct CurseToolsHash {
    value: String,
    algo: u8,
}

fn parse_curseforge_loader(id: &str) -> (ModLoader, Option<String>) {
    if let Some(version) = id.strip_prefix("forge-") {
        (ModLoader::Forge, Some(version.to_string()))
    } else if let Some(version) = id.strip_prefix("fabric-") {
        (ModLoader::Fabric, Some(version.to_string()))
    } else if let Some(version) = id.strip_prefix("neoforge-") {
        (ModLoader::NeoForge, Some(version.to_string()))
    } else if let Some(version) = id.strip_prefix("quilt-") {
        (ModLoader::Quilt, Some(version.to_string()))
    } else {
        (ModLoader::Vanilla, None)
    }
}

async fn resolve_curseforge_file(
    entry: &CurseForgePackFile,
) -> Option<ManifestFile> {
    let meta_url = format!(
        "https://api.curse.tools/v1/cf/mods/{}/files/{}",
        entry.project_id, entry.file_id
    );

    let data = SOURCES_CLIENT
        .get(&meta_url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()
        .filter(|resp| resp.status().is_success())?
        .json::<CurseToolsFileResponse>()
        .await
        .ok()?
        .data;

    let raw_name = data
        .file_name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            format!("cf-{}-{}.jar", entry.project_id, entry.file_id)
        });
    let safe_name = raw_name.replace(['\\', '/'], "_");

    let folder = if safe_name.to_ascii_lowercase().ends_with(".zip") {
        "resourcepacks"
    } else {
        "mods"
    };
    let rel_path =
        SafeRelativeUtf8UnixPathBuf::try_from(format!("{folder}/{safe_name}"))
            .ok()?;

    // CurseForge hash algo 1 = SHA-1.
    let sha1 = data
        .hashes
        .into_iter()
        .find(|hash| hash.algo == 1)
        .map(|hash| hash.value.trim().to_ascii_lowercase())
        .filter(|value| value.len() == 40);

    let sha1 = sha1?;

    let download_url = data
        .download_url
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty());

    Some(ManifestFile {
        path: rel_path,
        sha512: None,
        sha1: Some(sha1),
        file_size: data.file_length.unwrap_or(0),
        side: FileSide::Both,
        sources: vec![FileSource::Curseforge {
            project_id: entry.project_id,
            file_id: entry.file_id,
            url: download_url,
            filename: Some(safe_name),
        }],
        cas: true,
        env: BTreeMap::new(),
    })
}

async fn load_curseforge_zip(
    input_path: &Path,
) -> Result<(FewrinthManifest, Option<String>)> {
    let path_clone = input_path.to_path_buf();
    let cf_manifest = tokio::task::spawn_blocking(
        move || -> Result<CurseForgePackManifest> {
            use std::io::Read;

            let file = std::fs::File::open(&path_clone)?;
            let mut archive = zip::ZipArchive::new(file).map_err(|error| {
                ErrorKind::InputError(format!(
                    "{} is not a valid CurseForge .zip archive: {error}",
                    path_clone.display()
                ))
            })?;

            let mut entry =
                archive.by_name(CURSEFORGE_MANIFEST_FILE).map_err(|_| {
                    ErrorKind::InputError(format!(
                        "Archive is missing {CURSEFORGE_MANIFEST_FILE}"
                    ))
                })?;

            let mut text = String::new();
            entry.read_to_string(&mut text)?;
            serde_json::from_str(&text).map_err(|error| {
                ErrorKind::InputError(format!(
                    "Invalid CurseForge manifest.json: {error}"
                ))
                .into()
            })
        },
    )
    .await??;

    let selected_loader = cf_manifest
        .minecraft
        .mod_loaders
        .iter()
        .find(|loader| loader.primary)
        .or_else(|| cf_manifest.minecraft.mod_loaders.first())
        .map(|loader| parse_curseforge_loader(&loader.id))
        .unwrap_or((ModLoader::Vanilla, None));

    let required_files: Vec<CurseForgePackFile> = cf_manifest
        .files
        .into_iter()
        .filter(|file| file.required)
        .collect();

    let resolved: Vec<ManifestFile> = stream::iter(required_files)
        .map(|entry| async move { resolve_curseforge_file(&entry).await })
        .buffer_unordered(12)
        .filter_map(|item| async move { item })
        .collect()
        .await;

    let manifest = FewrinthManifest {
        format_version: MANIFEST_FORMAT_VERSION,
        name: cf_manifest.name.or(cf_manifest.version),
        game_version: Some(cf_manifest.minecraft.version),
        loader: (selected_loader.0 != ModLoader::Vanilla)
            .then_some(selected_loader.0),
        loader_version: selected_loader.1,
        shared: SharedFolders::default(),
        files: resolved,
    };

    let overrides_prefix = cf_manifest
        .overrides
        .filter(|value| !value.trim().is_empty())
        .or_else(|| Some("overrides".to_string()));

    Ok((manifest, overrides_prefix))
}

async fn extract_zip_overrides(
    zip_path: &Path,
    overrides_prefix: &str,
    dest_dir: &Path,
) -> Result<usize> {
    let zip_path = zip_path.to_path_buf();
    let prefix = format!("{}/", overrides_prefix.trim_matches('/'));
    let dest_dir = dest_dir.to_path_buf();

    tokio::task::spawn_blocking(move || -> Result<usize> {
        let file = std::fs::File::open(&zip_path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut copied = 0usize;

        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let raw_name = entry.name()?.replace('\\', "/");
            let Some(relative) = raw_name.strip_prefix(&prefix) else {
                continue;
            };
            let Ok(safe_rel) =
                SafeRelativeUtf8UnixPathBuf::try_from(relative.to_string())
            else {
                continue;
            };

            let target = dest_dir.join(safe_rel.as_str());
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
            copied += 1;
        }

        Ok(copied)
    })
    .await?
}

/// Imports a `.fewrinth.json`, `.mrpack`, or CurseForge `.zip` pack into a new
/// instance, streaming live download / `cf_watch` manual-download events to `on_event`.
pub async fn manifest_import_pack(
    input_path: &Path,
    instance_name: Option<String>,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> Result<ManifestImportResult> {
    let extension = input_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();

    let (mut manifest, overrides_prefix): (FewrinthManifest, Option<String>) =
        match extension.as_str() {
            "json" => {
                let bytes = fs::read(input_path).await?;
                let parsed: FewrinthManifest = serde_json::from_slice(&bytes)
                    .map_err(|error| {
                    ErrorKind::ManifestError(format!(
                        "Invalid fewrinth.json: {error}"
                    ))
                })?;
                (parsed, None)
            }
            "mrpack" => (
                manifest_import_mrpack(input_path).await?,
                Some("overrides".to_string()),
            ),
            "zip" => load_curseforge_zip(input_path).await?,
            _ => {
                return Err(ErrorKind::InputError(format!(
                    "Unsupported pack file extension '.{extension}'. Expected .json, .mrpack, or .zip"
                ))
                .into());
            }
        };

    manifest.normalize();
    manifest.validate()?;

    let fallback_name = input_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Imported Pack")
        .to_string();
    let final_name = instance_name
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .or_else(|| manifest.name.clone())
        .unwrap_or(fallback_name);

    let game_version = manifest.game_version.clone().ok_or_else(|| {
        ErrorKind::ManifestError(
            "Manifest does not specify a Minecraft gameVersion".to_string(),
        )
    })?;
    let loader = manifest.loader.unwrap_or(ModLoader::Vanilla);
    let loader_version = manifest.loader_version.clone();

    let job = crate::install::create_instance(
        final_name.clone(),
        game_version,
        loader,
        loader_version,
        None,
        None,
        InstanceLink::ImportedModpack {
            project_id: None,
            version_id: None,
            name: Some(final_name.clone()),
            version_number: None,
            filename: input_path
                .file_name()
                .map(|name| name.to_string_lossy().to_string()),
        },
    )
    .await?;

    let instance_id = job.instance_id.ok_or_else(|| {
        ErrorKind::InputError(
            "Failed to obtain instance ID for imported pack".to_string(),
        )
    })?;
    let instance_dir: PathBuf = instance::get_full_path(&instance_id).await?;

    let overrides_copied = if let Some(prefix) = overrides_prefix {
        extract_zip_overrides(input_path, &prefix, &instance_dir).await?
    } else {
        0
    };

    manifest.name = Some(final_name.clone());
    manifest.save(&instance_dir).await?;

    let state = State::get().await?;
    let store = CasStore::new(&state.directories.caches_dir());
    let opts = ApplyOpts::default();

    let report = apply_manifest(
        &store,
        &instance_dir,
        &manifest,
        &opts,
        &state.fetch_semaphore,
        cancel,
        on_event,
    )
    .await?;

    if !report.resolved_hashes.is_empty()
        && manifest.enrich_hashes(&report.resolved_hashes) > 0
    {
        let _ = manifest.save(&instance_dir).await;
    }

    let _ = instance::sync_content_files(&instance_id).await;

    Ok(ManifestImportResult {
        instance_id,
        instance_name: final_name,
        report,
        overrides_copied,
    })
}
