use crate::api::Result;
use dashmap::DashMap;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;
use tauri::Runtime;
use tauri::ipc::Channel;
use theseus::bisect::{self, BisectState};
use theseus::cas::gc::{CasStats, CasUsageSummary, GcReport};
use theseus::cas::sources::{ApplyEvent, ApplyReport};
use theseus::curseforge::{
    self, ContentOriginRecord, CurseForgeFileSummary, CurseForgeInstallResult,
    CurseForgeMigrationCandidate, CurseForgeModpackInstallResult,
    CurseForgeOutdatedItem, CurseForgeSearchParams, CurseForgeSearchResponse,
};
use theseus::fewrinth::{
    self, CasIndexReport, ConfigFileContent, ConfigFileEntry,
    DownloadPreferences, ManifestImportResult, RemoteManifestConfig,
    RemoteManifestDiff, SyncOptions,
};
use theseus::manifest::FewrinthManifest;
use theseus::process_monitor::{self, ProcessResourceMetric};
use theseus::server_export::{
    self, ServerExportOptions, ServerExportPreview, ServerExportResult,
};
use theseus::world_tools::{self, WorldDetailedInfo};
use tokio_util::sync::CancellationToken;

static ACTIVE_OPS: LazyLock<DashMap<String, CancellationToken>> =
    LazyLock::new(DashMap::new);

struct ActiveOpGuard {
    op_id: String,
}

impl Drop for ActiveOpGuard {
    fn drop(&mut self) {
        ACTIVE_OPS.remove(&self.op_id);
    }
}

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("fewrinth")
        .invoke_handler(tauri::generate_handler![
            cas_stats,
            cas_usage_summary,
            cas_gc,
            cas_index_all_instances,
            manifest_load_for_instance,
            manifest_generate_for_instance,
            manifest_export_json,
            manifest_export_mrpack_for_instance,
            manifest_sync_for_instance,
            manifest_import_pack,
            manifest_cancel_operation,
            curseforge_search,
            curseforge_get_files,
            curseforge_install_file,
            curseforge_install_modpack,
            instance_content_sources,
            curseforge_get_api_key_status,
            curseforge_set_api_key,
            download_get_preferences,
            download_set_preferences,
            translate_texts,
            curseforge_check_instance_updates,
            curseforge_update_mod,
            curseforge_find_modrinth_migrations,
            curseforge_migrate_to_modrinth,
            bisect_status,
            bisect_start,
            bisect_step,
            bisect_finish,
            bisect_cancel,
            config_list_files,
            config_read_file,
            config_save_file,
            config_revert_file,
            server_export_preview,
            server_export_pack,
            manifest_get_remote,
            manifest_set_remote,
            manifest_check_remote_update,
            manifest_pull_remote,
            manifest_import_from_url,
            worlds_get_details,
            worlds_export_zip,
            worlds_import_zip,
            worlds_copy_to_instance,
            process_get_metrics,
        ])
        .build()
}

#[tauri::command]
pub async fn cas_stats() -> Result<CasStats> {
    Ok(fewrinth::cas_stats().await?)
}

#[tauri::command]
pub async fn cas_usage_summary() -> Result<CasUsageSummary> {
    Ok(fewrinth::cas_usage_summary().await?)
}

#[tauri::command]
pub async fn cas_gc(min_age_secs: Option<u64>) -> Result<GcReport> {
    Ok(fewrinth::cas_gc(min_age_secs.unwrap_or(0)).await?)
}

#[tauri::command]
pub async fn cas_index_all_instances() -> Result<CasIndexReport> {
    Ok(fewrinth::cas_index_all_instances().await?)
}

#[tauri::command]
pub async fn manifest_load_for_instance(
    instance_id: &str,
) -> Result<Option<FewrinthManifest>> {
    Ok(fewrinth::manifest_load_for_instance(instance_id).await?)
}

