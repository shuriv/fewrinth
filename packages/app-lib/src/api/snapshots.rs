//! Full-instance snapshots and restore support.

use crate::api::instance;
use crate::event::InstancePayloadType;
use crate::event::emit::emit_instance;
use crate::state::{DirectoryInfo, InstanceMetadata, State};
use crate::util::io;
use crate::{ErrorKind, Result};
use async_walkdir::WalkDir;
use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use chrono::{DateTime, Local, Utc};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use tokio::fs::File;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt};
use tokio_util::compat::{
    FuturesAsyncReadCompatExt, FuturesAsyncWriteCompatExt,
};
use uuid::Uuid;

const MAX_SNAPSHOT_UNCOMPRESSED_BYTES: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub created: DateTime<Utc>,
    pub size: u64,
    #[serde(default)]
    pub auto: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SnapshotPolicy {
    pub enabled: bool,
    pub before_launch: bool,
    pub interval_days: u32,
    pub max_keep: usize,
}

impl Default for SnapshotPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            before_launch: false,
            interval_days: 0,
            max_keep: 5,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPolicyView {
    pub effective: SnapshotPolicy,
    pub has_override: bool,
    pub global: SnapshotPolicy,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct SnapshotPolicyStore {
    global: SnapshotPolicy,
    overrides: HashMap<String, SnapshotPolicy>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SnapshotRestore {
    pub restored: Snapshot,
    pub safety_backup: Option<Snapshot>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SnapshotPrune {
    pub deleted: usize,
    pub freed_bytes: u64,
}

async fn resolve_instance(instance_id: &str) -> Result<InstanceMetadata> {
    instance::get(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string()).into()
    })
}

/// Returns the directory where snapshots for an instance are stored.
///
/// Snapshots are kept outside the instance directory so restoring an instance
/// does not remove the snapshots themselves.
fn snapshots_dir(config_dir: &Path, instance_path: &str) -> PathBuf {
    let safe_key: String = instance_path
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric()
                || character == '-'
                || character == '_'
                || character == ' '
            {
                character
            } else {
                '_'
            }
        })
        .collect();

    let safe_key = if !instance_path.is_ascii() || safe_key.trim().is_empty() {
        let hash: String = Sha256::digest(instance_path.as_bytes())
            .iter()
            .take(4)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let prefix = if safe_key.trim().is_empty() {
            "instance"
        } else {
            safe_key.trim()
        };
        format!("{prefix}-{hash}")
    } else {
        safe_key
    };

    config_dir.join("snapshots").join(safe_key)
}

fn default_name() -> String {
    format!("Snapshot {}", Local::now().format("%b %d, %Y %H:%M"))
}

fn normalize_name(name: Option<String>) -> String {
    let name = name
        .unwrap_or_default()
        .trim()
        .chars()
        .take(80)
        .collect::<String>();

    if name.is_empty() {
        default_name()
    } else {
        name
    }
}

fn validate_id(id: &str) -> Result<()> {
    if id.is_empty()
        || !id.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || character == '-'
                || character == '_'
        })
    {
        return Err(
            ErrorKind::InputError("Invalid snapshot ID".to_string()).into()
        );
    }

    Ok(())
}

fn is_ignored(relative: &Path) -> bool {
    if relative
        .file_name()
        .is_some_and(|name| name == "session.lock")
    {
        return true;
    }

    let Some(Component::Normal(first)) = relative.components().next() else {
        return false;
    };

    matches!(
        first.to_string_lossy().as_ref(),
        "logs" | "crash-reports" | "backups" | ".cache" | ".git"
    )
}

/// Jars, images, audio, and region files are already compressed, so running
/// them through Deflate again just burns CPU for little or no size win.
fn compression_for(path: &Path) -> Compression {
    let already_compressed = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| {
            matches!(
                extension.as_str(),
                "jar"
                    | "zip"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
                    | "ogg"
                    | "mp3"
                    | "m4a"
                    | "mca"
                    | "mcr"
                    | "gz"
                    | "xz"
                    | "zst"
                    | "7z"
                    | "rar"
                    | "lzma"
                    | "br"
            )
        });

    if already_compressed {
        Compression::Stored
    } else {
        Compression::Deflate
    }
}

async fn write_metadata(dir: &Path, snapshot: &Snapshot) -> Result<()> {
    let data = serde_json::to_vec_pretty(snapshot)?;
    io::write(dir.join(format!("{}.json", snapshot.id)), data).await?;
    Ok(())
}

