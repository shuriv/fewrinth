//! Extended Worlds Manager tools: NBT level.dat inspection (seed, playtime, days,
//! size), `.zip` export/import, and cross-instance world copy.

use crate::api::instance::get_full_path;
use crate::{ErrorKind, Result};
use path_util::SafeRelativeUtf8UnixPathBuf;
use quartz_nbt::NbtCompound;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tokio::fs;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldDetailedInfo {
    pub folder_name: String,
    pub level_name: String,
    pub seed: Option<String>,
    pub game_mode: String,
    pub hardcore: bool,
    pub time_ticks: Option<i64>,
    pub day_count: Option<i64>,
    pub last_played: Option<i64>,
    pub size_bytes: u64,
    pub version_name: Option<String>,
}

fn validate_world_folder(world_folder: &str) -> Result<String> {
    let trimmed = world_folder.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(ErrorKind::InputError(format!(
            "Invalid world folder name '{world_folder}'"
        ))
        .into());
    }
    Ok(trimmed.to_string())
}

fn directory_size_sync(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn parse_level_dat_bytes(
    folder_name: String,
    raw: &[u8],
    size_bytes: u64,
) -> Result<WorldDetailedInfo> {
    let (root, _) = quartz_nbt::io::read_nbt(
        &mut Cursor::new(raw),
        quartz_nbt::io::Flavor::GzCompressed,
    )
    .map_err(|err| {
        ErrorKind::InputError(format!("Failed to parse level.dat NBT: {err}"))
    })?;

    let data = root.get::<_, &NbtCompound>("Data").map_err(|_| {
        ErrorKind::InputError("Missing Data compound in level.dat".to_string())
    })?;

    let level_name = data
        .get::<_, &str>("LevelName")
        .map(str::to_string)
        .unwrap_or_else(|_| folder_name.clone());

    let seed = data
        .get::<_, &NbtCompound>("WorldGenSettings")
        .ok()
        .and_then(|wgs| wgs.get::<_, i64>("seed").ok())
        .or_else(|| data.get::<_, i64>("RandomSeed").ok())
        .map(|s| s.to_string());

    let game_type = data.get::<_, i32>("GameType").unwrap_or(0);
    let game_mode = match game_type {
        1 => "creative",
        2 => "adventure",
        3 => "spectator",
        _ => "survival",
    }
    .to_string();

    let hardcore = data
        .get::<_, &NbtCompound>("difficulty_settings")
        .and_then(|settings| settings.get::<_, i8>("hardcore"))
        .or_else(|_| data.get::<_, i8>("hardcore"))
        .unwrap_or(0)
        != 0;

    let time_ticks = data.get::<_, i64>("Time").ok();
    let day_time = data.get::<_, i64>("DayTime").ok().or(time_ticks);
    let day_count = day_time.map(|t| (t.max(0)) / 24_000);
    let last_played = data.get::<_, i64>("LastPlayed").ok().filter(|t| *t > 0);
    let version_name = data
        .get::<_, &NbtCompound>("Version")
        .ok()
        .and_then(|v| v.get::<_, &str>("Name").ok())
        .map(str::to_string);

    Ok(WorldDetailedInfo {
        folder_name,
        level_name,
        seed,
        game_mode,
        hardcore,
        time_ticks,
        day_count,
        last_played,
        size_bytes,
        version_name,
    })
}

/// Inspects all singleplayer worlds in `<instance_dir>/saves` and returns rich
/// NBT metadata (seed, game mode, hardcore, days, folder size).
pub async fn get_instance_worlds_details(
    instance_id: &str,
) -> Result<Vec<WorldDetailedInfo>> {
    let instance_dir = get_full_path(instance_id).await?;
    let saves_dir = instance_dir.join("saves");

    tokio::task::spawn_blocking(move || -> Result<Vec<WorldDetailedInfo>> {
        if !saves_dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut results = Vec::new();
        for entry in std::fs::read_dir(&saves_dir)?.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let level_dat = path.join("level.dat");
            if !level_dat.is_file() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let size_bytes = directory_size_sync(&path);
            if let Ok(raw) = std::fs::read(&level_dat)
                && let Ok(info) =
                    parse_level_dat_bytes(folder_name, &raw, size_bytes)
            {
                results.push(info);
            }
        }
        results.sort_by_key(|item| std::cmp::Reverse(item.last_played));
        Ok(results)
    })
    .await?
}

