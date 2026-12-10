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

const DOWNLOAD_SETTINGS_FILENAME: &str = "download_settings.json";
const REMOTE_MANIFEST_FILENAME: &str = ".fewrinth-remote.json";
const MAX_CONFIG_FILE_BYTES: u64 = 2 * 1024 * 1024;
const CONFIG_ALLOWED_EXTENSIONS: &[&str] = &[
    "toml",
    "json",
    "json5",
    "properties",
    "cfg",
    "conf",
    "yaml",
    "yml",
    "txt",
    "ini",
    "snbt",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadPreferences {
    /// Global bandwidth limit in MB/s (`0.0` = unlimited).
    pub bandwidth_limit_mbps: f64,
    pub pause_while_playing: bool,
    pub auto_clear_completed: bool,
    pub show_speed_in_titlebar: bool,
    pub show_speed_graph: bool,
    pub show_eta: bool,
    pub show_bytes: bool,
}

impl Default for DownloadPreferences {
    fn default() -> Self {
        Self {
            bandwidth_limit_mbps: 0.0,
            pause_while_playing: false,
            auto_clear_completed: false,
            show_speed_in_titlebar: true,
            show_speed_graph: true,
            show_eta: true,
            show_bytes: true,
        }
    }
}

fn download_prefs_path(config_dir: &Path) -> PathBuf {
    config_dir.join(DOWNLOAD_SETTINGS_FILENAME)
}

fn apply_bandwidth_limit(prefs: &DownloadPreferences) {
    let mbps = if prefs.bandwidth_limit_mbps.is_finite()
        && prefs.bandwidth_limit_mbps > 0.0
    {
        prefs.bandwidth_limit_mbps.min(10_000.0)
    } else {
        0.0
    };
    let bps = (mbps * 1024.0 * 1024.0) as u64;
    crate::util::fetch::set_download_bandwidth_limit_bps(bps);
}

/// Loads saved download preferences synchronously at startup to arm the bandwidth cap.
pub fn init_download_preferences_from_dir(config_dir: &Path) {
    let path = download_prefs_path(config_dir);
    if let Ok(raw) = std::fs::read_to_string(path)
        && let Ok(prefs) = serde_json::from_str::<DownloadPreferences>(&raw)
    {
        apply_bandwidth_limit(&prefs);
    }
}

pub async fn get_download_preferences() -> Result<DownloadPreferences> {
    let state = State::get().await?;
    let path = download_prefs_path(&state.directories.config_dir);
    let prefs = match fs::read_to_string(path).await {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => DownloadPreferences::default(),
    };
    apply_bandwidth_limit(&prefs);
    Ok(prefs)
}

pub async fn set_download_preferences(
    mut prefs: DownloadPreferences,
) -> Result<DownloadPreferences> {
    if !prefs.bandwidth_limit_mbps.is_finite()
        || prefs.bandwidth_limit_mbps < 0.0
    {
        prefs.bandwidth_limit_mbps = 0.0;
    }
    let state = State::get().await?;
    let path = download_prefs_path(&state.directories.config_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).await?;
    }
    let data = serde_json::to_vec_pretty(&prefs)?;
    fs::write(path, data).await?;
    apply_bandwidth_limit(&prefs);
    Ok(prefs)
}

/// Translates short UI/news strings into `target_lang` (e.g. `"ru"`) with disk caching.
pub async fn translate_texts(
    texts: Vec<String>,
    target_lang: String,
) -> Result<Vec<String>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let lang: String = target_lang
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("en")
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();

    if lang.is_empty() || lang == "en" {
        return Ok(texts);
    }

    let state = State::get().await?;
    let cache_path = state
        .directories
        .caches_dir()
        .join(format!("news_translations_{lang}.json"));
    let mut cache: std::collections::HashMap<String, String> =
        match fs::read_to_string(&cache_path).await {
            Ok(raw) => serde_json::from_str::<
                std::collections::HashMap<String, String>,
            >(&raw)
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, v)| is_valid_translation_value(v))
            .collect(),
            Err(_) => std::collections::HashMap::new(),
        };

    let missing: Vec<String> = texts
        .iter()
        .filter(|t| !t.trim().is_empty() && !cache.contains_key(*t))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let mut dirty = false;
    if !missing.is_empty() {
        let lang_ref = lang.clone();
        let fetched: Vec<(String, Option<String>)> = stream::iter(missing)
            .map(|original| {
                let tl = lang_ref.clone();
                async move {
                    let translated =
                        translate_single_text(&original, &tl).await;
                    (original, translated)
                }
            })
            .buffer_unordered(2)
            .collect()
            .await;

        for (original, translated) in fetched {
            if let Some(value) = translated
                && is_valid_translation_value(&value)
            {
                cache.insert(original, value);
                dirty = true;
            }
        }
    }

    if dirty {
        if cache.len() > 2000 {
            let excess = cache.len() - 1500;
            let keys: Vec<String> =
                cache.keys().take(excess).cloned().collect();
            for k in keys {
                cache.remove(&k);
            }
        }
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent).await;
        }
        if let Ok(bytes) = serde_json::to_vec(&cache) {
            let _ = fs::write(&cache_path, bytes).await;
        }
    }

    Ok(texts
        .into_iter()
        .map(|text| cache.get(&text).cloned().unwrap_or(text))
        .collect())
}