async fn create_archive(instance: &Path, archive_path: &Path) -> Result<()> {
    let writer = File::create(archive_path).await?;
    let mut writer = ZipFileWriter::with_tokio(writer);
    let mut walker = WalkDir::new(instance);

    while let Some(entry) = walker.next().await {
        let entry = entry.map_err(|error| {
            ErrorKind::FSError(format!("Failed to scan instance: {error}"))
        })?;

        if !entry.file_type().await?.is_file() {
            continue;
        }

        let entry_path = entry.path();
        let relative = entry_path.strip_prefix(instance)?;
        if is_ignored(relative) {
            continue;
        }

        let zip_filename = relative.to_string_lossy().replace('\\', "/");
        let mut source = File::open(&entry_path).await?;
        let mut stream = writer
            .write_entry_stream(
                ZipEntryBuilder::new(
                    zip_filename.into(),
                    compression_for(relative),
                )
                .build(),
            )
            .await?
            .compat_write();

        tokio::io::copy(&mut source, &mut stream).await?;
        stream.into_inner().close().await?;
    }

    writer.close().await?;
    Ok(())
}

pub async fn create(
    instance_id: &str,
    name: Option<String>,
) -> Result<Snapshot> {
    create_with_kind(instance_id, name, false).await
}

pub async fn create_with_kind(
    instance_id: &str,
    name: Option<String>,
    auto: bool,
) -> Result<Snapshot> {
    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let instance_dir = instance::get_full_path(instance_id).await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    io::create_dir_all(&dir).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let id =
        format!("{}-{}", Local::now().format("%Y%m%d-%H%M%S"), &suffix[..8]);
    let tmp_path = dir.join(format!("{id}.zip.tmp"));
    let archive_path = dir.join(format!("{id}.zip"));

    if let Err(error) = create_archive(&instance_dir, &tmp_path).await {
        let _ = io::remove_file(&tmp_path).await;
        return Err(error);
    }

    if let Err(error) = tokio::fs::rename(&tmp_path, &archive_path).await {
        let _ = io::remove_file(&tmp_path).await;
        return Err(error.into());
    }

    let snapshot = Snapshot {
        id,
        name: normalize_name(name),
        size: io::metadata(&archive_path).await?.len(),
        path: archive_path,
        created: Utc::now(),
        auto,
    };

    write_metadata(&dir, &snapshot).await?;
    Ok(snapshot)
}

fn policy_file_path(config_dir: &Path) -> PathBuf {
    config_dir.join("snapshots").join("policy.json")
}