/// Exports a singleplayer world folder into a `.zip` archive (skipping `session.lock`).
pub async fn export_world_zip(
    instance_id: &str,
    world_folder: &str,
    output_zip_path: &str,
) -> Result<u64> {
    let clean_folder = validate_world_folder(world_folder)?;
    let instance_dir = get_full_path(instance_id).await?;
    let world_dir = instance_dir.join("saves").join(&clean_folder);
    if !world_dir.is_dir() {
        return Err(ErrorKind::InputError(format!(
            "World '{clean_folder}' does not exist"
        ))
        .into());
    }
    let out_path = PathBuf::from(output_zip_path);

    tokio::task::spawn_blocking(move || -> Result<u64> {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let file = std::fs::File::create(&out_path)?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated);

        let mut stack = vec![world_dir.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir)?.flatten() {
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n == "session.lock")
                {
                    continue;
                }
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    let rel = path
                        .strip_prefix(&world_dir)
                        .map_err(|e| ErrorKind::InputError(e.to_string()))?;
                    let zip_entry_name = format!(
                        "{clean_folder}/{}",
                        rel.to_string_lossy().replace('\\', "/")
                    );
                    zip.start_file(&zip_entry_name, opts)?;
                    let mut reader = std::fs::File::open(&path)?;
                    std::io::copy(&mut reader, &mut zip)?;
                }
            }
        }

        zip.finish()?;
        let zip_size = std::fs::metadata(&out_path)?.len();
        Ok(zip_size)
    })
    .await?
}

fn pick_unique_world_dir(saves_dir: &Path, desired: &str) -> String {
    let sanitized: String = desired
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let base = if sanitized.is_empty() || sanitized == "." || sanitized == ".."
    {
        "Imported World".to_string()
    } else {
        sanitized
    };

    if !saves_dir.join(&base).exists() {
        return base;
    }
    for n in 2..=999 {
        let candidate = format!("{base} ({n})");
        if !saves_dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base}-{}", chrono::Utc::now().timestamp())
}

/// Imports a `.zip` world archive into `<instance_dir>/saves/<folder>`.
pub async fn import_world_zip(
    instance_id: &str,
    zip_path: &str,
    target_name: Option<String>,
) -> Result<String> {
    let instance_dir = get_full_path(instance_id).await?;
    let saves_dir = instance_dir.join("saves");
    fs::create_dir_all(&saves_dir).await?;
    let zip_file_path = PathBuf::from(zip_path);

    tokio::task::spawn_blocking(move || -> Result<String> {
        let file = std::fs::File::open(&zip_file_path)?;
        let mut archive = ZipArchive::new(file).map_err(|err| {
            ErrorKind::InputError(format!("Invalid world zip archive: {err}"))
        })?;

        // Locate level.dat inside archive to detect whether files are at root
        // or nested inside a single world folder.
        let mut level_prefix: Option<String> = None;
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            let name = entry.name()?.replace('\\', "/");
            if name == "level.dat" {
                level_prefix = Some(String::new());
                break;
            }
            if let Some(prefix) = name.strip_suffix("/level.dat") {
                level_prefix = Some(format!("{prefix}/"));
                break;
            }
        }

        let Some(prefix) = level_prefix else {
            return Err(ErrorKind::InputError(
                "Archive does not contain a Minecraft world (missing level.dat)"
                    .to_string(),
            )
            .into());
        };

        let inferred_name = target_name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                let trimmed = prefix.trim_end_matches('/');
                trimmed
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .or_else(|| {
                zip_file_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "Imported World".to_string());

        let dest_folder_name =
            pick_unique_world_dir(&saves_dir, &inferred_name);
        let dest_root = saves_dir.join(&dest_folder_name);
        std::fs::create_dir_all(&dest_root)?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let raw_name = entry.name()?.replace('\\', "/");
            let relative = if prefix.is_empty() {
                raw_name.as_str()
            } else {
                let Some(stripped) = raw_name.strip_prefix(&prefix) else {
                    continue;
                };
                stripped
            };
            if relative.is_empty() || relative == "session.lock" {
                continue;
            }
            let Ok(safe_rel) =
                SafeRelativeUtf8UnixPathBuf::try_from(relative.to_string())
            else {
                continue;
            };
            let target = dest_root.join(safe_rel.as_str());
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
        }

        Ok(dest_folder_name)
    })
    .await?
}

