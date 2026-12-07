use crate::api::Result;
use dashmap::DashMap;
use std::path::Path;
use std::sync::LazyLock;
use tauri::Runtime;
use tauri::ipc::Channel;
use theseus::cas::gc::{CasStats, CasUsageSummary, GcReport};
use theseus::cas::sources::{ApplyEvent, ApplyReport};
use theseus::fewrinth::{
    self, CasIndexReport, ManifestImportResult, SyncOptions,
};
use theseus::manifest::FewrinthManifest;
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