async fn load_policy_store(config_dir: &Path) -> SnapshotPolicyStore {
    let path = policy_file_path(config_dir);
    io::read(&path)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

async fn save_policy_store(
    config_dir: &Path,
    store: &SnapshotPolicyStore,
) -> Result<()> {
    let path = policy_file_path(config_dir);
    if let Some(parent) = path.parent() {
        io::create_dir_all(parent).await?;
    }
    let data = serde_json::to_vec_pretty(store)?;
    io::write(path, data).await?;
    Ok(())
}

fn sanitize_policy(mut policy: SnapshotPolicy) -> SnapshotPolicy {
    policy.interval_days = policy.interval_days.min(365);
    policy.max_keep = policy.max_keep.min(100);
    policy
}

pub async fn get_policy(
    instance_id: Option<&str>,
) -> Result<SnapshotPolicyView> {
    let state = State::get().await?;
    let store = load_policy_store(&state.directories.config_dir).await;
    let override_policy =
        instance_id.and_then(|id| store.overrides.get(id).cloned());
    let has_override = override_policy.is_some();
    let effective = override_policy.unwrap_or_else(|| store.global.clone());
    Ok(SnapshotPolicyView {
        effective,
        has_override,
        global: store.global,
    })
}

pub async fn set_global_policy(
    policy: SnapshotPolicy,
) -> Result<SnapshotPolicy> {
    let state = State::get().await?;
    let policy = sanitize_policy(policy);
    let mut store = load_policy_store(&state.directories.config_dir).await;
    store.global = policy.clone();
    save_policy_store(&state.directories.config_dir, &store).await?;
    Ok(policy)
}

pub async fn set_instance_policy(
    instance_id: &str,
    policy: Option<SnapshotPolicy>,
) -> Result<SnapshotPolicyView> {
    let _ = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let mut store = load_policy_store(&state.directories.config_dir).await;
    match policy {
        Some(policy) => {
            store
                .overrides
                .insert(instance_id.to_string(), sanitize_policy(policy));
        }
        None => {
            store.overrides.remove(instance_id);
        }
    }
    save_policy_store(&state.directories.config_dir, &store).await?;
    get_policy(Some(instance_id)).await
}

/// Deletes automatic snapshots beyond the newest `keep`, leaving manual
/// user snapshots intact.
pub async fn prune_auto(
    instance_id: &str,
    keep: usize,
) -> Result<SnapshotPrune> {
    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    let snapshots = list(instance_id).await?;

    let mut deleted = 0usize;
    let mut freed_bytes = 0u64;

    for snapshot in snapshots.into_iter().filter(|s| s.auto).skip(keep) {
        let archive_path = dir.join(format!("{}.zip", snapshot.id));
        if archive_path.exists() {
            io::remove_file(&archive_path).await?;
            freed_bytes += snapshot.size;
            deleted += 1;
        }
        let _ =
            io::remove_file(dir.join(format!("{}.json", snapshot.id))).await;
    }

    Ok(SnapshotPrune {
        deleted,
        freed_bytes,
    })
}

fn should_create_scheduled_snapshot(
    policy: &SnapshotPolicy,
    existing: &[Snapshot],
    now: DateTime<Utc>,
) -> bool {
    if !policy.enabled {
        return false;
    }
    if policy.before_launch {
        return true;
    }
    if policy.interval_days == 0 {
        return false;
    }
    let last_auto = existing
        .iter()
        .filter(|snapshot| snapshot.auto)
        .map(|snapshot| snapshot.created)
        .max();
    match last_auto {
        None => true,
        Some(last) => {
            now.signed_duration_since(last)
                >= chrono::Duration::days(i64::from(policy.interval_days))
        }
    }
}

/// Evaluates the auto-snapshot policy for an instance before launch.
/// Creates an automatic snapshot when due and enforces retention limits on
/// automatic snapshots.
pub async fn maybe_create_auto_snapshot(
    instance_id: &str,
) -> Result<Option<Snapshot>> {
    let view = get_policy(Some(instance_id)).await?;
    let policy = view.effective;
    if !policy.enabled {
        return Ok(None);
    }

    let existing = list(instance_id).await?;
    if !should_create_scheduled_snapshot(&policy, &existing, Utc::now()) {
        return Ok(None);
    }

    let label =
        format!("Auto backup {}", Local::now().format("%b %d, %Y %H:%M"));
    let snapshot = create_with_kind(instance_id, Some(label), true).await?;

    if policy.max_keep > 0 {
        let _ = prune_auto(instance_id, policy.max_keep).await;
    }

    Ok(Some(snapshot))
}

pub async fn list(instance_id: &str) -> Result<Vec<Snapshot>> {
    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);

    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut entries = io::read_dir(&dir).await?;
    let mut snapshots = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str())
            != Some("zip")
        {
            continue;
        }

        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_string();

        if id.is_empty() {
            continue;
        }

        let metadata_path = dir.join(format!("{id}.json"));
        let metadata = io::read(&metadata_path)
            .await
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok());

        let file_metadata = io::metadata(&path).await?;
        let mut snapshot = metadata.unwrap_or_else(|| {
            let created = file_metadata
                .modified()
                .map(DateTime::<Utc>::from)
                .unwrap_or_else(|_| Utc::now());

            Snapshot {
                id: id.clone(),
                name: id.clone(),
                path: path.clone(),
                created,
                size: file_metadata.len(),
                auto: false,
            }
        });

        // Keep the metadata in sync with the actual archive on disk.
        snapshot.id = id;
        snapshot.path = path;
        snapshot.size = file_metadata.len();

        snapshots.push(snapshot);
    }

    snapshots.sort_by_key(|snapshot| std::cmp::Reverse(snapshot.created));
    Ok(snapshots)
}

async fn find(instance_id: &str, id: &str) -> Result<Option<Snapshot>> {
    Ok(list(instance_id)
        .await?
        .into_iter()
        .find(|snapshot| snapshot.id == id))
}

pub async fn delete(instance_id: &str, id: &str) -> Result<()> {
    validate_id(id)?;

    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    let archive_path = dir.join(format!("{id}.zip"));

    if !archive_path.exists() {
        return Err(
            ErrorKind::InputError("Snapshot not found".to_string()).into()
        );
    }

    io::remove_file(&archive_path).await?;
    let _ = io::remove_file(dir.join(format!("{id}.json"))).await;
    Ok(())
}

pub(crate) async fn delete_all_for_path(
    instance_path: &str,
    directories: &DirectoryInfo,
) -> Result<()> {
    let dir = snapshots_dir(&directories.config_dir, instance_path);

    if dir.exists() {
        io::remove_dir_all(&dir).await?;
    }

    Ok(())
}