/// Copies a singleplayer world from `source_instance_id` into `target_instance_id`.
pub async fn copy_world_to_instance(
    source_instance_id: &str,
    world_folder: &str,
    target_instance_id: &str,
) -> Result<String> {
    if source_instance_id == target_instance_id {
        return Err(ErrorKind::InputError(
            "Select a different target instance".to_string(),
        )
        .into());
    }
    let clean_folder = validate_world_folder(world_folder)?;
    let source_dir = get_full_path(source_instance_id).await?;
    let target_dir = get_full_path(target_instance_id).await?;
    let src_world = source_dir.join("saves").join(&clean_folder);
    if !src_world.is_dir() {
        return Err(ErrorKind::InputError(format!(
            "World '{clean_folder}' not found"
        ))
        .into());
    }

    let target_saves = target_dir.join("saves");
    fs::create_dir_all(&target_saves).await?;

    tokio::task::spawn_blocking(move || -> Result<String> {
        let dest_name = pick_unique_world_dir(&target_saves, &clean_folder);
        let dest_world = target_saves.join(&dest_name);
        std::fs::create_dir_all(&dest_world)?;

        let mut stack = vec![src_world.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir)?.flatten() {
                let path = entry.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n == "session.lock")
                {
                    continue;
                }
                let rel = path
                    .strip_prefix(&src_world)
                    .map_err(|e| ErrorKind::InputError(e.to_string()))?;
                let dst = dest_world.join(rel);
                if path.is_dir() {
                    std::fs::create_dir_all(&dst)?;
                    stack.push(path);
                } else if path.is_file() {
                    if let Some(parent) = dst.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::copy(&path, &dst)?;
                }
            }
        }

        Ok(dest_name)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gzipped_level_dat_seed_and_days() {
        let mut wgs = NbtCompound::new();
        wgs.insert("seed", -4294967296_i64);

        let mut version = NbtCompound::new();
        version.insert("Name", "1.21.4");

        let mut data = NbtCompound::new();
        data.insert("LevelName", "Survival Base");
        data.insert("GameType", 0_i32);
        data.insert("hardcore", 1_i8);
        data.insert("Time", 72_000_i64);
        data.insert("DayTime", 96_000_i64);
        data.insert("LastPlayed", 1_700_000_000_000_i64);
        data.insert("WorldGenSettings", wgs);
        data.insert("Version", version);

        let mut root = NbtCompound::new();
        root.insert("Data", data);

        let mut buf = Vec::new();
        quartz_nbt::io::write_nbt(
            &mut buf,
            None,
            &root,
            quartz_nbt::io::Flavor::GzCompressed,
        )
        .unwrap();

        let parsed =
            parse_level_dat_bytes("SurvivalBase".to_string(), &buf, 4096)
                .unwrap();
        assert_eq!(parsed.level_name, "Survival Base");
        assert_eq!(parsed.seed.as_deref(), Some("-4294967296"));
        assert_eq!(parsed.game_mode, "survival");
        assert!(parsed.hardcore);
        assert_eq!(parsed.day_count, Some(4));
        assert_eq!(parsed.version_name.as_deref(), Some("1.21.4"));
        assert_eq!(parsed.size_bytes, 4096);
    }
}
