//! Full-instance snapshots and restore support.

use crate::api::{process, profile};
use crate::state::State;
use crate::util::io;
use crate::{ErrorKind, Result};
use async_walkdir::WalkDir;
use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use chrono::{DateTime, Local, Utc};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tokio_util::compat::{
    FuturesAsyncReadCompatExt, FuturesAsyncWriteCompatExt,
};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub created: DateTime<Utc>,
    pub size: u64,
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

/// Returns the directory where snapshots for a profile are stored.
///
/// Snapshots are kept outside the instance directory so restoring an instance
/// does not remove the snapshots themselves.
fn snapshots_dir(config_dir: &Path, profile_path: &str) -> PathBuf {
    let safe_key: String = profile_path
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

    let safe_key = if safe_key.trim().is_empty() {
        "instance".to_string()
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
    profile_path: &str,
    name: Option<String>,
) -> Result<Snapshot> {
    let state = State::get().await?;
    let instance = profile::get_full_path(profile_path).await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
    io::create_dir_all(&dir).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let id =
        format!("{}-{}", Local::now().format("%Y%m%d-%H%M%S"), &suffix[..8]);
    let archive_path = dir.join(format!("{id}.zip"));

    if let Err(error) = create_archive(&instance, &archive_path).await {
        let _ = io::remove_file(&archive_path).await;
        return Err(error);
    }

    let snapshot = Snapshot {
        id,
        name: normalize_name(name),
        path: archive_path,
        created: Utc::now(),
        size: 0,
    };

    let snapshot = Snapshot {
        size: io::metadata(&snapshot.path).await?.len(),
        ..snapshot
    };

    write_metadata(&dir, &snapshot).await?;
    Ok(snapshot)
}

pub async fn list(profile_path: &str) -> Result<Vec<Snapshot>> {
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);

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
            }
        });

        // Keep the metadata in sync with the actual archive on disk.
        snapshot.id = id;
        snapshot.path = path;
        snapshot.size = file_metadata.len();

        snapshots.push(snapshot);
    }

    snapshots.sort_by(|left, right| right.created.cmp(&left.created));
    Ok(snapshots)
}

async fn find(profile_path: &str, id: &str) -> Result<Option<Snapshot>> {
    Ok(list(profile_path)
        .await?
        .into_iter()
        .find(|snapshot| snapshot.id == id))
}

pub async fn delete(profile_path: &str, id: &str) -> Result<()> {
    validate_id(id)?;

    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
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

pub async fn delete_all(profile_path: &str) -> Result<()> {
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);

    if dir.exists() {
        io::remove_dir_all(&dir).await?;
    }

    Ok(())
}