pub async fn delete_all(instance_id: &str) -> Result<()> {
    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    delete_all_for_path(&meta.instance.path, &state.directories).await
}

/// Deletes all but the `keep` most recent snapshots for an instance.
pub async fn prune(instance_id: &str, keep: usize) -> Result<SnapshotPrune> {
    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    let snapshots = list(instance_id).await?;

    let mut deleted = 0usize;
    let mut freed_bytes = 0u64;

    for snapshot in snapshots.into_iter().skip(keep) {
        let archive_path = dir.join(format!("{}.zip", snapshot.id));
        if archive_path.exists() {
            io::remove_file(&archive_path).await?;
            freed_bytes += snapshot.size;
            deleted += 1;
        }
        let _ =
            io::remove_file(dir.join(format!("{}.json", snapshot.id))).await;
    }

    Ok(SnapshotPrune {
        deleted,
        freed_bytes,
    })
}

fn paths_refer_to_same_target(source: &Path, destination: &Path) -> bool {
    if source == destination {
        return true;
    }

    if let (Ok(src), Ok(dst)) =
        (io::canonicalize(source), io::canonicalize(destination))
    {
        return src == dst;
    }

    if let (Ok(src_parent), Some(dst_parent), Some(src_name), Some(dst_name)) = (
        source.parent().map(io::canonicalize).transpose(),
        destination
            .parent()
            .and_then(|parent| io::canonicalize(parent).ok()),
        source.file_name(),
        destination.file_name(),
    ) && let Some(src_parent) = src_parent
        && src_parent == dst_parent
    {
        #[cfg(windows)]
        {
            return src_name
                .to_string_lossy()
                .eq_ignore_ascii_case(&dst_name.to_string_lossy());
        }
        #[cfg(not(windows))]
        {
            return src_name == dst_name;
        }
    }

    false
}

/// Copies a snapshot archive to a user-chosen location.
pub async fn export(
    instance_id: &str,
    id: &str,
    destination: &Path,
) -> Result<()> {
    validate_id(id)?;

    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    let archive_path = dir.join(format!("{id}.zip"));

    if !archive_path.exists() {
        return Err(
            ErrorKind::InputError("Snapshot not found".to_string()).into()
        );
    }

    if paths_refer_to_same_target(&archive_path, destination) {
        return Err(ErrorKind::InputError(
            "Cannot export a snapshot over itself".to_string(),
        )
        .into());
    }

    io::copy(&archive_path, destination).await?;
    Ok(())
}

/// Imports a snapshot archive from a user-chosen location.
pub async fn import(instance_id: &str, source: &Path) -> Result<Snapshot> {
    if !source.is_file() {
        return Err(ErrorKind::InputError(
            "Snapshot file not found".to_string(),
        )
        .into());
    }

    // Reject anything that is not a readable zip or contains unsafe paths before storing it.
    let reader =
        async_zip::tokio::read::fs::ZipFileReader::new(source.to_path_buf())
            .await
            .map_err(|error| {
                ErrorKind::InputError(format!(
                    "Not a valid snapshot archive: {error}"
                ))
            })?;

    let mut total_uncompressed: u64 = 0;
    for entry in reader.file().entries() {
        let filename = entry.filename().as_str().map_err(|error| {
            ErrorKind::InputError(format!(
                "Invalid snapshot entry name: {error}"
            ))
        })?;
        safe_zip_path(filename)?;
        total_uncompressed =
            total_uncompressed.saturating_add(entry.uncompressed_size());
        if total_uncompressed > MAX_SNAPSHOT_UNCOMPRESSED_BYTES {
            return Err(ErrorKind::InputError(
                "Snapshot exceeds the maximum allowed size".to_string(),
            )
            .into());
        }
    }
    drop(reader);

    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    io::create_dir_all(&dir).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let id =
        format!("{}-{}", Local::now().format("%Y%m%d-%H%M%S"), &suffix[..8]);
    let tmp_path = dir.join(format!("{id}.zip.tmp"));
    let archive_path = dir.join(format!("{id}.zip"));

    if let Err(error) = io::copy(source, &tmp_path).await {
        let _ = io::remove_file(&tmp_path).await;
        return Err(error.into());
    }

    if let Err(error) = tokio::fs::rename(&tmp_path, &archive_path).await {
        let _ = io::remove_file(&tmp_path).await;
        return Err(error.into());
    }

    let name = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Imported snapshot".to_string());

    let snapshot = Snapshot {
        id,
        name: name.chars().take(80).collect(),
        size: io::metadata(&archive_path).await?.len(),
        path: archive_path,
        created: Utc::now(),
        auto: false,
    };

    write_metadata(&dir, &snapshot).await?;
    Ok(snapshot)
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn safe_zip_path(filename: &str) -> Result<PathBuf> {
    let normalized = filename.replace('\\', "/");
    let path = Path::new(&normalized);

    if path.is_absolute() {
        return Err(ErrorKind::InputError(
            "Snapshot contains an absolute path".to_string(),
        )
        .into());
    }

    let mut safe_path = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                if is_windows_reserved_name(&part.to_string_lossy()) {
                    return Err(ErrorKind::InputError(
                        "Snapshot contains a reserved file name".to_string(),
                    )
                    .into());
                }
                safe_path.push(part);
            }
            Component::CurDir => {}
            _ => {
                return Err(ErrorKind::InputError(
                    "Snapshot contains an unsafe path".to_string(),
                )
                .into());
            }
        }
    }

    if safe_path.as_os_str().is_empty() {
        return Err(ErrorKind::InputError(
            "Snapshot contains an empty path".to_string(),
        )
        .into());
    }

    Ok(safe_path)
}