fn is_valid_translation_value(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    let upper = trimmed.to_ascii_uppercase();
    !(upper.contains("MYMEMORY WARNING")
        || upper.contains("PLEASE SELECT TWO DISTINCT LANGUAGES")
        || upper.contains("QUERY LENGTH LIMIT")
        || upper.contains("INVALID LANGUAGE PAIR"))
}

fn decode_basic_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

fn parse_mymemory_response(val: &serde_json::Value) -> Option<String> {
    let status_ok = match val.get("responseStatus") {
        Some(serde_json::Value::Number(n)) => n.as_u64() == Some(200),
        Some(serde_json::Value::String(s)) => s.trim() == "200",
        _ => false,
    };
    if !status_ok {
        return None;
    }
    let raw = val
        .get("responseData")
        .and_then(|d| d.get("translatedText"))
        .and_then(|v| v.as_str())?;
    let decoded = decode_basic_html_entities(raw.trim());
    if is_valid_translation_value(&decoded) {
        Some(decoded)
    } else {
        None
    }
}

fn parse_google_translate_response(val: &serde_json::Value) -> Option<String> {
    let segments = val.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in segments {
        if let Some(part) = seg.get(0).and_then(|v| v.as_str()) {
            out.push_str(part);
        }
    }
    let trimmed = out.trim();
    if is_valid_translation_value(trimmed) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

async fn translate_via_mymemory(
    text: &str,
    target_lang: &str,
) -> Option<String> {
    if text.len() > 480 {
        return None;
    }
    let langpair = format!("en|{target_lang}");
    let resp = SOURCES_CLIENT
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", text), ("langpair", langpair.as_str())])
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    parse_mymemory_response(&val)
}

async fn translate_via_google(text: &str, target_lang: &str) -> Option<String> {
    let resp = SOURCES_CLIENT
        .get("https://translate.googleapis.com/translate_a/single")
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .query(&[
            ("client", "gtx"),
            ("sl", "en"),
            ("tl", target_lang),
            ("dt", "t"),
            ("q", text),
        ])
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    parse_google_translate_response(&val)
}

async fn translate_single_text(
    text: &str,
    target_lang: &str,
) -> Option<String> {
    if let Some(translated) = translate_via_mymemory(text, target_lang).await {
        return Some(translated);
    }
    translate_via_google(text, target_lang).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFileEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: Option<i64>,
    pub has_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFileContent {
    pub path: String,
    pub content: String,
    pub size: u64,
    pub has_backup: bool,
}

fn validate_config_rel_path(
    rel_path: &str,
) -> Result<SafeRelativeUtf8UnixPathBuf> {
    let safe =
        SafeRelativeUtf8UnixPathBuf::try_from(rel_path.replace('\\', "/"))
            .map_err(|err| {
                ErrorKind::InputError(format!("Unsafe config path: {err}"))
            })?;
    if !safe.as_str().starts_with("config/") || safe.as_str().ends_with(".bak")
    {
        return Err(ErrorKind::InputError(format!(
            "Path '{rel_path}' is outside the editable config/ directory"
        ))
        .into());
    }
    Ok(safe)
}

fn backup_path_for(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

pub async fn config_list_files(
    instance_id: &str,
) -> Result<Vec<ConfigFileEntry>> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    let config_dir = instance_dir.join("config");
    if !config_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut entries_out = Vec::new();
    let mut walker = async_walkdir::WalkDir::new(&config_dir);
    while let Some(Ok(entry)) = walker.next().await {
        if entries_out.len() >= 1000 {
            break;
        }
        let Ok(ft) = entry.file_type().await else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !CONFIG_ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(&instance_dir) else {
            continue;
        };
        let meta = entry.metadata().await.ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        if size > MAX_CONFIG_FILE_BYTES {
            continue;
        }
        let modified = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        let rel_unix = rel.to_string_lossy().replace('\\', "/");
        let name = rel_unix
            .strip_prefix("config/")
            .unwrap_or(&rel_unix)
            .to_string();
        let has_backup = backup_path_for(&path).is_file();

        entries_out.push(ConfigFileEntry {
            path: rel_unix,
            name,
            size,
            modified,
            has_backup,
        });
    }

    entries_out
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(entries_out)
}

pub async fn config_read_file(
    instance_id: &str,
    rel_path: &str,
) -> Result<ConfigFileContent> {
    let safe = validate_config_rel_path(rel_path)?;
    let instance_dir = instance::get_full_path(instance_id).await?;
    let full = instance_dir.join(safe.as_str());
    let meta = fs::metadata(&full).await?;
    if meta.len() > MAX_CONFIG_FILE_BYTES {
        return Err(ErrorKind::InputError(
            "Config file is larger than 2 MB limit".to_string(),
        )
        .into());
    }
    let bytes = fs::read(&full).await?;
    let content = String::from_utf8(bytes).map_err(|_| {
        ErrorKind::InputError("Config file is not valid UTF-8 text".to_string())
    })?;
    Ok(ConfigFileContent {
        path: safe.as_str().to_string(),
        size: content.len() as u64,
        has_backup: backup_path_for(&full).is_file(),
        content,
    })
}

pub async fn config_save_file(
    instance_id: &str,
    rel_path: &str,
    content: String,
) -> Result<ConfigFileContent> {
    let safe = validate_config_rel_path(rel_path)?;
    let instance_dir = instance::get_full_path(instance_id).await?;
    let full = instance_dir.join(safe.as_str());
    let backup = backup_path_for(&full);
    if full.is_file() && !backup.exists() {
        let _ = fs::copy(&full, &backup).await;
    }
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).await?;
    }
    fs::write(&full, content.as_bytes()).await?;
    Ok(ConfigFileContent {
        path: safe.as_str().to_string(),
        size: content.len() as u64,
        has_backup: backup.is_file(),
        content,
    })
}

