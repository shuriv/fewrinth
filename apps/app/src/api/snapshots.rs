use crate::api::Result;
use std::path::Path;
use tauri::Runtime;
use theseus::health::{self, InstanceHealth};
use theseus::snapshots::{self, Snapshot, SnapshotPrune, SnapshotRestore};

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("snapshots")
        .invoke_handler(tauri::generate_handler![
            snapshot_list,
            snapshot_create,
            snapshot_restore,
            snapshot_delete,
            snapshot_delete_all,
            snapshot_prune,
            snapshot_export,
            snapshot_import,
            snapshot_health,
            export_instance_diagnostics,
        ])
        .build()
}

#[tauri::command]
pub async fn snapshot_list(path: &str) -> Result<Vec<Snapshot>> {
    Ok(snapshots::list(path).await?)
}

#[tauri::command]
pub async fn snapshot_create(
    path: &str,
    name: Option<String>,
) -> Result<Snapshot> {
    Ok(snapshots::create(path, name).await?)
}

#[tauri::command]
pub async fn snapshot_restore(
    path: &str,
    id: &str,
    safety_backup: bool,
) -> Result<SnapshotRestore> {
    Ok(snapshots::restore(path, id, safety_backup).await?)
}

#[tauri::command]
pub async fn snapshot_delete(path: &str, id: &str) -> Result<()> {
    snapshots::delete(path, id).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_delete_all(path: &str) -> Result<()> {
    snapshots::delete_all(path).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_prune(path: &str, keep: usize) -> Result<SnapshotPrune> {
    Ok(snapshots::prune(path, keep).await?)
}

#[tauri::command]
pub async fn snapshot_export(
    path: &str,
    id: &str,
    destination: &str,
) -> Result<()> {
    snapshots::export(path, id, Path::new(destination)).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_import(path: &str, source: &str) -> Result<Snapshot> {
    Ok(snapshots::import(path, Path::new(source)).await?)
}

#[tauri::command]
pub async fn snapshot_health(path: &str) -> Result<InstanceHealth> {
    Ok(health::check(path).await?)
}

#[tauri::command]
pub async fn export_instance_diagnostics(path: &str) -> Result<String> {
    let path = health::export_diagnostics(path).await?;
    Ok(path.to_string_lossy().to_string())
}