async fn extract_archive(
    archive_path: &Path,
    destination: &Path,
) -> Result<()> {
    let reader =
        async_zip::tokio::read::fs::ZipFileReader::new(archive_path).await?;
    let mut total_bytes: u64 = 0;

    for index in 0..reader.file().entries().len() {
        let entry = reader.file().entries().get(index).ok_or_else(|| {
            ErrorKind::InputError("Invalid snapshot entry".to_string())
        })?;

        let filename = entry.filename().as_str().map_err(|error| {
            ErrorKind::InputError(format!(
                "Invalid snapshot entry name: {error}"
            ))
        })?;
        let relative = safe_zip_path(filename)?;
        let output_path = destination.join(&relative);

        if !output_path.starts_with(destination) {
            return Err(ErrorKind::InputError(
                "Snapshot contains an unsafe path".to_string(),
            )
            .into());
        }

        if entry.dir()? {
            io::create_dir_all(&output_path).await?;
            continue;
        }

        if let Some(parent) = output_path.parent() {
            io::create_dir_all(parent).await?;
        }

        let remaining =
            MAX_SNAPSHOT_UNCOMPRESSED_BYTES.saturating_sub(total_bytes);
        let entry_reader = reader.reader_with_entry(index).await?.compat();
        let mut limited = entry_reader.take(remaining.saturating_add(1));
        let mut output = File::create(&output_path).await?;
        let written = tokio::io::copy(&mut limited, &mut output).await?;
        output.flush().await?;

        total_bytes = total_bytes.saturating_add(written);
        if total_bytes > MAX_SNAPSHOT_UNCOMPRESSED_BYTES {
            return Err(ErrorKind::InputError(
                "Snapshot exceeds the maximum allowed extracted size"
                    .to_string(),
            )
            .into());
        }

        let mut entry_reader = limited.into_inner().into_inner();
        if entry_reader.compute_hash() != entry.crc32() {
            return Err(ErrorKind::InputError(
                "Snapshot entry failed its integrity check".to_string(),
            )
            .into());
        }
    }

    Ok(())
}

