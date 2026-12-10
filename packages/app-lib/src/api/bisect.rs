//! Binary-search crash finder (Mod Bisect) persisted in `<instance_dir>/.fewrinth-bisect.json`.

use crate::api::instance::{get_full_path, sync_content_files};
use crate::{ErrorKind, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use tokio::fs;

const BISECT_STATE_FILENAME: &str = ".fewrinth-bisect.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectStepRecord {
    pub step: usize,
    pub tested_count: usize,
    pub outcome: String,
    pub remaining_suspects: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectState {
    pub active: bool,
    pub instance_id: String,
    pub total_mods: usize,
    pub step: usize,
    pub estimated_steps_remaining: usize,
    pub originally_enabled: Vec<String>,
    pub suspects: Vec<String>,
    pub testing_group: Vec<String>,
    pub confirmed_good: Vec<String>,
    pub excluded: Vec<String>,
    pub culprit: Option<String>,
    #[serde(default)]
    pub history: Vec<BisectStepRecord>,
}

fn estimate_steps(suspect_count: usize) -> usize {
    if suspect_count <= 1 {
        return 0;
    }
    ((suspect_count as f64).log2().ceil()) as usize
}

fn bisect_state_path(instance_dir: &Path) -> std::path::PathBuf {
    instance_dir.join(BISECT_STATE_FILENAME)
}

async fn load_state_file(instance_dir: &Path) -> Result<Option<BisectState>> {
    let path = bisect_state_path(instance_dir);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path).await?;
    let state: BisectState = serde_json::from_str(&raw).map_err(|err| {
        ErrorKind::InputError(format!("Corrupt bisect state file: {err}"))
    })?;
    Ok(Some(state))
}

async fn save_state_file(
    instance_dir: &Path,
    state: &BisectState,
) -> Result<()> {
    let path = bisect_state_path(instance_dir);
    let data = serde_json::to_vec_pretty(state)?;
    fs::write(path, data).await?;
    Ok(())
}

async fn set_mod_enabled(mods_dir: &Path, file_name: &str, enable: bool) {
    let enabled_path = mods_dir.join(file_name);
    let disabled_path = mods_dir.join(format!("{file_name}.disabled"));

    if enable {
        if !enabled_path.exists() && disabled_path.exists() {
            let _ = fs::rename(&disabled_path, &enabled_path).await;
        }
    } else if enabled_path.exists() && !disabled_path.exists() {
        let _ = fs::rename(&enabled_path, &disabled_path).await;
    }
}

async fn apply_enabled_set(
    instance_dir: &Path,
    originally_enabled: &[String],
    enabled_now: &HashSet<&str>,
) {
    let mods_dir = instance_dir.join("mods");
    for mod_name in originally_enabled {
        let should_enable = enabled_now.contains(mod_name.as_str());
        set_mod_enabled(&mods_dir, mod_name, should_enable).await;
    }
}

async fn scan_enabled_mods(instance_dir: &Path) -> Result<Vec<String>> {
    let mods_dir = instance_dir.join("mods");
    let mut mods = Vec::new();
    let Ok(mut entries) = fs::read_dir(&mods_dir).await else {
        return Ok(mods);
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(ft) = entry.file_type().await else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if name.to_ascii_lowercase().ends_with(".jar") {
            mods.push(name);
        }
    }

    mods.sort_by_key(|name| name.to_ascii_lowercase());
    Ok(mods)
}

fn split_suspects(suspects: &[String]) -> Vec<String> {
    let mid = suspects.len().div_ceil(2);
    suspects[..mid].to_vec()
}

fn advance_bisect_state(
    mut state: BisectState,
    outcome: &str,
) -> Result<BisectState> {
    if !state.active {
        return Ok(state);
    }

    let testing_set: HashSet<String> =
        state.testing_group.iter().cloned().collect();
    let other_half: Vec<String> = state
        .suspects
        .iter()
        .filter(|name| !testing_set.contains(*name))
        .cloned()
        .collect();

    let next_suspects = match outcome {
        "crashed" => {
            state.excluded.extend(other_half);
            state.testing_group.clone()
        }
        "good" => {
            state
                .confirmed_good
                .extend(state.testing_group.iter().cloned());
            other_half
        }
        other => {
            return Err(ErrorKind::InputError(format!(
                "Invalid bisect outcome '{other}': expected 'crashed' or 'good'"
            ))
            .into());
        }
    };

    state.history.push(BisectStepRecord {
        step: state.step,
        tested_count: state.testing_group.len(),
        outcome: outcome.to_string(),
        remaining_suspects: next_suspects.len(),
    });

    state.suspects = next_suspects;
    state.step += 1;

    if state.suspects.len() <= 1 {
        state.culprit = state.suspects.first().cloned();
        state.testing_group.clear();
        state.estimated_steps_remaining = 0;
        state.active = false;
    } else {
        state.testing_group = split_suspects(&state.suspects);
        state.estimated_steps_remaining = estimate_steps(state.suspects.len());
    }

    Ok(state)
}

/// Returns the active or finished bisect session for an instance, if any.
pub async fn bisect_status(instance_id: &str) -> Result<Option<BisectState>> {
    let instance_dir = get_full_path(instance_id).await?;
    load_state_file(&instance_dir).await
}