pub async fn config_revert_file(
    instance_id: &str,
    rel_path: &str,
) -> Result<ConfigFileContent> {
    let safe = validate_config_rel_path(rel_path)?;
    let instance_dir = instance::get_full_path(instance_id).await?;
    let full = instance_dir.join(safe.as_str());
    let backup = backup_path_for(&full);
    if !backup.is_file() {
        return Err(ErrorKind::InputError(
            "No backup file exists for this config".to_string(),
        )
        .into());
    }
    let bytes = fs::read(&backup).await?;
    fs::write(&full, &bytes).await?;
    let _ = fs::remove_file(&backup).await;
    let content = String::from_utf8_lossy(&bytes).into_owned();
    Ok(ConfigFileContent {
        path: safe.as_str().to_string(),
        size: content.len() as u64,
        has_backup: false,
        content,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteManifestConfig {
    pub url: String,
    #[serde(default)]
    pub auto_check: bool,
    #[serde(default)]
    pub last_checked: Option<i64>,
    #[serde(default)]
    pub last_synced: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteManifestDiff {
    pub url: String,
    pub remote_name: Option<String>,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub updated: Vec<String>,
    pub unchanged_count: usize,
    pub total_remote_files: usize,
}

fn validate_remote_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(ErrorKind::InputError(
            "Remote manifest URL must start with https:// or http://"
                .to_string(),
        )
        .into());
    }
    Ok(trimmed.to_string())
}

async fn load_remote_config(
    instance_dir: &Path,
) -> Option<RemoteManifestConfig> {
    let raw = fs::read_to_string(instance_dir.join(REMOTE_MANIFEST_FILENAME))
        .await
        .ok()?;
    serde_json::from_str(&raw).ok()
}

async fn save_remote_config(
    instance_dir: &Path,
    cfg: &RemoteManifestConfig,
) -> Result<()> {
    let data = serde_json::to_vec_pretty(cfg)?;
    fs::write(instance_dir.join(REMOTE_MANIFEST_FILENAME), data).await?;
    Ok(())
}

async fn fetch_remote_manifest(url: &str) -> Result<FewrinthManifest> {
    let resp = SOURCES_CLIENT
        .get(url)
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|err| {
            ErrorKind::InputError(format!(
                "Failed to fetch remote manifest: {err}"
            ))
        })?;
    if !resp.status().is_success() {
        return Err(ErrorKind::InputError(format!(
            "Remote manifest URL returned HTTP {}",
            resp.status().as_u16()
        ))
        .into());
    }
    let bytes = resp.bytes().await.map_err(|err| {
        ErrorKind::InputError(format!("Failed to read remote manifest: {err}"))
    })?;
    let mut manifest: FewrinthManifest = serde_json::from_slice(&bytes)
        .map_err(|err| {
            ErrorKind::ManifestError(format!(
                "Remote URL does not contain a valid fewrinth.json: {err}"
            ))
        })?;
    manifest.normalize();
    manifest.validate()?;
    Ok(manifest)
}

pub async fn manifest_get_remote(
    instance_id: &str,
) -> Result<Option<RemoteManifestConfig>> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    Ok(load_remote_config(&instance_dir).await)
}