pub async fn restore(
    instance_id: &str,
    id: &str,
    create_safety_backup: bool,
) -> Result<SnapshotRestore> {
    validate_id(id)?;

    let meta = resolve_instance(instance_id).await?;
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, &meta.instance.path);
    let archive_path = dir.join(format!("{id}.zip"));

    if !archive_path.exists() {
        return Err(
            ErrorKind::InputError("Snapshot not found".to_string()).into()
        );
    }

    if crate::state::instance_has_running_process(&meta.instance.id, &state)
        .await?
    {
        return Err(ErrorKind::InputError(
            "Close the instance before restoring a snapshot.".to_string(),
        )
        .into());
    }

    let snapshot = find(instance_id, id).await?.ok_or_else(|| {
        ErrorKind::InputError("Snapshot not found".to_string())
    })?;

    let safety_backup = if create_safety_backup {
        Some(
            create(
                instance_id,
                Some(format!(
                    "Before restore - {}",
                    Local::now().format("%Y-%m-%d %H:%M")
                )),
            )
            .await?,
        )
    } else {
        None
    };

    let instance_dir = instance::get_full_path(instance_id).await?;
    let parent = instance_dir.parent().ok_or_else(|| {
        ErrorKind::FSError("Instance has no parent directory".to_string())
    })?;

    let temp_path =
        parent.join(format!(".fewrinth-restore-{}", Uuid::new_v4()));
    if temp_path.exists() {
        io::remove_dir_all(&temp_path).await?;
    }
    io::create_dir_all(&temp_path).await?;

    if let Err(error) = extract_archive(&archive_path, &temp_path).await {
        let _ = io::remove_dir_all(&temp_path).await;
        return Err(error);
    }

    let old_path = parent.join(format!(".fewrinth-old-{}", Uuid::new_v4()));

    let synced_options_lock = state.synced_options.lock().await;
    let content_lock =
        state.instance_locks.lock_content(&meta.instance.id).await;
    let store_lock = state.content_store.files_lock.lock().await;
    let store_lease = state.content_store.lease().await;

    // The watcher holds handles to the instance directories. Stop watching
    // before the swap (which can block the rename on Windows) and register the
    // new directory afterwards.
    crate::state::instances::watcher::unwatch_instance_folder(
        &meta.instance.id,
        &meta.instance.path,
        &state.file_watcher,
        &state.directories,
    )
    .await;

    if let Err(error) = io::rename_or_move(&instance_dir, &old_path).await {
        let _ = io::remove_dir_all(&temp_path).await;
        crate::state::instances::watcher::watch_instance_folder(
            &meta.instance.id,
            &meta.instance.path,
            &state.file_watcher,
            &state.directories,
        )
        .await;
        return Err(error);
    }

    if let Err(error) = io::rename_or_move(&temp_path, &instance_dir).await {
        let _ = io::rename_or_move(&old_path, &instance_dir).await;
        let _ = io::remove_dir_all(&temp_path).await;
        crate::state::instances::watcher::watch_instance_folder(
            &meta.instance.id,
            &meta.instance.path,
            &state.file_watcher,
            &state.directories,
        )
        .await;
        return Err(error);
    }

    if let Err(error) = io::remove_dir_all(&old_path).await {
        tracing::warn!(
            "Failed to remove the old instance directory {}: {error}",
            old_path.display()
        );
    }

    crate::state::instances::watcher::watch_instance_folder(
        &meta.instance.id,
        &meta.instance.path,
        &state.file_watcher,
        &state.directories,
    )
    .await;

    drop(store_lease);
    drop(store_lock);
    drop(content_lock);
    drop(synced_options_lock);

    crate::state::instances::commands::sync_content_files(
        &meta.instance.id,
        &state,
    )
    .await?;

    if let Err(error) = instance::reconcile_screenshots(&meta.instance.id).await
    {
        tracing::warn!(
            "Failed to reconcile screenshots after restoring {}: {error}",
            meta.instance.id
        );
    }

    emit_instance(&meta.instance.id, InstancePayloadType::Synced).await?;

    Ok(SnapshotRestore {
        restored: snapshot,
        safety_backup,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_zip_paths() {
        assert!(safe_zip_path("../evil.txt").is_err());
        assert!(safe_zip_path("/etc/passwd").is_err());
        assert!(safe_zip_path("dir/../../evil.txt").is_err());
        assert!(safe_zip_path("mods/CON.jar").is_err());
        assert!(safe_zip_path("nul").is_err());
        assert!(safe_zip_path("").is_err());

        assert_eq!(
            safe_zip_path("mods/foo.jar").unwrap(),
            PathBuf::from("mods").join("foo.jar")
        );
        assert_eq!(
            safe_zip_path("dir\\sub\\file.txt").unwrap(),
            PathBuf::from("dir").join("sub").join("file.txt")
        );
    }

    #[test]
    fn distinct_non_ascii_snapshot_dirs_do_not_collide() {
        let root = Path::new("/tmp/config");
        assert_ne!(
            snapshots_dir(root, "Сборка один"),
            snapshots_dir(root, "Сборка два")
        );
        assert_eq!(
            snapshots_dir(root, "My Modpack"),
            root.join("snapshots").join("My Modpack")
        );
    }

    #[test]
    fn ignores_noise_directories() {
        assert!(is_ignored(Path::new("logs/latest.log")));
        assert!(is_ignored(Path::new("crash-reports/crash.txt")));
        assert!(is_ignored(Path::new("backups/world.zip")));
        assert!(is_ignored(Path::new(".cache/data")));
        assert!(is_ignored(Path::new("saves/world/session.lock")));

        assert!(!is_ignored(Path::new("mods/foo.jar")));
        assert!(!is_ignored(Path::new("saves/world/level.dat")));
        assert!(!is_ignored(Path::new("options.txt")));
    }

    #[test]
    fn validates_snapshot_ids() {
        assert!(validate_id("20261030-120000-deadbeef").is_ok());
        assert!(validate_id("abc_123-456").is_ok());
        assert!(validate_id("").is_err());
        assert!(validate_id("../escape").is_err());
        assert!(validate_id("with/slash").is_err());
        assert!(validate_id("with.dot").is_err());
    }

    #[test]
    fn stores_already_compressed_files_without_recompressing() {
        assert!(matches!(
            compression_for(Path::new("mods/foo.jar")),
            Compression::Stored
        ));
        assert!(matches!(
            compression_for(Path::new("icon.PNG")),
            Compression::Stored
        ));
        assert!(matches!(
            compression_for(Path::new("saves/world/r.0.0.mca")),
            Compression::Stored
        ));
        assert!(matches!(
            compression_for(Path::new("options.txt")),
            Compression::Deflate
        ));
        assert!(matches!(
            compression_for(Path::new("config/foo.json")),
            Compression::Deflate
        ));
    }

    #[tokio::test]
    async fn archive_round_trip_excludes_logs() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("instance");

        tokio::fs::create_dir_all(source.join("mods"))
            .await
            .unwrap();
        tokio::fs::create_dir_all(source.join("saves/world"))
            .await
            .unwrap();
        tokio::fs::create_dir_all(source.join("logs"))
            .await
            .unwrap();
        tokio::fs::write(source.join("mods/foo.jar"), b"mod data")
            .await
            .unwrap();
        tokio::fs::write(source.join("saves/world/level.dat"), b"level")
            .await
            .unwrap();
        tokio::fs::write(source.join("saves/world/session.lock"), b"lock")
            .await
            .unwrap();
        tokio::fs::write(source.join("logs/latest.log"), b"log")
            .await
            .unwrap();
        tokio::fs::write(source.join("options.txt"), b"options")
            .await
            .unwrap();

        let archive = temp.path().join("snapshot.zip");
        create_archive(&source, &archive).await.unwrap();
        assert!(archive.exists());

        let destination = temp.path().join("restored");
        tokio::fs::create_dir_all(&destination).await.unwrap();
        extract_archive(&archive, &destination).await.unwrap();

        assert!(destination.join("mods/foo.jar").exists());
        assert!(destination.join("options.txt").exists());
        assert!(destination.join("saves/world/level.dat").exists());
        assert!(!destination.join("saves/world/session.lock").exists());
        assert!(!destination.join("logs/latest.log").exists());

        assert_eq!(
            tokio::fs::read(destination.join("mods/foo.jar"))
                .await
                .unwrap(),
            b"mod data"
        );
    }

    #[tokio::test]
    #[ignore = "boots the full launcher state in a temp dir; run with --ignored"]
    async fn snapshot_lifecycle_in_sandbox() {
        use crate::data::ModLoader;
        use crate::state::{
            CreateInstance, EditInstance, InstanceInstallStage, InstanceLink,
        };

        let sandbox = tempfile::tempdir().unwrap();
        unsafe {
            std::env::set_var("THESEUS_CONFIG_DIR", sandbox.path());
        }

        State::init("Fewrinth".to_string()).await.unwrap();
        let state = State::get().await.unwrap();

        let created = crate::state::create_instance(
            CreateInstance {
                name: "Snapshot Test".to_string(),
                path: Some("snapshot-test".to_string()),
                game_version: "1.20.1".to_string(),
                loader: ModLoader::Vanilla,
                loader_version: None,
                icon_path: None,
                icon_config: None,
                link: InstanceLink::Unmanaged,
            },
            &state,
        )
        .await
        .unwrap();

        let instance_id = created.id.clone();
        instance::edit(
            &instance_id,
            EditInstance {
                install_stage: Some(InstanceInstallStage::Installed),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let instance_dir =
            state.directories.instances_dir().join(&created.path);
        tokio::fs::create_dir_all(instance_dir.join("mods"))
            .await
            .unwrap();
        tokio::fs::create_dir_all(instance_dir.join("logs"))
            .await
            .unwrap();
        tokio::fs::write(instance_dir.join("mods/example.jar"), b"mod")
            .await
            .unwrap();
        tokio::fs::write(instance_dir.join("options.txt"), b"options")
            .await
            .unwrap();
        tokio::fs::write(instance_dir.join("logs/latest.log"), b"log")
            .await
            .unwrap();

        let health = crate::api::health::check(&instance_id).await.unwrap();
        assert_eq!(health.mod_count, 1);
        assert!(
            health
                .issues
                .iter()
                .any(|issue| issue.code == "mods-on-vanilla"),
            "expected a mods-on-vanilla warning, got: {:?}",
            health.issues
        );

        let snapshot = create(&instance_id, Some("Test snapshot".to_string()))
            .await
            .unwrap();
        assert!(snapshot.path.exists());
        assert!(snapshot.size > 0);
        assert_eq!(list(&instance_id).await.unwrap().len(), 1);

        tokio::fs::write(instance_dir.join("options.txt"), b"changed")
            .await
            .unwrap();

        // Register the watcher so the restore exercises unwatch/rewatch.
        crate::state::instances::watcher::watch_instance_folder(
            &instance_id,
            &created.path,
            &state.file_watcher,
            &state.directories,
        )
        .await;

        let result = restore(&instance_id, &snapshot.id, true).await.unwrap();
        assert!(result.safety_backup.is_some());
        assert_eq!(list(&instance_id).await.unwrap().len(), 2);
        assert_eq!(
            tokio::fs::read(instance_dir.join("options.txt"))
                .await
                .unwrap(),
            b"options"
        );
        assert!(!instance_dir.join("logs/latest.log").exists());

        delete(&instance_id, &snapshot.id).await.unwrap();
        assert_eq!(list(&instance_id).await.unwrap().len(), 1);

        for index in 0..3 {
            create(&instance_id, Some(format!("Prune test {index}")))
                .await
                .unwrap();
        }
        assert_eq!(list(&instance_id).await.unwrap().len(), 4);

        let pruned = prune(&instance_id, 2).await.unwrap();
        assert_eq!(pruned.deleted, 2);
        assert!(pruned.freed_bytes > 0);
        assert_eq!(list(&instance_id).await.unwrap().len(), 2);

        delete_all(&instance_id).await.unwrap();
        assert!(list(&instance_id).await.unwrap().is_empty());

        // The diagnostics report should mention the instance and be written.
        let report = crate::api::health::export_diagnostics(&instance_id)
            .await
            .unwrap();
        assert!(report.exists());
        let contents = tokio::fs::read_to_string(&report).await.unwrap();
        assert!(contents.contains("Fewrinth diagnostics report"));
        assert!(contents.contains(&created.path));

        // A missing instance folder should be reported, not thrown.
        tokio::fs::remove_dir_all(&instance_dir).await.unwrap();
        let missing = crate::api::health::check(&instance_id).await.unwrap();
        assert!(
            missing
                .issues
                .iter()
                .any(|issue| issue.code == "missing-instance"),
            "expected a missing-instance issue, got: {:?}",
            missing.issues
        );

        // Deleting an instance should remove its snapshots too.
        tokio::fs::create_dir_all(&instance_dir).await.unwrap();
        create(&instance_id, Some("Delete cleanup".to_string()))
            .await
            .unwrap();
        assert!(
            !snapshots_dir(&state.directories.config_dir, &created.path)
                .read_dir()
                .map(|mut d| d.next().is_none())
                .unwrap_or(true)
        );

        instance::remove(&instance_id).await.unwrap();
        assert!(
            !snapshots_dir(&state.directories.config_dir, &created.path)
                .exists()
        );
        assert!(!instance_dir.exists());
    }

    #[test]
    fn scheduled_snapshot_policy_evaluation() {
        let now = Utc::now();
        let disabled = SnapshotPolicy::default();
        assert!(!should_create_scheduled_snapshot(&disabled, &[], now));

        let before_launch = SnapshotPolicy {
            enabled: true,
            before_launch: true,
            interval_days: 0,
            max_keep: 5,
        };
        assert!(should_create_scheduled_snapshot(&before_launch, &[], now));

        let weekly = SnapshotPolicy {
            enabled: true,
            before_launch: false,
            interval_days: 7,
            max_keep: 3,
        };
        assert!(should_create_scheduled_snapshot(&weekly, &[], now));

        let recent_auto = Snapshot {
            id: "a".to_string(),
            name: "Auto".to_string(),
            path: PathBuf::from("a.zip"),
            created: now - chrono::Duration::days(2),
            size: 100,
            auto: true,
        };
        assert!(!should_create_scheduled_snapshot(
            &weekly,
            std::slice::from_ref(&recent_auto),
            now
        ));

        let stale_auto = Snapshot {
            created: now - chrono::Duration::days(8),
            ..recent_auto
        };
        assert!(should_create_scheduled_snapshot(
            &weekly,
            &[stale_auto],
            now
        ));
    }
}