/// Starts a new binary-search mod bisect session on all currently enabled mods.
pub async fn bisect_start(instance_id: &str) -> Result<BisectState> {
    let instance_dir = get_full_path(instance_id).await?;
    if let Some(existing) = load_state_file(&instance_dir).await?
        && existing.active
    {
        return Ok(existing);
    }

    let enabled_mods = scan_enabled_mods(&instance_dir).await?;
    if enabled_mods.len() < 2 {
        return Err(ErrorKind::InputError(
            "Need at least 2 enabled mods to start Mod Bisect".to_string(),
        )
        .into());
    }

    let testing_group = split_suspects(&enabled_mods);
    let state = BisectState {
        active: true,
        instance_id: instance_id.to_string(),
        total_mods: enabled_mods.len(),
        step: 1,
        estimated_steps_remaining: estimate_steps(enabled_mods.len()),
        originally_enabled: enabled_mods.clone(),
        suspects: enabled_mods,
        testing_group,
        confirmed_good: Vec::new(),
        excluded: Vec::new(),
        culprit: None,
        history: Vec::new(),
    };

    let active_set: HashSet<&str> =
        state.testing_group.iter().map(String::as_str).collect();
    apply_enabled_set(&instance_dir, &state.originally_enabled, &active_set)
        .await;
    save_state_file(&instance_dir, &state).await?;
    let _ = sync_content_files(instance_id).await;

    Ok(state)
}

/// Advances the bisect session after the user tests the current mod subset.
///
/// `outcome` must be `"crashed"` or `"good"`.
pub async fn bisect_step(
    instance_id: &str,
    outcome: &str,
) -> Result<BisectState> {
    let instance_dir = get_full_path(instance_id).await?;
    let current = load_state_file(&instance_dir).await?.ok_or_else(|| {
        ErrorKind::InputError("No active bisect session found".to_string())
    })?;

    let next = advance_bisect_state(current, outcome)?;

    if next.active {
        let mut enabled_now: HashSet<&str> =
            next.confirmed_good.iter().map(String::as_str).collect();
        for name in &next.testing_group {
            enabled_now.insert(name.as_str());
        }
        apply_enabled_set(
            &instance_dir,
            &next.originally_enabled,
            &enabled_now,
        )
        .await;
    } else {
        // Culprit identified: restore all originally enabled mods except the culprit.
        let culprit_name = next.culprit.as_deref();
        let enabled_now: HashSet<&str> = next
            .originally_enabled
            .iter()
            .map(String::as_str)
            .filter(|name| Some(*name) != culprit_name)
            .collect();
        apply_enabled_set(
            &instance_dir,
            &next.originally_enabled,
            &enabled_now,
        )
        .await;
    }

    save_state_file(&instance_dir, &next).await?;
    let _ = sync_content_files(instance_id).await;

    Ok(next)
}

/// Finishes a bisect session, restores originally enabled mods (optionally
/// keeping the found culprit disabled), and removes the session state file.
pub async fn bisect_finish(
    instance_id: &str,
    keep_culprit_disabled: bool,
) -> Result<()> {
    let instance_dir = get_full_path(instance_id).await?;
    if let Some(state) = load_state_file(&instance_dir).await? {
        let culprit = if keep_culprit_disabled {
            state.culprit.as_deref()
        } else {
            None
        };
        let enabled_now: HashSet<&str> = state
            .originally_enabled
            .iter()
            .map(String::as_str)
            .filter(|name| Some(*name) != culprit)
            .collect();
        apply_enabled_set(
            &instance_dir,
            &state.originally_enabled,
            &enabled_now,
        )
        .await;
    }

    let path = bisect_state_path(&instance_dir);
    if path.exists() {
        let _ = fs::remove_file(path).await;
    }
    let _ = sync_content_files(instance_id).await;
    Ok(())
}

/// Cancels an active bisect session and restores every originally enabled mod.
pub async fn bisect_cancel(instance_id: &str) -> Result<()> {
    bisect_finish(instance_id, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_search_isolates_culprit_in_log_steps() {
        let mods: Vec<String> =
            (1..=8).map(|i| format!("mod-{i}.jar")).collect();
        let culprit = "mod-6.jar";

        let mut state = BisectState {
            active: true,
            instance_id: "inst-1".to_string(),
            total_mods: mods.len(),
            step: 1,
            estimated_steps_remaining: estimate_steps(mods.len()),
            originally_enabled: mods.clone(),
            suspects: mods.clone(),
            testing_group: split_suspects(&mods),
            confirmed_good: Vec::new(),
            excluded: Vec::new(),
            culprit: None,
            history: Vec::new(),
        };

        let mut steps = 0usize;
        while state.active {
            let crashes = state.testing_group.iter().any(|m| m == culprit)
                || state.confirmed_good.iter().any(|m| m == culprit);
            let outcome = if crashes { "crashed" } else { "good" };
            state = advance_bisect_state(state, outcome).unwrap();
            steps += 1;
        }

        assert_eq!(state.culprit.as_deref(), Some(culprit));
        assert_eq!(steps, 3);
    }
}