pub async fn manifest_set_remote(
    instance_id: &str,
    url: Option<String>,
    auto_check: bool,
) -> Result<Option<RemoteManifestConfig>> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    let path = instance_dir.join(REMOTE_MANIFEST_FILENAME);
    let cleaned = url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    match cleaned {
        Some(raw_url) => {
            let valid_url = validate_remote_url(&raw_url)?;
            let prev = load_remote_config(&instance_dir).await;
            let cfg = RemoteManifestConfig {
                url: valid_url,
                auto_check,
                last_checked: prev.as_ref().and_then(|p| p.last_checked),
                last_synced: prev.as_ref().and_then(|p| p.last_synced),
            };
            save_remote_config(&instance_dir, &cfg).await?;
            Ok(Some(cfg))
        }
        None => {
            if path.exists() {
                let _ = fs::remove_file(path).await;
            }
            Ok(None)
        }
    }
}

pub async fn manifest_check_remote_update(
    instance_id: &str,
    url_override: Option<String>,
) -> Result<RemoteManifestDiff> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    let existing_cfg = load_remote_config(&instance_dir).await;
    let url =
        match url_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            Some(u) => validate_remote_url(&u)?,
            None => existing_cfg.as_ref().map(|c| c.url.clone()).ok_or_else(
                || {
                    ErrorKind::InputError(
                    "No remote fewrinth.json URL configured for this instance"
                        .to_string(),
                )
                },
            )?,
        };

    let remote = fetch_remote_manifest(&url).await?;
    let local = match FewrinthManifest::load(&instance_dir).await? {
        Some(m) => m,
        None => manifest_generate_for_instance(instance_id, false).await?.0,
    };

    let local_map: BTreeMap<String, &ManifestFile> = local
        .files
        .iter()
        .map(|f| (canonical_path_key(&f.path).to_ascii_lowercase(), f))
        .collect();
    let remote_map: BTreeMap<String, &ManifestFile> = remote
        .files
        .iter()
        .map(|f| (canonical_path_key(&f.path).to_ascii_lowercase(), f))
        .collect();

    let mut added = Vec::new();
    let mut updated = Vec::new();
    let mut removed = Vec::new();
    let mut unchanged_count = 0usize;

    for (key, rfile) in &remote_map {
        match local_map.get(key) {
            None => added.push(rfile.path.as_str().to_string()),
            Some(lfile) => {
                let same_sha512 =
                    rfile.sha512.is_some() && rfile.sha512 == lfile.sha512;
                let same_sha1 =
                    rfile.sha1.is_some() && rfile.sha1 == lfile.sha1;
                let same_size = rfile.sha512.is_none()
                    && rfile.sha1.is_none()
                    && rfile.file_size == lfile.file_size;
                if same_sha512 || same_sha1 || same_size {
                    unchanged_count += 1;
                } else {
                    updated.push(rfile.path.as_str().to_string());
                }
            }
        }
    }

    for (key, lfile) in &local_map {
        if !remote_map.contains_key(key) {
            removed.push(lfile.path.as_str().to_string());
        }
    }

    if let Some(mut cfg) = existing_cfg {
        cfg.last_checked = Some(chrono::Utc::now().timestamp());
        let _ = save_remote_config(&instance_dir, &cfg).await;
    }

    Ok(RemoteManifestDiff {
        url,
        remote_name: remote.name,
        game_version: remote.game_version,
        loader: remote.loader.map(|l| l.as_str().to_string()),
        added,
        removed,
        updated,
        unchanged_count,
        total_remote_files: remote.files.len(),
    })
}

