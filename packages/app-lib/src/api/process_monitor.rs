//! Live JVM process resource monitoring (RAM / CPU / uptime) via `sysinfo`.

use crate::api::{instance, settings};
use crate::{Result, State};
use chrono::Utc;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::LazyLock;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

static MONITOR_SYSTEM: LazyLock<Mutex<System>> =
    LazyLock::new(|| Mutex::new(System::new()));

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessResourceMetric {
    pub uuid: String,
    pub instance_id: String,
    pub instance_name: String,
    pub pid: Option<u32>,
    pub memory_mb: u64,
    pub allocated_max_mb: u32,
    pub cpu_percent: f32,
    pub uptime_secs: u64,
}

/// Returns live memory and CPU usage for every running Minecraft instance.
pub async fn get_running_processes_metrics()
-> Result<Vec<ProcessResourceMetric>> {
    let state = State::get().await?;
    let running = state.process_manager.get_all_with_pids();
    if running.is_empty() {
        return Ok(Vec::new());
    }

    let global_max_mb = settings::get()
        .await
        .map(|s| s.memory.maximum)
        .unwrap_or(2048);

    let mut allocated_by_instance: HashMap<String, u32> = HashMap::new();
    for (meta, _) in &running {
        if !allocated_by_instance.contains_key(&meta.instance_id) {
            let max_mb = instance::get(&meta.instance_id)
                .await
                .ok()
                .flatten()
                .and_then(|inst| {
                    inst.launch_overrides.memory.map(|m| m.maximum)
                })
                .unwrap_or(global_max_mb);
            allocated_by_instance.insert(meta.instance_id.clone(), max_mb);
        }
    }

    let now = Utc::now();
    let metrics = tokio::task::spawn_blocking(move || {
        let mut sys = MONITOR_SYSTEM.lock();
        let refresh = ProcessRefreshKind::nothing().with_memory().with_cpu();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);

        let cpu_count = sys.cpus().len().max(1) as f32;

        let mut results = Vec::with_capacity(running.len());
        for (meta, pid_opt) in running {
            let mut total_mem_bytes: u64 = 0;
            let mut total_cpu: f32 = 0.0;

            if let Some(root_pid_u32) = pid_opt {
                let root_pid = Pid::from_u32(root_pid_u32);
                if let Some(proc_info) = sys.process(root_pid) {
                    total_mem_bytes =
                        total_mem_bytes.saturating_add(proc_info.memory());
                    total_cpu += proc_info.cpu_usage();
                }
                // Include direct child processes (e.g., wrapper -> java).
                for proc_info in sys.processes().values() {
                    if proc_info.parent() == Some(root_pid) {
                        total_mem_bytes =
                            total_mem_bytes.saturating_add(proc_info.memory());
                        total_cpu += proc_info.cpu_usage();
                    }
                }
            }

            let uptime_secs =
                (now - meta.start_time).num_seconds().max(0) as u64;
            let allocated_max_mb = allocated_by_instance
                .get(&meta.instance_id)
                .copied()
                .unwrap_or(global_max_mb);

            results.push(ProcessResourceMetric {
                uuid: meta.uuid.to_string(),
                instance_id: meta.instance_id,
                instance_name: meta.instance_name,
                pid: pid_opt,
                memory_mb: total_mem_bytes / (1024 * 1024),
                allocated_max_mb,
                cpu_percent: (total_cpu / cpu_count).clamp(0.0, 100.0),
                uptime_secs,
            });
        }
        results
    })
    .await?;

    Ok(metrics)
}
