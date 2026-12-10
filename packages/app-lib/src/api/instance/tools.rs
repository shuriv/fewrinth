//! Cross-instance comparison, selective file transfer, and global update checking.

use super::content::{
    get_content_items, get_linked_modpack_content, refresh_content_updates,
    sync_content_files,
};
use super::get::{get, list};
use super::paths::get_full_path;
use crate::cas::hash_file_sha1;
use crate::install::model::ContentUpdateSelection;
use crate::state::{ContentItem, InstanceInstallStage, ProjectType};
use crate::{ErrorKind, Result};
use async_walkdir::WalkDir;
use futures::{StreamExt, stream};
use path_util::SafeRelativeUtf8UnixPathBuf;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use tokio::fs;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiffContentEntry {
    pub key: String,
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub project_type: ProjectType,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub version_number: Option<String>,
    pub icon_url: Option<String>,
    pub enabled: bool,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiffContentMismatch {
    pub key: String,
    pub name: String,
    pub project_type: ProjectType,
    pub left: DiffContentEntry,
    pub right: DiffContentEntry,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiffConfigEntry {
    pub path: String,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstanceDiff {
    pub left_id: String,
    pub left_name: String,
    pub left_game_version: String,
    pub left_loader: String,
    pub right_id: String,
    pub right_name: String,
    pub right_game_version: String,
    pub right_loader: String,
    pub only_in_left: Vec<DiffContentEntry>,
    pub only_in_right: Vec<DiffContentEntry>,
    pub different_version: Vec<DiffContentMismatch>,
    pub same_count: usize,
    pub configs_only_in_left: Vec<DiffConfigEntry>,
    pub configs_only_in_right: Vec<DiffConfigEntry>,
    pub configs_different: Vec<DiffConfigEntry>,
    pub configs_same_count: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct TransferReport {
    pub content_copied: usize,
    pub configs_copied: usize,
    pub skipped: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstanceOutdatedItem {
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub project_type: ProjectType,
    pub current_version: Option<String>,
    pub update_version_id: String,
    pub source: String,
    #[serde(default)]
    pub cf_project_id: Option<u64>,
    #[serde(default)]
    pub cf_file_id: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstanceOutdatedSummary {
    pub instance_id: String,
    pub instance_name: String,
    pub game_version: String,
    pub loader: String,
    pub updates: Vec<ContentUpdateSelection>,
    pub items: Vec<InstanceOutdatedItem>,
}

fn content_entry_key(item: &ContentItem) -> String {
    if let Some(project) = &item.project {
        return format!("project:{}", project.id);
    }
    let clean_name = item
        .file_name
        .trim_end_matches(".disabled")
        .to_ascii_lowercase();
    format!("file:{:?}:{clean_name}", item.project_type)
}

fn to_diff_entry(item: ContentItem) -> DiffContentEntry {
    let key = content_entry_key(&item);
    let name = item
        .project
        .as_ref()
        .map(|p| p.title.clone())
        .or_else(|| {
            item.embedded_metadata.as_ref().and_then(|m| m.name.clone())
        })
        .unwrap_or_else(|| item.file_name.clone());

    DiffContentEntry {
        key,
        name,
        file_name: item.file_name,
        file_path: item.file_path,
        project_type: item.project_type,
        project_id: item.project.as_ref().map(|p| p.id.clone()),
        version_id: item.version.as_ref().map(|v| v.id.clone()),
        version_number: item.version.as_ref().map(|v| v.version_number.clone()),
        icon_url: item.project.as_ref().and_then(|p| p.icon_url.clone()),
        enabled: item.enabled,
        size: item.size,
    }
}

fn entries_match_version(a: &DiffContentEntry, b: &DiffContentEntry) -> bool {
    match (&a.version_id, &b.version_id) {
        (Some(va), Some(vb)) => va == vb,
        _ => {
            a.file_name
                .trim_end_matches(".disabled")
                .eq_ignore_ascii_case(b.file_name.trim_end_matches(".disabled"))
                && a.size == b.size
        }
    }
}

async fn scan_config_files(
    instance_dir: &Path,
) -> BTreeMap<String, (String, u64)> {
    let mut map = BTreeMap::new();
    let config_dir = instance_dir.join("config");
    if !config_dir.is_dir() {
        return map;
    }

    let mut walker = WalkDir::new(&config_dir);
    let mut count = 0usize;
    while let Some(Ok(entry)) = walker.next().await {
        if count >= 500 {
            break;
        }
        let Ok(ft) = entry.file_type().await else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(instance_dir) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let size = entry.metadata().await.map(|m| m.len()).unwrap_or(0);
        if size > 4 * 1024 * 1024 {
            continue;
        }
        if let Ok(sha1) = hash_file_sha1(&path).await {
            map.insert(rel_str, (sha1.into_string(), size));
            count += 1;
        }
    }

    map
}

const CONTENT_SCAN_DIRS: &[(&str, ProjectType)] = &[
    ("mods", ProjectType::Mod),
    ("resourcepacks", ProjectType::ResourcePack),
    ("shaderpacks", ProjectType::ShaderPack),
    ("datapacks", ProjectType::DataPack),
];

fn normalize_rel_path(raw: &str) -> String {
    raw.trim().replace('\\', "/").to_ascii_lowercase()
}

async fn scan_unindexed_content_entries(
    instance_dir: &Path,
    seen_paths: &mut HashSet<String>,
) -> Vec<DiffContentEntry> {
    let mut extras = Vec::new();
    for (folder, project_type) in CONTENT_SCAN_DIRS {
        let dir = instance_dir.join(folder);
        let Ok(mut entries) = fs::read_dir(&dir).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.') || file_name.ends_with(".bak") {
                continue;
            }
            let rel_path = format!("{folder}/{file_name}");
            let norm = normalize_rel_path(&rel_path);
            if !seen_paths.insert(norm) {
                continue;
            }
            let enabled = !file_name.ends_with(".disabled");
            let clean_name = file_name.trim_end_matches(".disabled");
            let display_name = clean_name
                .strip_suffix(".jar")
                .or_else(|| clean_name.strip_suffix(".zip"))
                .unwrap_or(clean_name)
                .to_string();
            let size = entry.metadata().await.map(|m| m.len()).unwrap_or(0);
            let key = format!(
                "file:{project_type:?}:{}",
                clean_name.to_ascii_lowercase()
            );
            extras.push(DiffContentEntry {
                key,
                name: display_name,
                file_name,
                file_path: rel_path,
                project_type: *project_type,
                project_id: None,
                version_id: None,
                version_number: None,
                icon_url: None,
                enabled,
                size,
            });
        }
    }
    extras
}

async fn collect_all_diff_items(
    instance_id: &str,
    instance_dir: &Path,
) -> Result<Vec<DiffContentEntry>> {
    let (user_res, modpack_res) = tokio::join!(
        get_content_items(instance_id, None),
        get_linked_modpack_content(instance_id, None),
    );

    let mut combined: Vec<ContentItem> = user_res?;
    match modpack_res {
        Ok(modpack_items) => combined.extend(modpack_items),
        Err(err) => {
            tracing::warn!(
                "Failed to load linked modpack content for diff on {instance_id}: {err}"
            );
        }
    }

    let mut seen_paths = HashSet::new();
    let mut entries = Vec::with_capacity(combined.len());
    for item in combined {
        let norm = normalize_rel_path(&item.file_path);
        if !norm.is_empty() && !seen_paths.insert(norm) {
            continue;
        }
        entries.push(to_diff_entry(item));
    }

    let extras =
        scan_unindexed_content_entries(instance_dir, &mut seen_paths).await;
    entries.extend(extras);
    Ok(entries)
}

/// Compares installed content (including linked/imported Modrinth & CurseForge
/// modpack items) and `config/` files between two instances.
pub async fn diff_instances(
    left_id: &str,
    right_id: &str,
) -> Result<InstanceDiff> {
    if left_id == right_id {
        return Err(ErrorKind::InputError(
            "Select two different instances to compare".to_string(),
        )
        .into());
    }

    let left_meta = get(left_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(left_id.to_string())
    })?;
    let right_meta = get(right_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(right_id.to_string())
    })?;

    let (left_dir, right_dir) =
        tokio::try_join!(get_full_path(left_id), get_full_path(right_id))?;

    let (left_items, right_items) = tokio::try_join!(
        collect_all_diff_items(left_id, &left_dir),
        collect_all_diff_items(right_id, &right_dir),
    )?;

    let mut left_map: HashMap<String, DiffContentEntry> = HashMap::new();
    for entry in left_items {
        left_map.insert(entry.key.clone(), entry);
    }

    let mut right_map: HashMap<String, DiffContentEntry> = HashMap::new();
    for entry in right_items {
        right_map.insert(entry.key.clone(), entry);
    }

    let mut only_in_left = Vec::new();
    let mut only_in_right = Vec::new();
    let mut different_version = Vec::new();
    let mut same_count = 0usize;

    for (key, left_entry) in &left_map {
        match right_map.get(key) {
            None => only_in_left.push(left_entry.clone()),
            Some(right_entry) => {
                if entries_match_version(left_entry, right_entry) {
                    same_count += 1;
                } else {
                    different_version.push(DiffContentMismatch {
                        key: key.clone(),
                        name: left_entry.name.clone(),
                        project_type: left_entry.project_type,
                        left: left_entry.clone(),
                        right: right_entry.clone(),
                    });
                }
            }
        }
    }

    for (key, right_entry) in &right_map {
        if !left_map.contains_key(key) {
            only_in_right.push(right_entry.clone());
        }
    }

    only_in_left
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    only_in_right
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    different_version
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    let (left_configs, right_configs) = tokio::join!(
        scan_config_files(&left_dir),
        scan_config_files(&right_dir)
    );

    let mut configs_only_in_left = Vec::new();
    let mut configs_only_in_right = Vec::new();
    let mut configs_different = Vec::new();
    let mut configs_same_count = 0usize;

    for (path, (left_hash, left_size)) in &left_configs {
        match right_configs.get(path) {
            None => configs_only_in_left.push(DiffConfigEntry {
                path: path.clone(),
                left_size: Some(*left_size),
                right_size: None,
            }),
            Some((right_hash, right_size)) => {
                if left_hash == right_hash {
                    configs_same_count += 1;
                } else {
                    configs_different.push(DiffConfigEntry {
                        path: path.clone(),
                        left_size: Some(*left_size),
                        right_size: Some(*right_size),
                    });
                }
            }
        }
    }

    for (path, (_, right_size)) in &right_configs {
        if !left_configs.contains_key(path) {
            configs_only_in_right.push(DiffConfigEntry {
                path: path.clone(),
                left_size: None,
                right_size: Some(*right_size),
            });
        }
    }

    Ok(InstanceDiff {
        left_id: left_meta.instance.id,
        left_name: left_meta.instance.name,
        left_game_version: left_meta.applied_content_set.game_version,
        left_loader: left_meta.applied_content_set.loader.as_str().to_string(),
        right_id: right_meta.instance.id,
        right_name: right_meta.instance.name,
        right_game_version: right_meta.applied_content_set.game_version,
        right_loader: right_meta
            .applied_content_set
            .loader
            .as_str()
            .to_string(),
        only_in_left,
        only_in_right,
        different_version,
        same_count,
        configs_only_in_left,
        configs_only_in_right,
        configs_different,
        configs_same_count,
    })
}

const ALLOWED_CONTENT_ROOTS: &[&str] =
    &["mods", "resourcepacks", "shaderpacks", "datapacks"];

fn validate_allowed_relative(
    raw_path: &str,
    allowed_roots: &[&str],
) -> Result<SafeRelativeUtf8UnixPathBuf> {
    let safe =
        SafeRelativeUtf8UnixPathBuf::try_from(raw_path.replace('\\', "/"))
            .map_err(|error| {
                ErrorKind::InputError(format!("Unsafe transfer path: {error}"))
            })?;
    let top = safe
        .as_str()
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !allowed_roots.contains(&top.as_str()) || !safe.as_str().contains('/') {
        return Err(ErrorKind::InputError(format!(
            "Path '{raw_path}' is outside allowed transfer directories"
        ))
        .into());
    }
    Ok(safe)
}

/// Copies selected content files (mods/resourcepacks/shaderpacks/datapacks) and
/// `config/` files from `source_id` into `target_id`, then reconciles content metadata.
pub async fn transfer_instance_items(
    source_id: &str,
    target_id: &str,
    content_paths: Vec<String>,
    config_paths: Vec<String>,
    overwrite: bool,
) -> Result<TransferReport> {
    if source_id == target_id {
        return Err(ErrorKind::InputError(
            "Source and target instances must be different".to_string(),
        )
        .into());
    }

    let source_dir = get_full_path(source_id).await?;
    let target_dir = get_full_path(target_id).await?;
    let mut report = TransferReport::default();

    for raw in content_paths {
        let safe = validate_allowed_relative(&raw, ALLOWED_CONTENT_ROOTS)?;
        let src = source_dir.join(safe.as_str());
        let dst = target_dir.join(safe.as_str());
        if !src.is_file() {
            report.skipped += 1;
            continue;
        }
        if dst.exists() && !overwrite {
            report.skipped += 1;
            continue;
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::copy(&src, &dst).await?;
        report.content_copied += 1;
    }

    for raw in config_paths {
        let safe = validate_allowed_relative(&raw, &["config"])?;
        let src = source_dir.join(safe.as_str());
        let dst = target_dir.join(safe.as_str());
        if !src.is_file() {
            report.skipped += 1;
            continue;
        }
        if dst.exists() && !overwrite {
            report.skipped += 1;
            continue;
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::copy(&src, &dst).await?;
        report.configs_copied += 1;
    }

    if report.content_copied > 0 {
        let _ = sync_content_files(target_id).await;
    }

    Ok(report)
}

/// Checks every installed, non-locked instance for available Modrinth content
/// updates and returns summaries ready for bulk updating.
pub async fn check_all_instances_updates()
-> Result<Vec<InstanceOutdatedSummary>> {
    let instances = list().await?;
    let candidates: Vec<_> = instances
        .into_iter()
        .filter(|meta| {
            meta.instance.install_stage == InstanceInstallStage::Installed
        })
        .collect();

    let mut summaries: Vec<InstanceOutdatedSummary> = stream::iter(candidates)
        .map(|meta| async move {
            let instance_id = meta.instance.id.clone();
            let _ = refresh_content_updates(&instance_id).await;
            let Ok(content_items) = get_content_items(&instance_id, None).await
            else {
                return None;
            };

            let mut updates = Vec::new();
            let mut items = Vec::new();

            for item in content_items {
                if item.locked || !item.has_update {
                    continue;
                }
                let Some(version_id) = item.update_version_id.clone() else {
                    continue;
                };
                let name = item
                    .project
                    .as_ref()
                    .map(|p| p.title.clone())
                    .or_else(|| {
                        item.embedded_metadata
                            .as_ref()
                            .and_then(|m| m.name.clone())
                    })
                    .unwrap_or_else(|| item.file_name.clone());
                updates.push(ContentUpdateSelection {
                    project_path: item.file_path.clone(),
                    version_id: version_id.clone(),
                });
                items.push(InstanceOutdatedItem {
                    name,
                    file_name: item.file_name,
                    file_path: item.file_path,
                    project_type: item.project_type,
                    current_version: item.version.map(|v| v.version_number),
                    update_version_id: version_id,
                    source: "modrinth".to_string(),
                    cf_project_id: None,
                    cf_file_id: None,
                });
            }

            if let Ok(cf_outdated) =
                crate::api::curseforge::check_instance_updates(&instance_id)
                    .await
            {
                for cf_item in cf_outdated {
                    let project_type = match cf_item.project_type.as_str() {
                        "resourcepack" => ProjectType::ResourcePack,
                        "shader" => ProjectType::ShaderPack,
                        "datapack" => ProjectType::DataPack,
                        _ => ProjectType::Mod,
                    };
                    items.push(InstanceOutdatedItem {
                        name: cf_item.name,
                        file_name: cf_item.file_name,
                        file_path: cf_item.file_path,
                        project_type,
                        current_version: cf_item.current_version,
                        update_version_id: cf_item.latest_version,
                        source: "curseforge".to_string(),
                        cf_project_id: Some(cf_item.project_id),
                        cf_file_id: Some(cf_item.latest_file_id),
                    });
                }
            }

            if updates.is_empty() && items.is_empty() {
                return None;
            }

            Some(InstanceOutdatedSummary {
                instance_id,
                instance_name: meta.instance.name,
                game_version: meta.applied_content_set.game_version,
                loader: meta.applied_content_set.loader.as_str().to_string(),
                updates,
                items,
            })
        })
        .buffer_unordered(4)
        .filter_map(|item| async move { item })
        .collect()
        .await;

    summaries.sort_by(|a, b| {
        a.instance_name
            .to_lowercase()
            .cmp(&b.instance_name.to_lowercase())
    });

    Ok(summaries)
}