#[tauri::command]
pub async fn manifest_generate_for_instance(
    instance_id: &str,
    link_into_cas: Option<bool>,
) -> Result<FewrinthManifest> {
    let (manifest, _) = fewrinth::manifest_generate_for_instance(
        instance_id,
        link_into_cas.unwrap_or(true),
    )
    .await?;
    Ok(manifest)
}

#[tauri::command]
pub async fn manifest_export_json(
    instance_id: &str,
    output_path: &str,
) -> Result<FewrinthManifest> {
    Ok(
        fewrinth::manifest_export_json(instance_id, Path::new(output_path))
            .await?,
    )
}

#[tauri::command]
pub async fn manifest_export_mrpack_for_instance(
    instance_id: &str,
    output_path: &str,
) -> Result<()> {
    fewrinth::manifest_export_mrpack_for_instance(
        instance_id,
        Path::new(output_path),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn manifest_sync_for_instance(
    instance_id: &str,
    options: Option<SyncOptions>,
    op_id: String,
    on_event: Channel<ApplyEvent>,
) -> Result<ApplyReport> {
    let token = CancellationToken::new();
    ACTIVE_OPS.insert(op_id.clone(), token.clone());
    let _guard = ActiveOpGuard { op_id };

    Ok(fewrinth::manifest_sync_for_instance(
        instance_id,
        options.unwrap_or_default(),
        Some(&token),
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await?)
}

#[tauri::command]
pub async fn manifest_import_pack(
    input_path: &str,
    instance_name: Option<String>,
    op_id: String,
    on_event: Channel<ApplyEvent>,
) -> Result<ManifestImportResult> {
    let token = CancellationToken::new();
    ACTIVE_OPS.insert(op_id.clone(), token.clone());
    let _guard = ActiveOpGuard { op_id };

    Ok(fewrinth::manifest_import_pack(
        Path::new(input_path),
        instance_name,
        Some(&token),
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await?)
}

#[tauri::command]
pub async fn manifest_cancel_operation(op_id: String) -> Result<bool> {
    if let Some((_, token)) = ACTIVE_OPS.remove(&op_id) {
        token.cancel();
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
pub async fn curseforge_search(
    params: CurseForgeSearchParams,
) -> Result<CurseForgeSearchResponse> {
    Ok(curseforge::search_mods(params).await?)
}

#[tauri::command]
pub async fn curseforge_get_files(
    project_id: u64,
    game_version: Option<String>,
    loader: Option<String>,
    page_size: Option<u32>,
) -> Result<Vec<CurseForgeFileSummary>> {
    Ok(
        curseforge::get_mod_files(project_id, game_version, loader, page_size)
            .await?,
    )
}

#[tauri::command]
pub async fn curseforge_install_file(
    instance_id: &str,
    project_id: u64,
    file_id: Option<u64>,
    project_type: &str,
    install_dependencies: Option<bool>,
) -> Result<CurseForgeInstallResult> {
    Ok(curseforge::install_file(
        instance_id,
        project_id,
        file_id,
        project_type,
        install_dependencies.unwrap_or(true),
    )
    .await?)
}

#[tauri::command]
pub async fn curseforge_install_modpack(
    project_id: u64,
    file_id: Option<u64>,
    instance_name: Option<String>,
    op_id: String,
    on_event: Channel<ApplyEvent>,
) -> Result<CurseForgeModpackInstallResult> {
    let token = CancellationToken::new();
    ACTIVE_OPS.insert(op_id.clone(), token.clone());
    let _guard = ActiveOpGuard { op_id };

    Ok(curseforge::install_modpack(
        project_id,
        file_id,
        instance_name,
        Some(&token),
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await?)
}

#[tauri::command]
pub async fn instance_content_sources(
    instance_id: &str,
) -> Result<HashMap<String, ContentOriginRecord>> {
    Ok(curseforge::load_instance_content_sources(instance_id).await?)
}

#[tauri::command]
pub async fn curseforge_get_api_key_status() -> Result<bool> {
    Ok(curseforge::get_api_key_status().await?)
}

#[tauri::command]
pub async fn curseforge_set_api_key(key: Option<String>) -> Result<bool> {
    Ok(curseforge::set_api_key(key).await?)
}

#[tauri::command]
pub async fn download_get_preferences() -> Result<DownloadPreferences> {
    Ok(fewrinth::get_download_preferences().await?)
}

#[tauri::command]
pub async fn download_set_preferences(
    prefs: DownloadPreferences,
) -> Result<DownloadPreferences> {
    Ok(fewrinth::set_download_preferences(prefs).await?)
}

#[tauri::command]
pub async fn translate_texts(
    texts: Vec<String>,
    target_lang: String,
) -> Result<Vec<String>> {
    Ok(fewrinth::translate_texts(texts, target_lang).await?)
}

#[tauri::command]
pub async fn curseforge_check_instance_updates(
    instance_id: &str,
) -> Result<Vec<CurseForgeOutdatedItem>> {
    Ok(curseforge::check_instance_updates(instance_id).await?)
}

#[tauri::command]
pub async fn curseforge_update_mod(
    instance_id: &str,
    old_file_path: &str,
    project_id: u64,
    new_file_id: u64,
    project_type: &str,
) -> Result<CurseForgeInstallResult> {
    Ok(curseforge::update_curseforge_mod(
        instance_id,
        old_file_path,
        project_id,
        new_file_id,
        project_type,
    )
    .await?)
}

#[tauri::command]
pub async fn curseforge_find_modrinth_migrations(
    instance_id: &str,
) -> Result<Vec<CurseForgeMigrationCandidate>> {
    Ok(curseforge::find_modrinth_migrations(instance_id).await?)
}

#[tauri::command]
pub async fn curseforge_migrate_to_modrinth(
    instance_id: &str,
    old_file_path: &str,
    modrinth_version_id: &str,
) -> Result<String> {
    Ok(curseforge::migrate_curseforge_mod_to_modrinth(
        instance_id,
        old_file_path,
        modrinth_version_id,
    )
    .await?)
}

#[tauri::command]
pub async fn bisect_status(instance_id: &str) -> Result<Option<BisectState>> {
    Ok(bisect::bisect_status(instance_id).await?)
}

#[tauri::command]
pub async fn bisect_start(instance_id: &str) -> Result<BisectState> {
    Ok(bisect::bisect_start(instance_id).await?)
}

#[tauri::command]
pub async fn bisect_step(
    instance_id: &str,
    outcome: &str,
) -> Result<BisectState> {
    Ok(bisect::bisect_step(instance_id, outcome).await?)
}

#[tauri::command]
pub async fn bisect_finish(
    instance_id: &str,
    keep_culprit_disabled: bool,
) -> Result<()> {
    Ok(bisect::bisect_finish(instance_id, keep_culprit_disabled).await?)
}

#[tauri::command]
pub async fn bisect_cancel(instance_id: &str) -> Result<()> {
    Ok(bisect::bisect_cancel(instance_id).await?)
}

#[tauri::command]
pub async fn config_list_files(
    instance_id: &str,
) -> Result<Vec<ConfigFileEntry>> {
    Ok(fewrinth::config_list_files(instance_id).await?)
}

#[tauri::command]
pub async fn config_read_file(
    instance_id: &str,
    rel_path: &str,
) -> Result<ConfigFileContent> {
    Ok(fewrinth::config_read_file(instance_id, rel_path).await?)
}

#[tauri::command]
pub async fn config_save_file(
    instance_id: &str,
    rel_path: &str,
    content: String,
) -> Result<ConfigFileContent> {
    Ok(fewrinth::config_save_file(instance_id, rel_path, content).await?)
}

#[tauri::command]
pub async fn config_revert_file(
    instance_id: &str,
    rel_path: &str,
) -> Result<ConfigFileContent> {
    Ok(fewrinth::config_revert_file(instance_id, rel_path).await?)
}

#[tauri::command]
pub async fn server_export_preview(
    instance_id: &str,
) -> Result<ServerExportPreview> {
    Ok(server_export::preview_server_export(instance_id).await?)
}

#[tauri::command]
pub async fn server_export_pack(
    instance_id: &str,
    options: ServerExportOptions,
) -> Result<ServerExportResult> {
    Ok(server_export::export_server_pack(instance_id, options).await?)
}

#[tauri::command]
pub async fn manifest_get_remote(
    instance_id: &str,
) -> Result<Option<RemoteManifestConfig>> {
    Ok(fewrinth::manifest_get_remote(instance_id).await?)
}

#[tauri::command]
pub async fn manifest_set_remote(
    instance_id: &str,
    url: Option<String>,
    auto_check: Option<bool>,
) -> Result<Option<RemoteManifestConfig>> {
    Ok(fewrinth::manifest_set_remote(
        instance_id,
        url,
        auto_check.unwrap_or(false),
    )
    .await?)
}

#[tauri::command]
pub async fn manifest_check_remote_update(
    instance_id: &str,
    url_override: Option<String>,
) -> Result<RemoteManifestDiff> {
    Ok(
        fewrinth::manifest_check_remote_update(instance_id, url_override)
            .await?,
    )
}

#[tauri::command]
pub async fn manifest_pull_remote(
    instance_id: &str,
    url_override: Option<String>,
    overwrite_non_cas: Option<bool>,
    op_id: String,
    on_event: Channel<ApplyEvent>,
) -> Result<ApplyReport> {
    let token = CancellationToken::new();
    ACTIVE_OPS.insert(op_id.clone(), token.clone());
    let _guard = ActiveOpGuard { op_id };

    Ok(fewrinth::manifest_pull_remote(
        instance_id,
        url_override,
        overwrite_non_cas.unwrap_or(false),
        Some(&token),
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await?)
}

#[tauri::command]
pub async fn manifest_import_from_url(
    url: String,
    instance_name: Option<String>,
    op_id: String,
    on_event: Channel<ApplyEvent>,
) -> Result<ManifestImportResult> {
    let token = CancellationToken::new();
    ACTIVE_OPS.insert(op_id.clone(), token.clone());
    let _guard = ActiveOpGuard { op_id };

    Ok(fewrinth::manifest_import_from_url(
        url,
        instance_name,
        Some(&token),
        |event| {
            let _ = on_event.send(event);
        },
    )
    .await?)
}

#[tauri::command]
pub async fn worlds_get_details(
    instance_id: &str,
) -> Result<Vec<WorldDetailedInfo>> {
    Ok(world_tools::get_instance_worlds_details(instance_id).await?)
}

#[tauri::command]
pub async fn worlds_export_zip(
    instance_id: &str,
    world_folder: &str,
    output_zip_path: &str,
) -> Result<u64> {
    Ok(world_tools::export_world_zip(
        instance_id,
        world_folder,
        output_zip_path,
    )
    .await?)
}

#[tauri::command]
pub async fn worlds_import_zip(
    instance_id: &str,
    zip_path: &str,
    target_name: Option<String>,
) -> Result<String> {
    Ok(
        world_tools::import_world_zip(instance_id, zip_path, target_name)
            .await?,
    )
}

#[tauri::command]
pub async fn worlds_copy_to_instance(
    source_instance_id: &str,
    world_folder: &str,
    target_instance_id: &str,
) -> Result<String> {
    Ok(world_tools::copy_world_to_instance(
        source_instance_id,
        world_folder,
        target_instance_id,
    )
    .await?)
}

#[tauri::command]
pub async fn process_get_metrics() -> Result<Vec<ProcessResourceMetric>> {
    Ok(process_monitor::get_running_processes_metrics().await?)
}