/// Deletes all but the `keep` most recent snapshots for an instance.
pub async fn prune(profile_path: &str, keep: usize) -> Result<SnapshotPrune> {
    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
    let snapshots = list(profile_path).await?;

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

/// Copies a snapshot archive to a user-chosen location.
pub async fn export(
    profile_path: &str,
    id: &str,
    destination: &Path,
) -> Result<()> {
    validate_id(id)?;

    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
    let archive_path = dir.join(format!("{id}.zip"));

    if !archive_path.exists() {
        return Err(
            ErrorKind::InputError("Snapshot not found".to_string()).into()
        );
    }

    io::copy(&archive_path, destination).await?;
    Ok(())
}

/// Imports a snapshot archive from a user-chosen location.
pub async fn import(profile_path: &str, source: &Path) -> Result<Snapshot> {
    if !source.is_file() {
        return Err(ErrorKind::InputError(
            "Snapshot file not found".to_string(),
        )
        .into());
    }

    // Reject anything that is not a readable zip before storing it.
    async_zip::tokio::read::fs::ZipFileReader::new(source.to_path_buf())
        .await
        .map_err(|error| {
            ErrorKind::InputError(format!(
                "Not a valid snapshot archive: {error}"
            ))
        })?;

    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
    io::create_dir_all(&dir).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let id =
        format!("{}-{}", Local::now().format("%Y%m%d-%H%M%S"), &suffix[..8]);
    let archive_path = dir.join(format!("{id}.zip"));

    if let Err(error) = io::copy(source, &archive_path).await {
        let _ = io::remove_file(&archive_path).await;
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
        path: archive_path,
        created: Utc::now(),
        size: 0,
    };

    let snapshot = Snapshot {
        size: io::metadata(&snapshot.path).await?.len(),
        ..snapshot
    };

    write_metadata(&dir, &snapshot).await?;
    Ok(snapshot)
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
            Component::Normal(part) => safe_path.push(part),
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

        let mut entry_reader = reader.reader_with_entry(index).await?.compat();
        let mut output = File::create(&output_path).await?;
        tokio::io::copy(&mut entry_reader, &mut output).await?;
        output.flush().await?;

        let mut entry_reader = entry_reader.into_inner();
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
    profile_path: &str,
    id: &str,
    create_safety_backup: bool,
) -> Result<SnapshotRestore> {
    validate_id(id)?;

    let state = State::get().await?;
    let dir = snapshots_dir(&state.directories.config_dir, profile_path);
    let archive_path = dir.join(format!("{id}.zip"));

    if !archive_path.exists() {
        return Err(
            ErrorKind::InputError("Snapshot not found".to_string()).into()
        );
    }

    if !process::get_by_profile_path(profile_path).await?.is_empty() {
        return Err(ErrorKind::OtherError(
            "Close the instance before restoring a snapshot.".to_string(),
        )
        .into());
    }

    let snapshot = find(profile_path, id).await?.ok_or_else(|| {
        ErrorKind::InputError("Snapshot not found".to_string())
    })?;

    let safety_backup = if create_safety_backup {
        Some(
            create(
                profile_path,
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

    let instance = profile::get_full_path(profile_path).await?;
    let parent = instance.parent().ok_or_else(|| {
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

    // The watcher holds handles to the instance directories. Stop watching
    // before the swap (which can block the rename on Windows) and register the
    // new directory afterwards.
    crate::state::fs_watcher::unwatch_profile(
        profile_path,
        &state.file_watcher,
        &state.directories,
    )
    .await;

    if let Err(error) = io::rename_or_move(&instance, &old_path).await {
        crate::state::fs_watcher::watch_profile(
            profile_path,
            &state.file_watcher,
            &state.directories,
        )
        .await;
        return Err(error.into());
    }

    if let Err(error) = io::rename_or_move(&temp_path, &instance).await {
        let _ = io::rename_or_move(&old_path, &instance).await;
        let _ = io::remove_dir_all(&temp_path).await;
        crate::state::fs_watcher::watch_profile(
            profile_path,
            &state.file_watcher,
            &state.directories,
        )
        .await;
        return Err(error.into());
    }

    if let Err(error) = io::remove_dir_all(&old_path).await {
        tracing::warn!(
            "Failed to remove the old instance directory {}: {error}",
            old_path.display()
        );
    }

    crate::state::fs_watcher::watch_profile(
        profile_path,
        &state.file_watcher,
        &state.directories,
    )
    .await;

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
        use crate::settings::Hooks;
        use crate::state::{
            LauncherFeatureVersion, Profile, ProfileInstallStage,
        };

        let sandbox = tempfile::tempdir().unwrap();
        unsafe {
            std::env::set_var("THESEUS_CONFIG_DIR", sandbox.path());
        }

        State::init().await.unwrap();
        let state = State::get().await.unwrap();

        let profile_path = "snapshot-test";
        let instance = state.directories.profiles_dir().join(profile_path);
        tokio::fs::create_dir_all(instance.join("mods"))
            .await
            .unwrap();
        tokio::fs::create_dir_all(instance.join("logs"))
            .await
            .unwrap();
        tokio::fs::write(instance.join("mods/example.jar"), b"mod")
            .await
            .unwrap();
        tokio::fs::write(instance.join("options.txt"), b"options")
            .await
            .unwrap();
        tokio::fs::write(instance.join("logs/latest.log"), b"log")
            .await
            .unwrap();

        let now = Utc::now();
        let profile = Profile {
            path: profile_path.to_string(),
            install_stage: ProfileInstallStage::Installed,
            launcher_feature_version: LauncherFeatureVersion::MOST_RECENT,
            name: "Snapshot Test".to_string(),
            icon_path: None,
            game_version: "1.20.1".to_string(),
            protocol_version: None,
            loader: ModLoader::Vanilla,
            loader_version: None,
            groups: Vec::new(),
            linked_data: None,
            created: now,
            modified: now,
            last_played: None,
            submitted_time_played: 0,
            recent_time_played: 0,
            java_path: None,
            extra_launch_args: None,
            custom_env_vars: None,
            memory: None,
            force_fullscreen: None,
            game_resolution: None,
            hooks: Hooks {
                pre_launch: None,
                wrapper: None,
                post_exit: None,
            },
        };
        profile.upsert(&state.pool).await.unwrap();

        let health = crate::api::health::check(profile_path).await.unwrap();
        assert_eq!(health.mod_count, 1);
        assert!(
            health
                .issues
                .iter()
                .any(|issue| issue.code == "mods-on-vanilla"),
            "expected a mods-on-vanilla warning, got: {:?}",
            health.issues
        );

        let snapshot = create(profile_path, Some("Test snapshot".to_string()))
            .await
            .unwrap();
        assert!(snapshot.path.exists());
        assert!(snapshot.size > 0);
        assert_eq!(list(profile_path).await.unwrap().len(), 1);

        tokio::fs::write(instance.join("options.txt"), b"changed")
            .await
            .unwrap();

        // Register the watcher so the restore exercises unwatch/rewatch.
        crate::state::fs_watcher::watch_profile(
            profile_path,
            &state.file_watcher,
            &state.directories,
        )
        .await;

        let result = restore(profile_path, &snapshot.id, true).await.unwrap();
        assert!(result.safety_backup.is_some());
        assert_eq!(list(profile_path).await.unwrap().len(), 2);
        assert_eq!(
            tokio::fs::read(instance.join("options.txt")).await.unwrap(),
            b"options"
        );
        assert!(!instance.join("logs/latest.log").exists());

        delete(profile_path, &snapshot.id).await.unwrap();
        assert_eq!(list(profile_path).await.unwrap().len(), 1);

        for index in 0..3 {
            create(profile_path, Some(format!("Prune test {index}")))
                .await
                .unwrap();
        }
        assert_eq!(list(profile_path).await.unwrap().len(), 4);

        let pruned = prune(profile_path, 2).await.unwrap();
        assert_eq!(pruned.deleted, 2);
        assert!(pruned.freed_bytes > 0);
        assert_eq!(list(profile_path).await.unwrap().len(), 2);

        delete_all(profile_path).await.unwrap();
        assert!(list(profile_path).await.unwrap().is_empty());

        // The diagnostics report should mention the instance and be written.
        let report = crate::api::health::export_diagnostics(profile_path)
            .await
            .unwrap();
        assert!(report.exists());
        let contents = tokio::fs::read_to_string(&report).await.unwrap();
        assert!(contents.contains("Fewrinth diagnostics report"));
        assert!(contents.contains(profile_path));

        // A missing instance folder should be reported, not thrown.
        tokio::fs::remove_dir_all(&instance).await.unwrap();
        let missing = crate::api::health::check(profile_path).await.unwrap();
        assert!(
            missing
                .issues
                .iter()
                .any(|issue| issue.code == "missing-instance"),
            "expected a missing-instance issue, got: {:?}",
            missing.issues
        );

        // Deleting a profile should remove its snapshots too.
        tokio::fs::create_dir_all(&instance).await.unwrap();
        create(profile_path, Some("Delete cleanup".to_string()))
            .await
            .unwrap();
        assert_eq!(list(profile_path).await.unwrap().len(), 1);

        crate::api::profile::remove(profile_path).await.unwrap();
        assert!(list(profile_path).await.unwrap().is_empty());
        assert!(!instance.exists());
    }
}
