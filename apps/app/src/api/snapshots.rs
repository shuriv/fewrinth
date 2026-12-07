use crate::api::Result;
use std::path::Path;
use tauri::Runtime;
use theseus::crash_diagnostics::{self, CrashAnalysis};
use theseus::health::{self, InstanceHealth};
use theseus::snapshots::{
    self, Snapshot, SnapshotPolicy, SnapshotPolicyView, SnapshotPrune,
    SnapshotRestore,
};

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
            snapshot_get_policy,
            snapshot_set_global_policy,
            snapshot_set_instance_policy,
            analyze_latest_crash,
        ])
        .build()
}

#[tauri::command]
pub async fn snapshot_list(instance_id: &str) -> Result<Vec<Snapshot>> {
    Ok(snapshots::list(instance_id).await?)
}

#[tauri::command]
pub async fn snapshot_create(
    instance_id: &str,
    name: Option<String>,
) -> Result<Snapshot> {
    Ok(snapshots::create(instance_id, name).await?)
}

#[tauri::command]
pub async fn snapshot_restore(
    instance_id: &str,
    id: &str,
    safety_backup: bool,
) -> Result<SnapshotRestore> {
    Ok(snapshots::restore(instance_id, id, safety_backup).await?)
}

#[tauri::command]
pub async fn snapshot_delete(instance_id: &str, id: &str) -> Result<()> {
    snapshots::delete(instance_id, id).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_delete_all(instance_id: &str) -> Result<()> {
    snapshots::delete_all(instance_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_prune(
    instance_id: &str,
    keep: usize,
) -> Result<SnapshotPrune> {
    Ok(snapshots::prune(instance_id, keep).await?)
}

#[tauri::command]
pub async fn snapshot_export(
    instance_id: &str,
    id: &str,
    destination: &str,
) -> Result<()> {
    snapshots::export(instance_id, id, Path::new(destination)).await?;
    Ok(())
}

#[tauri::command]
pub async fn snapshot_import(
    instance_id: &str,
    source: &str,
) -> Result<Snapshot> {
    Ok(snapshots::import(instance_id, Path::new(source)).await?)
}

#[tauri::command]
pub async fn snapshot_health(instance_id: &str) -> Result<InstanceHealth> {
    Ok(health::check(instance_id).await?)
}

#[tauri::command]
pub async fn export_instance_diagnostics(instance_id: &str) -> Result<String> {
    let path = health::export_diagnostics(instance_id).await?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn snapshot_get_policy(
    instance_id: Option<String>,
) -> Result<SnapshotPolicyView> {
    Ok(snapshots::get_policy(instance_id.as_deref()).await?)
}

#[tauri::command]
pub async fn snapshot_set_global_policy(
    policy: SnapshotPolicy,
) -> Result<SnapshotPolicy> {
    Ok(snapshots::set_global_policy(policy).await?)
}

#[tauri::command]
pub async fn snapshot_set_instance_policy(
    instance_id: &str,
    policy: Option<SnapshotPolicy>,
) -> Result<SnapshotPolicyView> {
    Ok(snapshots::set_instance_policy(instance_id, policy).await?)
}

#[tauri::command]
pub async fn analyze_latest_crash(
    instance_id: &str,
    exit_code: Option<i32>,
) -> Result<CrashAnalysis> {
    Ok(crash_diagnostics::analyze_latest_crash(instance_id, exit_code).await?)
}
