//! Lightweight, offline instance health checks.

use crate::api::instance;
use crate::data::ModLoader;
use crate::state::{InstanceInstallStage, InstanceLink, State};
use crate::util::io;
use crate::{ErrorKind, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use tokio::io::AsyncReadExt as _;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HealthIssueLevel {
    Error,
    Warning,
    Info,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HealthIssue {
    pub level: HealthIssueLevel,
    pub code: String,
    pub title: String,
    pub description: String,
    pub action: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InstanceHealth {
    pub issues: Vec<HealthIssue>,
    pub mod_count: usize,
    pub disabled_mod_count: usize,
    pub duplicate_mods: Vec<String>,
    pub checked_at: DateTime<Utc>,
}

fn issue(
    level: HealthIssueLevel,
    code: &str,
    title: impl Into<String>,
    description: impl Into<String>,
    action: Option<&str>,
) -> HealthIssue {
    HealthIssue {
        level,
        code: code.to_string(),
        title: title.into(),
        description: description.into(),
        action: action.map(str::to_string),
    }
}

pub async fn check(instance_id: &str) -> Result<InstanceHealth> {
    let metadata = instance::get(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;

    let mut issues = Vec::new();
    let mut mod_count = 0usize;
    let mut disabled_mod_count = 0usize;
    let mut mod_names: HashMap<String, usize> = HashMap::new();

    // The instance folder may be missing (moved, deleted, or on a drive that is
    // not plugged in). Report that as an issue instead of failing the check.
    let instance_dir = match instance::get_full_path(instance_id).await {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::warn!(
                "Health check could not resolve the instance path for {instance_id}: {error}"
            );
            issues.push(issue(
                HealthIssueLevel::Error,
                "missing-instance",
                "Instance folder is missing",
                "The instance folder could not be found on disk. It may have been moved or deleted. Restore it, or repair or reinstall it from the Installation tab.",
                Some("installation"),
            ));
            None
        }
    };

    if metadata.instance.install_stage != InstanceInstallStage::Installed {
        issues.push(issue(
            HealthIssueLevel::Error,
            "not-installed",
            "Instance is not fully installed",
            "Minecraft or the selected loader is still missing. Run Repair from the Installation tab.",
            Some("installation"),
        ));
    }

    if metadata.applied_content_set.loader != ModLoader::Vanilla
        && metadata.applied_content_set.loader_version.is_none()
    {
        issues.push(issue(
            HealthIssueLevel::Warning,
            "missing-loader-version",
            "Loader version is missing",
            "This instance uses a mod loader but does not have a loader version recorded. Reinstall the loader from the Installation tab.",
            Some("installation"),
        ));
    }

    if let Some(java_path) = &metadata.launch_overrides.java_path
        && !Path::new(java_path).exists()
    {
        issues.push(issue(
            HealthIssueLevel::Error,
            "missing-java",
            "Configured Java path does not exist",
            "The Java executable configured for this instance could not be found. Select a valid Java installation in the Java and memory tab.",
            Some("java"),
        ));
    }

    if let Some(mods_dir) = instance_dir.as_ref().map(|path| path.join("mods"))
        && mods_dir.exists()
    {
        let mut entries = io::read_dir(&mods_dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            if !entry.file_type().await?.is_file() {
                continue;
            }

            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.strip_suffix(".jar.disabled").is_some() {
                disabled_mod_count += 1;
                continue;
            }

            if !file_name.ends_with(".jar") {
                continue;
            }

            let normalized = file_name.to_lowercase();
            *mod_names.entry(normalized).or_default() += 1;
            mod_count += 1;
        }
    }

    let mut duplicate_mods = mod_names
        .into_iter()
        .filter_map(|(name, count)| (count > 1).then_some(name))
        .collect::<Vec<_>>();
    duplicate_mods.sort();

    if !duplicate_mods.is_empty() {
        let preview = duplicate_mods
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");

        issues.push(issue(
            HealthIssueLevel::Warning,
            "duplicate-mods",
            format!(
                "{} duplicate mod file{} found",
                duplicate_mods.len(),
                if duplicate_mods.len() == 1 { "" } else { "s" }
            ),
            format!(
                "More than one mod file has the same name. This can cause mods to be loaded twice or not at all. Duplicates: {preview}"
            ),
            None,
        ));
    }

    if metadata.applied_content_set.loader == ModLoader::Vanilla
        && mod_count + disabled_mod_count > 0
    {
        issues.push(issue(
            HealthIssueLevel::Warning,
            "mods-on-vanilla",
            "Mods are installed on a vanilla instance",
            "Vanilla Minecraft cannot load mods. Switch to Fabric, Forge, NeoForge, or Quilt from the Installation tab.",
            Some("installation"),
        ));
    }

    Ok(InstanceHealth {
        issues,
        mod_count,
        disabled_mod_count,
        duplicate_mods,
        checked_at: Utc::now(),
    })
}

/// Builds a plain-text diagnostics report for an instance and writes it to the
/// instance's logs folder (or launcher logs if the instance folder is missing).
/// Returns the path to the written file.
pub async fn export_diagnostics(instance_id: &str) -> Result<PathBuf> {
    let state = State::get().await?;
    let metadata = instance::get(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;

    let instance_dir = instance::get_full_path(instance_id).await.ok();
    let health = check(instance_id).await?;
    let snapshots = crate::api::snapshots::list(instance_id)
        .await
        .unwrap_or_default();

    let mut report = String::new();
    let _ = writeln!(report, "Fewrinth diagnostics report");
    let _ = writeln!(report, "===========================");
    let _ = writeln!(report);
    let _ = writeln!(report, "Generated: {}", Utc::now().to_rfc3339());
    let _ = writeln!(report, "Launcher: {}", crate::launcher_user_agent());
    let _ = writeln!(
        report,
        "OS: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(report);

    let _ = writeln!(report, "Instance");
    let _ = writeln!(report, "--------");
    let _ = writeln!(report, "ID: {}", metadata.instance.id);
    let _ = writeln!(report, "Name: {}", metadata.instance.name);
    let _ = writeln!(report, "Path: {}", metadata.instance.path);
    let _ = writeln!(
        report,
        "Game version: {}",
        metadata.applied_content_set.game_version
    );
    let _ = writeln!(
        report,
        "Loader: {}",
        metadata.applied_content_set.loader.as_str()
    );
    let _ = writeln!(
        report,
        "Loader version: {}",
        metadata
            .applied_content_set
            .loader_version
            .as_deref()
            .unwrap_or("(none)")
    );
    let _ = writeln!(
        report,
        "Install stage: {}",
        metadata.instance.install_stage.as_str()
    );
    match &metadata.link {
        InstanceLink::ModrinthModpack {
            project_id,
            version_id,
        } => {
            let _ = writeln!(report, "Modpack: {project_id} @ {version_id}");
        }
        InstanceLink::ServerProjectModpack {
            content_project_id,
            content_version_id,
            ..
        } => {
            let _ = writeln!(
                report,
                "Modpack: {content_project_id} @ {content_version_id}"
            );
        }
        InstanceLink::ImportedModpack {
            name,
            version_number,
            ..
        } => {
            let _ = writeln!(
                report,
                "Imported modpack: {} ({})",
                name.as_deref().unwrap_or("(unnamed)"),
                version_number.as_deref().unwrap_or("unknown")
            );
        }
        InstanceLink::SharedInstance {
            modpack_project_id: Some(project_id),
            modpack_version_id: Some(version_id),
        } => {
            let _ = writeln!(
                report,
                "Shared instance modpack: {project_id} @ {version_id}"
            );
        }
        _ => {}
    }
    let _ = writeln!(
        report,
        "Java path: {}",
        metadata
            .launch_overrides
            .java_path
            .as_deref()
            .unwrap_or("(automatic)")
    );
    let _ =
        writeln!(report, "Instance folder found: {}", instance_dir.is_some());
    let _ = writeln!(report);

    let _ = writeln!(report, "Health");
    let _ = writeln!(report, "------");
    let _ = writeln!(
        report,
        "Enabled mods: {}, disabled mods: {}",
        health.mod_count, health.disabled_mod_count
    );
    if health.issues.is_empty() {
        let _ = writeln!(report, "No problems found.");
    } else {
        for issue in &health.issues {
            let _ = writeln!(
                report,
                "[{:?}] {} - {}",
                issue.level, issue.title, issue.description
            );
        }
    }
    let _ = writeln!(report);

    let _ = writeln!(report, "Snapshots");
    let _ = writeln!(report, "---------");
    if snapshots.is_empty() {
        let _ = writeln!(report, "(none)");
    } else {
        for snapshot in &snapshots {
            let _ = writeln!(
                report,
                "{} - {} ({} bytes)",
                snapshot.created.to_rfc3339(),
                snapshot.name,
                snapshot.size
            );
        }
    }
    let _ = writeln!(report);

    if let Some(instance) = &instance_dir {
        append_log_tail(
            &mut report,
            &instance.join("logs").join("latest.log"),
            "Minecraft log (latest.log)",
        )
        .await;

        let launcher_log = state
            .directories
            .instance_logs_dir(&metadata.instance.path)
            .join("launcher_log.txt");
        append_log_tail(&mut report, &launcher_log, "Launcher log").await;
    }

    let report =
        crate::util::redactions::censor_support_text(report, &state.pool)
            .await?;

    let report_dir = if instance_dir.is_some() {
        state.directories.instance_logs_dir(&metadata.instance.path)
    } else {
        state
            .directories
            .launcher_logs_dir()
            .unwrap_or_else(|| state.directories.caches_dir())
    };
    io::create_dir_all(&report_dir).await?;
    let path = report_dir.join(format!(
        "fewrinth-diagnostics-{}.txt",
        Utc::now().format("%Y%m%d-%H%M%S")
    ));
    io::write(&path, report.into_bytes()).await?;

    Ok(path)
}

const MAX_LOG_TAIL_LINES: usize = 100;
const MAX_LOG_TAIL_BYTES: u64 = 256 * 1024;

async fn append_log_tail(report: &mut String, path: &Path, title: &str) {
    use tokio::io::AsyncSeekExt;

    let _ = writeln!(report, "{title}");
    let _ = writeln!(report, "{}", "-".repeat(title.len()));

    match tokio::fs::File::open(path).await {
        Ok(mut file) => {
            let length =
                file.metadata().await.map(|meta| meta.len()).unwrap_or(0);
            let offset = length.saturating_sub(MAX_LOG_TAIL_BYTES);
            if offset > 0 {
                let _ = file.seek(std::io::SeekFrom::Start(offset)).await;
            }

            let mut bytes = Vec::new();
            let mut limited = file.take(MAX_LOG_TAIL_BYTES);
            match limited.read_to_end(&mut bytes).await {
                Ok(_) => {
                    let text = String::from_utf8_lossy(&bytes);
                    let mut lines = text.lines().collect::<Vec<_>>();

                    // The first line may be cut off when we seeked into the
                    // middle of the file.
                    if offset > 0 && lines.len() > 1 {
                        lines.remove(0);
                    }

                    let start = lines.len().saturating_sub(MAX_LOG_TAIL_LINES);
                    for line in &lines[start..] {
                        let _ = writeln!(report, "{line}");
                    }
                }
                Err(_) => {
                    let _ = writeln!(report, "(could not read)");
                }
            }
        }
        Err(_) => {
            let _ = writeln!(report, "(not found)");
        }
    }

    let _ = writeln!(report);
}
