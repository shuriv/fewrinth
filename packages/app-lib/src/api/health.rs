//! Lightweight, offline instance health checks.

use crate::api::profile;
use crate::data::ModLoader;
use crate::state::ProfileInstallStage;
use crate::util::io;
use crate::{ErrorKind, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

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

    if profile.loader != ModLoader::Vanilla
        && profile.loader_version.is_none()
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

            let normalized = file_name
                .trim_end_matches(".disabled")
                .to_lowercase();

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

    if profile.loader == ModLoader::Vanilla && mod_count + disabled_mod_count > 0 {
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