//! Direct CurseForge API integration (search, file listing, direct install,
//! dependency resolution, modpack import, and per-instance content source
//! tracking via `.fewrinth-sources.json`).

use crate::api::fewrinth::{ManifestImportResult, manifest_import_pack};
use crate::api::instance::{
    get as get_instance, get_full_path, sync_content_files,
};
use crate::cas::sources::{ApplyEvent, SOURCES_CLIENT};
use crate::manifest::{FewrinthManifest, FileSource};
use crate::{ErrorKind, Result, State};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::fs;
use tokio_util::sync::CancellationToken;

const MINECRAFT_GAME_ID: u32 = 432;
const DEFAULT_CF_API_BASE: &str = "https://api.curse.tools/v1/cf";
const OFFICIAL_CF_API_BASE: &str = "https://api.curseforge.com/v1";
const CF_API_KEY_FILENAME: &str = "curseforge_api_key.txt";
pub const INSTANCE_SOURCES_FILENAME: &str = ".fewrinth-sources.json";
const MAX_DIRECT_DEPS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentOriginPlatform {
    Modrinth,
    Curseforge,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentOriginRecord {
    pub source: ContentOriginPlatform,
    pub project_id: String,
    #[serde(default)]
    pub file_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub web_url: Option<String>,
    #[serde(default)]
    pub version_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeSearchParams {
    pub project_type: String,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub game_version: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeModSummary {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub authors: Vec<String>,
    pub icon_url: Option<String>,
    pub download_count: u64,
    pub date_modified: String,
    pub website_url: Option<String>,
    pub categories: Vec<String>,
    pub class_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeSearchResponse {
    pub hits: Vec<CurseForgeModSummary>,
    pub index: u32,
    pub page_size: u32,
    pub total_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeDependency {
    pub mod_id: u64,
    pub relation_type: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeFileSummary {
    pub id: u64,
    pub mod_id: u64,
    pub display_name: String,
    pub file_name: String,
    pub file_length: u64,
    pub file_date: String,
    pub release_type: u8,
    pub download_url: Option<String>,
    pub game_versions: Vec<String>,
    pub sha1: Option<String>,
    pub dependencies: Vec<CurseForgeDependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeManualFile {
    pub project_id: u64,
    pub file_id: u64,
    pub title: String,
    pub file_name: String,
    pub download_page_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeInstallResult {
    pub status: String,
    pub installed_path: Option<String>,
    pub file_name: String,
    pub project_id: u64,
    pub file_id: u64,
    pub manual_url: Option<String>,
    pub dependencies_installed: Vec<String>,
    pub manual_dependencies: Vec<CurseForgeManualFile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeModpackInstallResult {
    pub status: String,
    pub manual_url: Option<String>,
    pub import_result: Option<ManifestImportResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfSearchApiResponse {
    #[serde(default)]
    data: Vec<CfModApi>,
    #[serde(default)]
    pagination: CfPaginationApi,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CfPaginationApi {
    #[serde(default)]
    index: u32,
    #[serde(default)]
    page_size: u32,
    #[serde(default)]
    total_count: u64,
}

#[derive(Debug, Deserialize)]
struct CfSingleModApiResponse {
    data: CfModApi,
}

#[derive(Debug, Deserialize)]
struct CfFilesApiResponse {
    #[serde(default)]
    data: Vec<CfFileApi>,
}

#[derive(Debug, Deserialize)]
struct CfSingleFileApiResponse {
    data: CfFileApi,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfModApi {
    id: u64,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    class_id: Option<u32>,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    date_modified: String,
    #[serde(default)]
    links: Option<CfLinksApi>,
    #[serde(default)]
    logo: Option<CfLogoApi>,
    #[serde(default)]
    authors: Vec<CfAuthorApi>,
    #[serde(default)]
    categories: Vec<CfCategoryApi>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLinksApi {
    #[serde(default)]
    website_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLogoApi {
    #[serde(default)]
    thumbnail_url: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CfAuthorApi {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfCategoryApi {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFileApi {
    id: u64,
    mod_id: u64,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    file_name: String,
    #[serde(default)]
    file_length: u64,
    #[serde(default)]
    file_date: String,
    #[serde(default = "default_release_type")]
    release_type: u8,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    hashes: Vec<CfHashApi>,
    #[serde(default)]
    dependencies: Vec<CfDependencyApi>,
}

fn default_release_type() -> u8 {
    1
}

#[derive(Debug, Deserialize)]
struct CfHashApi {
    value: String,
    algo: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfDependencyApi {
    mod_id: u64,
    relation_type: u8,
}

pub fn project_type_to_class_id(project_type: &str) -> u32 {
    match project_type.to_ascii_lowercase().as_str() {
        "modpack" => 4471,
        "resourcepack" => 12,
        "shader" | "shaderpack" => 6552,
        "datapack" => 6945,
        _ => 6,
    }
}

pub fn project_type_to_folder(project_type: &str) -> &'static str {
    match project_type.to_ascii_lowercase().as_str() {
        "resourcepack" => "resourcepacks",
        "shader" | "shaderpack" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    }
}

pub fn loader_to_cf_type(loader: &str) -> Option<u32> {
    match loader.to_ascii_lowercase().as_str() {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

pub fn sort_to_cf_field(sort: &str) -> u32 {
    match sort.to_ascii_lowercase().as_str() {
        "featured" => 1,
        "updated" | "newest" => 3,
        "name" => 4,
        "downloads" => 6,
        _ => 2,
    }
}

pub fn fallback_cdn_url(file_id: u64, file_name: &str) -> String {
    let major = file_id / 1000;
    let minor = file_id % 1000;
    let encoded = urlencoding::encode(file_name);
    format!("https://edge.forgecdn.net/files/{major}/{minor}/{encoded}")
}

pub fn curseforge_file_page_url(project_id: u64, file_id: u64) -> String {
    format!("https://www.curseforge.com/projects/{project_id}/files/{file_id}")
}

fn normalize_source_key(rel_path: &str) -> String {
    rel_path
        .replace('\\', "/")
        .trim_start_matches('/')
        .trim_end_matches(".disabled")
        .to_ascii_lowercase()
}

fn api_key_file_path(config_dir: &Path) -> PathBuf {
    config_dir.join(CF_API_KEY_FILENAME)
}

async fn load_api_key() -> Option<String> {
    let state = State::get().await.ok()?;
    let path = api_key_file_path(&state.directories.config_dir);
    let raw = fs::read_to_string(path).await.ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub async fn get_api_key_status() -> Result<bool> {
    Ok(load_api_key().await.is_some())
}

pub async fn set_api_key(key: Option<String>) -> Result<bool> {
    let state = State::get().await?;
    let path = api_key_file_path(&state.directories.config_dir);
    let cleaned = key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    match cleaned {
        Some(value) => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await?;
            }
            fs::write(&path, value).await?;
            Ok(true)
        }
        None => {
            if path.exists() {
                let _ = fs::remove_file(&path).await;
            }
            Ok(false)
        }
    }
}

async fn cf_get_json<T: for<'de> Deserialize<'de>>(
    endpoint: &str,
    query: &[(&str, String)],
) -> Result<T> {
    let api_key = load_api_key().await;
    let base = if api_key.is_some() {
        OFFICIAL_CF_API_BASE
    } else {
        DEFAULT_CF_API_BASE
    };
    let url = format!("{base}{endpoint}");
    let mut req = SOURCES_CLIENT
        .get(&url)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(20));

    if !query.is_empty() {
        req = req.query(query);
    }
    if let Some(key) = api_key {
        req = req.header("x-api-key", key);
    }

    let resp = req.send().await.map_err(|err| {
        ErrorKind::InputError(format!("CurseForge request failed: {err}"))
    })?;

    if !resp.status().is_success() {
        return Err(ErrorKind::InputError(format!(
            "CurseForge API returned HTTP {}",
            resp.status().as_u16()
        ))
        .into());
    }

    resp.json::<T>().await.map_err(|err| {
        ErrorKind::InputError(format!(
            "Failed to parse CurseForge API response: {err}"
        ))
        .into()
    })
}

fn map_mod_api(raw: CfModApi) -> CurseForgeModSummary {
    let icon_url = raw.logo.and_then(|logo| logo.thumbnail_url.or(logo.url));
    let website_url = raw
        .links
        .and_then(|links| links.website_url)
        .filter(|url| !url.trim().is_empty())
        .or_else(|| {
            if raw.slug.is_empty() {
                Some(format!("https://www.curseforge.com/projects/{}", raw.id))
            } else {
                Some(format!(
                    "https://www.curseforge.com/minecraft/mc-mods/{}",
                    raw.slug
                ))
            }
        });
    let authors = raw
        .authors
        .into_iter()
        .map(|a| a.name)
        .filter(|name| !name.is_empty())
        .collect();
    let categories = raw
        .categories
        .into_iter()
        .map(|c| c.name)
        .filter(|name| !name.is_empty())
        .collect();

    CurseForgeModSummary {
        id: raw.id,
        slug: raw.slug,
        name: raw.name,
        summary: raw.summary,
        authors,
        icon_url,
        download_count: raw.download_count,
        date_modified: raw.date_modified,
        website_url,
        categories,
        class_id: raw.class_id,
    }
}

fn map_file_api(raw: CfFileApi) -> CurseForgeFileSummary {
    let sha1 = raw
        .hashes
        .into_iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.trim().to_ascii_lowercase())
        .filter(|h| h.len() == 40);
    let download_url = raw
        .download_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    let display_name = if raw.display_name.trim().is_empty() {
        raw.file_name.clone()
    } else {
        raw.display_name
    };

    CurseForgeFileSummary {
        id: raw.id,
        mod_id: raw.mod_id,
        display_name,
        file_name: raw.file_name,
        file_length: raw.file_length,
        file_date: raw.file_date,
        release_type: raw.release_type,
        download_url,
        game_versions: raw.game_versions,
        sha1,
        dependencies: raw
            .dependencies
            .into_iter()
            .map(|dep| CurseForgeDependency {
                mod_id: dep.mod_id,
                relation_type: dep.relation_type,
            })
            .collect(),
    }
}

pub async fn search_mods(
    params: CurseForgeSearchParams,
) -> Result<CurseForgeSearchResponse> {
    let class_id = project_type_to_class_id(&params.project_type);
    let page_size = params.page_size.unwrap_or(20).clamp(1, 50);
    let index = params.index.unwrap_or(0);
    let sort_field =
        sort_to_cf_field(params.sort.as_deref().unwrap_or("popularity"));

    let mut query: Vec<(&str, String)> = vec![
        ("gameId", MINECRAFT_GAME_ID.to_string()),
        ("classId", class_id.to_string()),
        ("sortField", sort_field.to_string()),
        ("sortOrder", "desc".to_string()),
        ("pageSize", page_size.to_string()),
        ("index", index.to_string()),
    ];

    if let Some(search_filter) = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        query.push(("searchFilter", search_filter.to_string()));
    }
    if let Some(gv) = params
        .game_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        query.push(("gameVersion", gv.to_string()));
    }
    if matches!(params.project_type.as_str(), "mod" | "modpack")
        && let Some(loader) =
            params.loader.as_deref().and_then(loader_to_cf_type)
    {
        query.push(("modLoaderType", loader.to_string()));
    }

    let response: CfSearchApiResponse =
        cf_get_json("/mods/search", &query).await?;

    Ok(CurseForgeSearchResponse {
        hits: response.data.into_iter().map(map_mod_api).collect(),
        index: response.pagination.index,
        page_size: if response.pagination.page_size == 0 {
            page_size
        } else {
            response.pagination.page_size
        },
        total_count: response.pagination.total_count,
    })
}

pub async fn get_mod(project_id: u64) -> Result<CurseForgeModSummary> {
    let response: CfSingleModApiResponse =
        cf_get_json(&format!("/mods/{project_id}"), &[]).await?;
    Ok(map_mod_api(response.data))
}

pub async fn get_mod_files(
    project_id: u64,
    game_version: Option<String>,
    loader: Option<String>,
    page_size: Option<u32>,
) -> Result<Vec<CurseForgeFileSummary>> {
    let mut query: Vec<(&str, String)> =
        vec![("pageSize", page_size.unwrap_or(25).clamp(1, 50).to_string())];

    if let Some(gv) = game_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        query.push(("gameVersion", gv.to_string()));
    }
    if let Some(loader_id) = loader.as_deref().and_then(loader_to_cf_type) {
        query.push(("modLoaderType", loader_id.to_string()));
    }

    let response: CfFilesApiResponse =
        cf_get_json(&format!("/mods/{project_id}/files"), &query).await?;

    Ok(response.data.into_iter().map(map_file_api).collect())
}

async fn get_single_file(
    project_id: u64,
    file_id: u64,
) -> Result<CurseForgeFileSummary> {
    let response: CfSingleFileApiResponse =
        cf_get_json(&format!("/mods/{project_id}/files/{file_id}"), &[])
            .await?;
    Ok(map_file_api(response.data))
}

fn pick_best_file(
    files: &[CurseForgeFileSummary],
) -> Option<&CurseForgeFileSummary> {
    files
        .iter()
        .find(|f| f.release_type == 1)
        .or_else(|| files.iter().find(|f| f.release_type == 2))
        .or_else(|| files.first())
}

enum DownloadOutcome {
    Bytes(Vec<u8>),
    ManualRequired,
}

async fn download_cf_file_bytes(
    file: &CurseForgeFileSummary,
) -> Result<DownloadOutcome> {
    let mut candidates = Vec::new();
    if let Some(url) = &file.download_url {
        candidates.push(url.clone());
    }
    if !file.file_name.trim().is_empty() {
        let fallback = fallback_cdn_url(file.id, &file.file_name);
        if !candidates.contains(&fallback) {
            candidates.push(fallback);
        }
    }

    for url in candidates {
        let resp = match SOURCES_CLIENT
            .get(&url)
            .timeout(Duration::from_secs(60))
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(_) => continue,
        };

        if !resp.status().is_success() {
            continue;
        }

        let bytes = match resp.bytes().await {
            Ok(b) => b.to_vec(),
            Err(_) => continue,
        };

        if let Some(expected_sha1) = &file.sha1 {
            let actual = sha1_smol::Sha1::from(&bytes).digest().to_string();
            if !actual.eq_ignore_ascii_case(expected_sha1) {
                return Err(ErrorKind::InputError(format!(
                    "SHA-1 mismatch for CurseForge file {}",
                    file.file_name
                ))
                .into());
            }
        }

        return Ok(DownloadOutcome::Bytes(bytes));
    }

    Ok(DownloadOutcome::ManualRequired)
}

pub async fn read_sources_file(
    instance_dir: &Path,
) -> HashMap<String, ContentOriginRecord> {
    let path = instance_dir.join(INSTANCE_SOURCES_FILENAME);
    let Ok(raw) = fs::read_to_string(path).await else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub async fn record_content_sources(
    instance_dir: &Path,
    entries: Vec<(String, ContentOriginRecord)>,
) -> Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut map = read_sources_file(instance_dir).await;
    for (rel_path, record) in entries {
        map.insert(normalize_source_key(&rel_path), record);
    }
    let path = instance_dir.join(INSTANCE_SOURCES_FILENAME);
    let data = serde_json::to_vec_pretty(&map)?;
    fs::write(path, data).await?;
    Ok(())
}

pub async fn load_instance_content_sources(
    instance_id: &str,
) -> Result<HashMap<String, ContentOriginRecord>> {
    let instance_dir = get_full_path(instance_id).await?;
    let mut map = read_sources_file(&instance_dir).await;

    if let Ok(Some(manifest)) = FewrinthManifest::load(&instance_dir).await {
        for file in manifest.files {
            let key = normalize_source_key(file.path.as_str());
            if map.contains_key(&key) {
                continue;
            }
            for src in file.sources {
                if let FileSource::Curseforge {
                    project_id,
                    file_id,
                    ..
                } = src
                {
                    map.insert(
                        key.clone(),
                        ContentOriginRecord {
                            source: ContentOriginPlatform::Curseforge,
                            project_id: project_id.to_string(),
                            file_id: Some(file_id.to_string()),
                            title: None,
                            author: None,
                            icon_url: None,
                            web_url: Some(format!(
                                "https://www.curseforge.com/projects/{project_id}"
                            )),
                            version_name: None,
                        },
                    );
                    break;
                }
            }
        }
    }

    Ok(map)
}

pub async fn install_file(
    instance_id: &str,
    project_id: u64,
    file_id: Option<u64>,
    project_type: &str,
    install_dependencies: bool,
) -> Result<CurseForgeInstallResult> {
    let instance_meta = get_instance(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = get_full_path(instance_id).await?;
    let game_version = instance_meta.applied_content_set.game_version.clone();
    let loader_str = instance_meta
        .applied_content_set
        .loader
        .as_str()
        .to_string();

    let mod_info = get_mod(project_id).await.ok();

    let file = if let Some(fid) = file_id {
        get_single_file(project_id, fid).await?
    } else {
        let loader_filter = if project_type == "mod" {
            Some(loader_str.clone())
        } else {
            None
        };
        let mut files = get_mod_files(
            project_id,
            Some(game_version.clone()),
            loader_filter.clone(),
            Some(25),
        )
        .await?;
        if files.is_empty() && project_type != "mod" {
            files = get_mod_files(project_id, None, None, Some(25)).await?;
        }
        pick_best_file(&files).cloned().ok_or_else(|| {
            ErrorKind::InputError(format!(
                "No compatible CurseForge file found for Minecraft {game_version} ({loader_str})"
            ))
        })?
    };

    let safe_name = file.file_name.replace(['\\', '/'], "_");
    let folder = project_type_to_folder(project_type);
    let rel_path = format!("{folder}/{safe_name}");
    let dest_path = instance_dir.join(folder).join(&safe_name);

    match download_cf_file_bytes(&file).await? {
        DownloadOutcome::ManualRequired => {
            return Ok(CurseForgeInstallResult {
                status: "manual_required".to_string(),
                installed_path: None,
                file_name: safe_name,
                project_id,
                file_id: file.id,
                manual_url: Some(curseforge_file_page_url(project_id, file.id)),
                dependencies_installed: Vec::new(),
                manual_dependencies: Vec::new(),
            });
        }
        DownloadOutcome::Bytes(bytes) => {
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent).await?;
            }
            fs::write(&dest_path, &bytes).await?;
        }
    }

    let mut source_records = vec![(
        rel_path.clone(),
        ContentOriginRecord {
            source: ContentOriginPlatform::Curseforge,
            project_id: project_id.to_string(),
            file_id: Some(file.id.to_string()),
            title: mod_info.as_ref().map(|m| m.name.clone()),
            author: mod_info.as_ref().and_then(|m| m.authors.first().cloned()),
            icon_url: mod_info.as_ref().and_then(|m| m.icon_url.clone()),
            web_url: mod_info.as_ref().and_then(|m| m.website_url.clone()),
            version_name: Some(file.display_name.clone()),
        },
    )];

    let mut dependencies_installed = Vec::new();
    let mut manual_dependencies = Vec::new();

    if install_dependencies && project_type == "mod" {
        let existing_sources = read_sources_file(&instance_dir).await;
        let mut installed_cf_ids: HashSet<u64> = existing_sources
            .values()
            .filter(|rec| rec.source == ContentOriginPlatform::Curseforge)
            .filter_map(|rec| rec.project_id.parse::<u64>().ok())
            .collect();
        installed_cf_ids.insert(project_id);

        let required_dep_ids: Vec<u64> = file
            .dependencies
            .iter()
            .filter(|dep| dep.relation_type == 3)
            .map(|dep| dep.mod_id)
            .filter(|dep_id| !installed_cf_ids.contains(dep_id))
            .take(MAX_DIRECT_DEPS)
            .collect();

        for dep_id in required_dep_ids {
            if !installed_cf_ids.insert(dep_id) {
                continue;
            }
            let Ok(dep_files) = get_mod_files(
                dep_id,
                Some(game_version.clone()),
                Some(loader_str.clone()),
                Some(15),
            )
            .await
            else {
                continue;
            };
            let Some(dep_file) = pick_best_file(&dep_files) else {
                continue;
            };
            let dep_info = get_mod(dep_id).await.ok();
            let dep_safe_name = dep_file.file_name.replace(['\\', '/'], "_");
            let dep_rel_path = format!("mods/{dep_safe_name}");
            let dep_dest = instance_dir.join("mods").join(&dep_safe_name);
            if dep_dest.exists() {
                continue;
            }
            match download_cf_file_bytes(dep_file).await {
                Ok(DownloadOutcome::Bytes(bytes)) => {
                    if let Some(parent) = dep_dest.parent() {
                        let _ = fs::create_dir_all(parent).await;
                    }
                    if fs::write(&dep_dest, &bytes).await.is_ok() {
                        let title = dep_info
                            .as_ref()
                            .map(|m| m.name.clone())
                            .unwrap_or_else(|| dep_safe_name.clone());
                        dependencies_installed.push(title);
                        source_records.push((
                            dep_rel_path,
                            ContentOriginRecord {
                                source: ContentOriginPlatform::Curseforge,
                                project_id: dep_id.to_string(),
                                file_id: Some(dep_file.id.to_string()),
                                title: dep_info
                                    .as_ref()
                                    .map(|m| m.name.clone()),
                                author: dep_info
                                    .as_ref()
                                    .and_then(|m| m.authors.first().cloned()),
                                icon_url: dep_info
                                    .as_ref()
                                    .and_then(|m| m.icon_url.clone()),
                                web_url: dep_info
                                    .as_ref()
                                    .and_then(|m| m.website_url.clone()),
                                version_name: Some(
                                    dep_file.display_name.clone(),
                                ),
                            },
                        ));
                    }
                }
                Ok(DownloadOutcome::ManualRequired) => {
                    manual_dependencies.push(CurseForgeManualFile {
                        project_id: dep_id,
                        file_id: dep_file.id,
                        title: dep_info
                            .as_ref()
                            .map(|m| m.name.clone())
                            .unwrap_or_else(|| format!("CurseForge #{dep_id}")),
                        file_name: dep_safe_name,
                        download_page_url: curseforge_file_page_url(
                            dep_id,
                            dep_file.id,
                        ),
                    });
                }
                Err(_) => {}
            }
        }
    }

    record_content_sources(&instance_dir, source_records).await?;
    let _ = sync_content_files(instance_id).await;

    Ok(CurseForgeInstallResult {
        status: "installed".to_string(),
        installed_path: Some(rel_path),
        file_name: safe_name,
        project_id,
        file_id: file.id,
        manual_url: None,
        dependencies_installed,
        manual_dependencies,
    })
}

pub async fn install_modpack(
    project_id: u64,
    file_id: Option<u64>,
    instance_name: Option<String>,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> Result<CurseForgeModpackInstallResult> {
    let mod_info = get_mod(project_id).await.ok();
    let file = if let Some(fid) = file_id {
        get_single_file(project_id, fid).await?
    } else {
        let files = get_mod_files(project_id, None, None, Some(20)).await?;
        pick_best_file(&files).cloned().ok_or_else(|| {
            ErrorKind::InputError(
                "No downloadable CurseForge modpack files found".to_string(),
            )
        })?
    };

    let bytes = match download_cf_file_bytes(&file).await? {
        DownloadOutcome::Bytes(b) => b,
        DownloadOutcome::ManualRequired => {
            return Ok(CurseForgeModpackInstallResult {
                status: "manual_required".to_string(),
                manual_url: Some(curseforge_file_page_url(project_id, file.id)),
                import_result: None,
            });
        }
    };

    let tmp_dir = tempfile::tempdir()?;
    let safe_name = file.file_name.replace(['\\', '/'], "_");
    let zip_name = if safe_name.to_ascii_lowercase().ends_with(".zip") {
        safe_name
    } else {
        format!("{safe_name}.zip")
    };
    let zip_path = tmp_dir.path().join(zip_name);
    fs::write(&zip_path, &bytes).await?;

    let resolved_name = instance_name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| mod_info.map(|m| m.name));

    let import_result =
        manifest_import_pack(&zip_path, resolved_name, cancel, on_event)
            .await?;

    Ok(CurseForgeModpackInstallResult {
        status: "installed".to_string(),
        manual_url: None,
        import_result: Some(import_result),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeOutdatedItem {
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub project_type: String,
    pub project_id: u64,
    pub current_file_id: u64,
    pub current_version: Option<String>,
    pub latest_file_id: u64,
    pub latest_version: String,
    pub latest_file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeMigrationCandidate {
    pub file_path: String,
    pub file_name: String,
    pub project_type: String,
    pub cf_project_id: String,
    pub cf_title: String,
    pub modrinth_project_id: String,
    pub modrinth_slug: String,
    pub modrinth_title: String,
    pub modrinth_icon_url: Option<String>,
    pub modrinth_version_id: String,
    pub modrinth_version_number: String,
    pub confidence: String,
}

fn folder_to_project_type(rel_path: &str) -> &'static str {
    let lower = rel_path.to_ascii_lowercase();
    if lower.starts_with("resourcepacks/") {
        "resourcepack"
    } else if lower.starts_with("shaderpacks/") {
        "shader"
    } else if lower.starts_with("datapacks/") {
        "datapack"
    } else {
        "mod"
    }
}

async fn remove_source_entry(instance_dir: &Path, rel_path: &str) {
    let mut map = read_sources_file(instance_dir).await;
    if map.remove(&normalize_source_key(rel_path)).is_some()
        && let Ok(data) = serde_json::to_vec_pretty(&map)
    {
        let _ =
            fs::write(instance_dir.join(INSTANCE_SOURCES_FILENAME), data).await;
    }
}

/// Checks CurseForge-sourced items in an instance for newer compatible files.
pub async fn check_instance_updates(
    instance_id: &str,
) -> Result<Vec<CurseForgeOutdatedItem>> {
    use futures::{StreamExt, stream};

    let meta = get_instance(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = get_full_path(instance_id).await?;
    let sources = load_instance_content_sources(instance_id).await?;
    if sources.is_empty() {
        return Ok(Vec::new());
    }

    let game_version = meta.applied_content_set.game_version;
    let loader = meta.applied_content_set.loader.as_str().to_string();

    let mut tracked: Vec<(String, String, u64, u64, ContentOriginRecord)> =
        Vec::new();
    for (rel_key, rec) in sources {
        if rec.source != ContentOriginPlatform::Curseforge {
            continue;
        }
        let Ok(project_id) = rec.project_id.parse::<u64>() else {
            continue;
        };
        let Some(current_file_id) =
            rec.file_id.as_deref().and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };

        // Resolve actual path on disk (enabled or .disabled).
        let candidate_enabled = instance_dir.join(&rel_key);
        let candidate_disabled =
            instance_dir.join(format!("{rel_key}.disabled"));
        let actual_rel = if candidate_enabled.is_file() {
            rel_key.clone()
        } else if candidate_disabled.is_file() {
            format!("{rel_key}.disabled")
        } else {
            continue;
        };

        let file_name = Path::new(&actual_rel)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| actual_rel.clone());
        tracked.push((actual_rel, file_name, project_id, current_file_id, rec));
    }

    let updates: Vec<CurseForgeOutdatedItem> = stream::iter(tracked)
        .map(|(file_path, file_name, project_id, current_file_id, rec)| {
            let gv = game_version.clone();
            let ld = loader.clone();
            async move {
                let ptype = folder_to_project_type(&file_path);
                let loader_opt = (ptype == "mod").then_some(ld);
                let files =
                    get_mod_files(project_id, Some(gv), loader_opt, Some(10))
                        .await
                        .ok()?;
                let best = pick_best_file(&files)?;
                if best.id <= current_file_id {
                    return None;
                }
                let name = rec.title.unwrap_or_else(|| file_name.clone());
                Some(CurseForgeOutdatedItem {
                    name,
                    file_name,
                    file_path,
                    project_type: ptype.to_string(),
                    project_id,
                    current_file_id,
                    current_version: rec.version_name,
                    latest_file_id: best.id,
                    latest_version: best.display_name.clone(),
                    latest_file_name: best.file_name.clone(),
                })
            }
        })
        .buffer_unordered(6)
        .filter_map(|item| async move { item })
        .collect()
        .await;

    Ok(updates)
}

/// Updates an installed CurseForge file to a newer CurseForge `file_id`, removing
/// the old file when the filename changes.
pub async fn update_curseforge_mod(
    instance_id: &str,
    old_file_path: &str,
    project_id: u64,
    new_file_id: u64,
    project_type: &str,
) -> Result<CurseForgeInstallResult> {
    let instance_dir = get_full_path(instance_id).await?;
    let was_disabled = old_file_path.ends_with(".disabled");

    let result = install_file(
        instance_id,
        project_id,
        Some(new_file_id),
        project_type,
        false,
    )
    .await?;

    if result.status == "installed"
        && let Some(new_rel) = &result.installed_path
    {
        if normalize_source_key(old_file_path) != normalize_source_key(new_rel)
        {
            let old_full = instance_dir.join(old_file_path);
            if old_full.is_file() {
                let _ = fs::remove_file(old_full).await;
            }
            remove_source_entry(&instance_dir, old_file_path).await;
        }
        if was_disabled {
            let new_full = instance_dir.join(new_rel);
            let disabled_full =
                instance_dir.join(format!("{new_rel}.disabled"));
            if new_full.is_file() && !disabled_full.exists() {
                let _ = fs::rename(&new_full, &disabled_full).await;
            }
        }
        let _ = sync_content_files(instance_id).await;
    }

    Ok(result)
}

#[derive(Debug, Deserialize)]
struct ModrinthSearchResp {
    #[serde(default)]
    hits: Vec<ModrinthSearchHit>,
}

#[derive(Debug, Deserialize)]
struct ModrinthSearchHit {
    project_id: String,
    slug: String,
    title: String,
    #[serde(default)]
    icon_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ModrinthVersionBrief {
    id: String,
    version_number: String,
}

fn normalize_match_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Searches Modrinth for matching versions of CurseForge-sourced content in an instance.
pub async fn find_modrinth_migrations(
    instance_id: &str,
) -> Result<Vec<CurseForgeMigrationCandidate>> {
    use futures::{StreamExt, stream};

    let meta = get_instance(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = get_full_path(instance_id).await?;
    let sources = load_instance_content_sources(instance_id).await?;
    let game_version = meta.applied_content_set.game_version;
    let loader = meta.applied_content_set.loader.as_str().to_string();

    let mut cf_items: Vec<(String, String, ContentOriginRecord)> = Vec::new();
    for (rel_key, rec) in sources {
        if rec.source != ContentOriginPlatform::Curseforge {
            continue;
        }
        let enabled_path = instance_dir.join(&rel_key);
        let disabled_path = instance_dir.join(format!("{rel_key}.disabled"));
        let actual_rel = if enabled_path.is_file() {
            rel_key
        } else if disabled_path.is_file() {
            format!("{rel_key}.disabled")
        } else {
            continue;
        };
        let file_name = Path::new(&actual_rel)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| actual_rel.clone());
        cf_items.push((actual_rel, file_name, rec));
    }

    let mut candidates: Vec<CurseForgeMigrationCandidate> =
        stream::iter(cf_items)
            .map(|(file_path, file_name, rec)| {
                let gv = game_version.clone();
                let ld = loader.clone();
                async move {
                    let ptype = folder_to_project_type(&file_path);
                    let title = rec.title.clone().unwrap_or_else(|| {
                        file_name
                            .trim_end_matches(".disabled")
                            .trim_end_matches(".jar")
                            .trim_end_matches(".zip")
                            .to_string()
                    });
                    let norm_target = normalize_match_name(&title);
                    if norm_target.len() < 2 {
                        return None;
                    }

                    let mut facets = vec![
                        format!("[\"project_type:{ptype}\"]"),
                        format!("[\"versions:{gv}\"]"),
                    ];
                    if ptype == "mod" && ld != "vanilla" {
                        facets.push(format!("[\"categories:{ld}\"]"));
                    }
                    let facets_json = format!("[{}]", facets.join(","));

                    let search_resp = SOURCES_CLIENT
                        .get("https://api.modrinth.com/v2/search")
                        .query(&[
                            ("query", title.as_str()),
                            ("facets", facets_json.as_str()),
                            ("limit", "5"),
                        ])
                        .timeout(Duration::from_secs(15))
                        .send()
                        .await
                        .ok()?
                        .json::<ModrinthSearchResp>()
                        .await
                        .ok()?;

                    let mut best_hit: Option<(ModrinthSearchHit, &str)> = None;
                    for hit in search_resp.hits {
                        let norm_hit_title = normalize_match_name(&hit.title);
                        let norm_hit_slug = normalize_match_name(&hit.slug);
                        if norm_hit_title == norm_target
                            || norm_hit_slug == norm_target
                        {
                            best_hit = Some((hit, "high"));
                            break;
                        }
                        if best_hit.is_none()
                            && (norm_hit_title.contains(&norm_target)
                                || norm_target.contains(&norm_hit_title))
                        {
                            best_hit = Some((hit, "medium"));
                        }
                    }

                    let (hit, confidence) = best_hit?;

                    let gv_param = format!("[\"{gv}\"]");
                    let mut ver_query: Vec<(&str, String)> =
                        vec![("game_versions", gv_param)];
                    if ptype == "mod" && ld != "vanilla" {
                        ver_query.push(("loaders", format!("[\"{ld}\"]")));
                    }

                    let versions = SOURCES_CLIENT
                        .get(format!(
                            "https://api.modrinth.com/v2/project/{}/version",
                            hit.project_id
                        ))
                        .query(&ver_query)
                        .timeout(Duration::from_secs(15))
                        .send()
                        .await
                        .ok()?
                        .json::<Vec<ModrinthVersionBrief>>()
                        .await
                        .ok()?;

                    let version = versions.into_iter().next()?;

                    Some(CurseForgeMigrationCandidate {
                        file_path,
                        file_name,
                        project_type: ptype.to_string(),
                        cf_project_id: rec.project_id,
                        cf_title: title,
                        modrinth_project_id: hit.project_id,
                        modrinth_slug: hit.slug,
                        modrinth_title: hit.title,
                        modrinth_icon_url: hit.icon_url,
                        modrinth_version_id: version.id,
                        modrinth_version_number: version.version_number,
                        confidence: confidence.to_string(),
                    })
                }
            })
            .buffer_unordered(4)
            .filter_map(|item| async move { item })
            .collect()
            .await;

    candidates.sort_by(|a, b| {
        b.confidence.cmp(&a.confidence).then_with(|| {
            a.cf_title.to_lowercase().cmp(&b.cf_title.to_lowercase())
        })
    });
    Ok(candidates)
}

/// Replaces a CurseForge-installed file with its matching Modrinth version.
pub async fn migrate_curseforge_mod_to_modrinth(
    instance_id: &str,
    old_file_path: &str,
    modrinth_version_id: &str,
) -> Result<String> {
    let instance_dir = get_full_path(instance_id).await?;
    let new_path = crate::api::instance::add_project_from_version(
        instance_id,
        modrinth_version_id,
        crate::util::fetch::DownloadReason::Standalone,
        None,
    )
    .await?;

    if normalize_source_key(old_file_path) != normalize_source_key(&new_path) {
        let old_full = instance_dir.join(old_file_path);
        if old_full.is_file() {
            let _ = fs::remove_file(old_full).await;
        }
    }
    remove_source_entry(&instance_dir, old_file_path).await;
    let _ = sync_content_files(instance_id).await;
    Ok(new_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_project_types_and_loaders() {
        assert_eq!(project_type_to_class_id("mod"), 6);
        assert_eq!(project_type_to_class_id("modpack"), 4471);
        assert_eq!(project_type_to_class_id("resourcepack"), 12);
        assert_eq!(project_type_to_class_id("shader"), 6552);
        assert_eq!(project_type_to_class_id("datapack"), 6945);
        assert_eq!(loader_to_cf_type("forge"), Some(1));
        assert_eq!(loader_to_cf_type("fabric"), Some(4));
        assert_eq!(loader_to_cf_type("quilt"), Some(5));
        assert_eq!(loader_to_cf_type("neoforge"), Some(6));
        assert_eq!(loader_to_cf_type("vanilla"), None);
    }

    #[test]
    fn constructs_cdn_fallback_url() {
        assert_eq!(
            fallback_cdn_url(9092530, "wick-1.0.1+mc1.21.jar"),
            "https://edge.forgecdn.net/files/9092/530/wick-1.0.1%2Bmc1.21.jar"
        );
    }

    #[tokio::test]
    async fn sources_sidecar_roundtrip_normalizes_keys() {
        let dir = tempfile::tempdir().unwrap();
        record_content_sources(
            dir.path(),
            vec![(
                "mods\\JEI-1.21.1.jar.disabled".to_string(),
                ContentOriginRecord {
                    source: ContentOriginPlatform::Curseforge,
                    project_id: "238222".to_string(),
                    file_id: Some("555".to_string()),
                    title: Some("Just Enough Items (JEI)".to_string()),
                    author: Some("mezz".to_string()),
                    icon_url: None,
                    web_url: Some(
                        "https://www.curseforge.com/minecraft/mc-mods/jei"
                            .to_string(),
                    ),
                    version_name: Some("jei-1.21.1".to_string()),
                },
            )],
        )
        .await
        .unwrap();

        let loaded = read_sources_file(dir.path()).await;
        let rec = loaded.get("mods/jei-1.21.1.jar").expect("normalized key");
        assert_eq!(rec.source, ContentOriginPlatform::Curseforge);
        assert_eq!(rec.project_id, "238222");
    }
}