pub async fn manifest_pull_remote(
    instance_id: &str,
    url_override: Option<String>,
    overwrite_non_cas: bool,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> Result<ApplyReport> {
    let instance_dir = instance::get_full_path(instance_id).await?;
    let existing_cfg = load_remote_config(&instance_dir).await;
    let url =
        match url_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            Some(u) => validate_remote_url(&u)?,
            None => existing_cfg.as_ref().map(|c| c.url.clone()).ok_or_else(
                || {
                    ErrorKind::InputError(
                    "No remote fewrinth.json URL configured for this instance"
                        .to_string(),
                )
                },
            )?,
        };

    let remote = fetch_remote_manifest(&url).await?;
    let previous = FewrinthManifest::load(&instance_dir).await.ok().flatten();

    // Remove CAS-managed files that were explicitly dropped from the previous manifest.
    if let Some(prev_manifest) = previous {
        let remote_keys: HashSet<String> = remote
            .files
            .iter()
            .map(|f| canonical_path_key(&f.path).to_ascii_lowercase())
            .collect();
        for old_file in prev_manifest.files {
            if !old_file.uses_cas() {
                continue;
            }
            let key = canonical_path_key(&old_file.path).to_ascii_lowercase();
            if !remote_keys.contains(&key) {
                let target = instance_dir.join(old_file.path.as_str());
                if target.is_file() {
                    let _ = fs::remove_file(target).await;
                }
            }
        }
    }

    remote.save(&instance_dir).await?;

    let report = manifest_sync_for_instance(
        instance_id,
        SyncOptions {
            overwrite_non_cas,
            ..Default::default()
        },
        cancel,
        on_event,
    )
    .await?;

    let now = chrono::Utc::now().timestamp();
    let cfg = RemoteManifestConfig {
        url,
        auto_check: existing_cfg.map(|c| c.auto_check).unwrap_or(false),
        last_checked: Some(now),
        last_synced: Some(now),
    };
    let _ = save_remote_config(&instance_dir, &cfg).await;

    Ok(report)
}

pub async fn manifest_import_from_url(
    url: String,
    instance_name: Option<String>,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> Result<ManifestImportResult> {
    let valid_url = validate_remote_url(&url)?;
    let manifest = fetch_remote_manifest(&valid_url).await?;
    let json = manifest.to_json_string()?;

    let tmp_dir = tempfile::tempdir()?;
    let tmp_path = tmp_dir.path().join("fewrinth.json");
    fs::write(&tmp_path, json.as_bytes()).await?;

    let result =
        manifest_import_pack(&tmp_path, instance_name, cancel, on_event)
            .await?;

    if let Ok(instance_dir) = instance::get_full_path(&result.instance_id).await
    {
        let now = chrono::Utc::now().timestamp();
        let cfg = RemoteManifestConfig {
            url: valid_url,
            auto_check: true,
            last_checked: Some(now),
            last_synced: Some(now),
        };
        let _ = save_remote_config(&instance_dir, &cfg).await;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mymemory_numeric_and_string_status() {
        let numeric = serde_json::json!({
            "responseStatus": 200,
            "responseData": {
                "translatedText": "Песочница: более безопасный способ &amp; защита"
            }
        });
        assert_eq!(
            parse_mymemory_response(&numeric).as_deref(),
            Some("Песочница: более безопасный способ & защита")
        );

        let string_status = serde_json::json!({
            "responseStatus": "200",
            "responseData": { "translatedText": "Привет" }
        });
        assert_eq!(
            parse_mymemory_response(&string_status).as_deref(),
            Some("Привет")
        );
    }

    #[test]
    fn rejects_mymemory_warnings_and_errors() {
        let warning = serde_json::json!({
            "responseStatus": 200,
            "responseData": {
                "translatedText": "MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS"
            }
        });
        assert_eq!(parse_mymemory_response(&warning), None);

        let forbidden = serde_json::json!({
            "responseStatus": 403,
            "responseData": { "translatedText": "Something" }
        });
        assert_eq!(parse_mymemory_response(&forbidden), None);
    }

    #[test]
    fn parses_google_translate_segments() {
        let payload = serde_json::json!([
            [["Привет, ", "Hello, "], ["мир!", "world!"]],
            null,
            "en"
        ]);
        assert_eq!(
            parse_google_translate_response(&payload).as_deref(),
            Some("Привет, мир!")
        );
    }
}
