//! Lightweight, offline instance health checks.

use crate::api::profile;
use crate::data::ModLoader;
use crate::state::{ProfileInstallStage, State};
use crate::util::io;
use crate::{ErrorKind, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

pub async fn check(profile_path: &str) -> Result<InstanceHealth> {
    let profile = profile::get(profile_path).await?.ok_or_else(|| {
        ErrorKind::UnmanagedProfileError(profile_path.to_string())
    })?;

    let mut issues = Vec::new();
    let mut mod_count = 0usize;
    let mut disabled_mod_count = 0usize;
    let mut mod_names: HashMap<String, usize> = HashMap::new();

    // The instance folder may be missing (moved, deleted, or on a drive that is
    // not plugged in). Report that as an issue instead of failing the check.
    let instance = match profile::get_full_path(profile_path).await {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::warn!(
                "Health check could not resolve the instance path for {profile_path}: {error}"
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

    if profile.install_stage != ProfileInstallStage::Installed {
        issues.push(issue(
            HealthIssueLevel::Error,
            "not-installed",
            "Instance is not fully installed",
            "Minecraft or the selected loader is still missing. Run Repair from the Installation tab.",
            Some("installation"),
        ));
    }

    if profile.loader != ModLoader::Vanilla && profile.loader_version.is_none()
    {
        issues.push(issue(
            HealthIssueLevel::Warning,
            "missing-loader-version",
            "Loader version is missing",
            "This instance uses a mod loader but does not have a loader version recorded. Reinstall the loader from the Installation tab.",
            Some("installation"),
        ));
    }

    if let Some(java_path) = &profile.java_path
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

    if let Some(mods_dir) = instance.map(|path| path.join("mods"))
        && mods_dir.exists()
    {
        let mut entries = io::read_dir(&mods_dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            if !entry.file_type().await?.is_file() {
                continue;
            }

            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.ends_with(".jar")
                && !file_name.ends_with(".jar.disabled")
            {
                continue;
            }

            let normalized =
                file_name.trim_end_matches(".disabled").to_lowercase();

            *mod_names.entry(normalized).or_default() += 1;

            if file_name.ends_with(".disabled") {
                disabled_mod_count += 1;
            } else {
                mod_count += 1;
            }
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

    if profile.loader == ModLoader::Vanilla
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
/// instance's logs folder. Returns the path to the written file.
pub async fn export_diagnostics(profile_path: &str) -> Result<PathBuf> {
    let state = State::get().await?;
    let profile = profile::get(profile_path).await?.ok_or_else(|| {
        ErrorKind::UnmanagedProfileError(profile_path.to_string())
    })?;

    let instance = profile::get_full_path(profile_path).await.ok();
    let health = check(profile_path).await?;
    let snapshots = crate::api::snapshots::list(profile_path)
        .await
        .unwrap_or_default();

    let mut report = String::new();
    report.push_str("Fewrinth diagnostics report\n");
    report.push_str("===========================\n\n");
    report.push_str(&format!("Generated: {}\n", Utc::now().to_rfc3339()));
    report.push_str(&format!("Launcher: {}\n", crate::launcher_user_agent()));
    report.push_str(&format!(
        "OS: {} {}\n\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));

    report.push_str("Instance\n--------\n");
    report.push_str(&format!("Name: {}\n", profile.name));
    report.push_str(&format!("Path: {}\n", profile.path));
    report.push_str(&format!("Game version: {}\n", profile.game_version));
    report.push_str(&format!("Loader: {}\n", profile.loader.as_str()));
    report.push_str(&format!(
        "Loader version: {}\n",
        profile.loader_version.as_deref().unwrap_or("(none)")
    ));
    report.push_str(&format!(
        "Install stage: {}\n",
        profile.install_stage.as_str()
    ));
    if let Some(linked) = &profile.linked_data {
        report.push_str(&format!(
            "Modpack: {} @ {}\n",
            linked.project_id, linked.version_id
        ));
    }
    report.push_str(&format!(
        "Java path: {}\n",
        profile.java_path.as_deref().unwrap_or("(automatic)")
    ));
    report.push_str(&format!(
        "Instance folder found: {}\n\n",
        instance.is_some()
    ));

    report.push_str("Health\n------\n");
    report.push_str(&format!(
        "Enabled mods: {}, disabled mods: {}\n",
        health.mod_count, health.disabled_mod_count
    ));
    if health.issues.is_empty() {
        report.push_str("No problems found.\n");
    } else {
        for issue in &health.issues {
            report.push_str(&format!(
                "[{:?}] {} - {}\n",
                issue.level, issue.title, issue.description
            ));
        }
    }
    report.push('\n');

    report.push_str("Snapshots\n---------\n");
    if snapshots.is_empty() {
        report.push_str("(none)\n");
    } else {
        for snapshot in &snapshots {
            report.push_str(&format!(
                "{} - {} ({} bytes)\n",
                snapshot.created.to_rfc3339(),
                snapshot.name,
                snapshot.size
            ));
        }
    }
    report.push('\n');

    if let Some(instance) = &instance {
        append_log_tail(
            &mut report,
            &instance.join("logs").join("latest.log"),
            "Minecraft log (latest.log)",
        )
        .await;
    }

    let launcher_log = state
        .directories
        .profile_logs_dir(profile_path)
        .join("launcher_log.txt");
    append_log_tail(&mut report, &launcher_log, "Launcher log").await;

    let logs_dir = state.directories.profile_logs_dir(profile_path);
    io::create_dir_all(&logs_dir).await?;
    let path = logs_dir.join(format!(
        "fewrinth-diagnostics-{}.txt",
        Utc::now().format("%Y%m%d-%H%M%S")
    ));
    io::write(&path, report.into_bytes()).await?;

    Ok(path)
}

const MAX_LOG_TAIL_LINES: usize = 100;

async fn append_log_tail(report: &mut String, path: &Path, title: &str) {
    report.push_str(title);
    report.push('\n');
    report.push_str(&"-".repeat(title.len()));
    report.push('\n');

    match io::read(path).await {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let lines = text.lines().collect::<Vec<_>>();
            let start = lines.len().saturating_sub(MAX_LOG_TAIL_LINES);
            for line in &lines[start..] {
                report.push_str(line);
                report.push('\n');
            }
        }
        Err(_) => report.push_str("(not found)\n"),
    }

    report.push('\n');
}
