//! Automated crash log analysis and actionable fix suggestions.

use crate::api::instance;
use crate::state::State;
use crate::{ErrorKind, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

const MAX_READ_BYTES: u64 = 512 * 1024;
const MAX_EXCERPT_LINES: usize = 60;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CrashSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CrashCause {
    pub code: String,
    pub severity: CrashSeverity,
    pub title: String,
    pub description: String,
    pub action: Option<String>,
    pub suggested_memory_mb: Option<u32>,
    pub details: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SuspectedMod {
    pub name: String,
    pub mod_id: Option<String>,
    pub file_path: Option<String>,
    pub can_disable: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CrashAnalysis {
    pub instance_id: String,
    pub crash_file: Option<String>,
    pub exit_code: Option<i32>,
    pub current_memory_mb: u32,
    pub summary: String,
    pub causes: Vec<CrashCause>,
    pub suspected_mods: Vec<SuspectedMod>,
    pub redacted_excerpt: String,
}

async fn read_tail(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = fs::File::open(path).await.ok()?;
    let len = file.metadata().await.ok()?.len();
    let offset = len.saturating_sub(max_bytes);
    if offset > 0 {
        let _ = file.seek(std::io::SeekFrom::Start(offset)).await;
    }
    let mut buf = Vec::new();
    file.take(max_bytes).read_to_end(&mut buf).await.ok()?;
    let text = String::from_utf8_lossy(&buf).into_owned();
    if offset > 0 {
        if let Some((_, rest)) = text.split_once('\n') {
            return Some(rest.to_string());
        }
    }
    Some(text)
}

async fn newest_crash_report(crash_dir: &Path) -> Option<PathBuf> {
    let mut entries = fs::read_dir(crash_dir).await.ok()?;
    let mut latest: Option<(std::time::SystemTime, PathBuf)> = None;

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let is_txt = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"));
        if !is_txt {
            continue;
        }
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified =
            meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if latest
            .as_ref()
            .is_none_or(|(prev_time, _)| modified > *prev_time)
        {
            latest = Some((modified, path));
        }
    }

    latest.map(|(_, path)| path)
}

async fn list_enabled_mods(instance_dir: &Path) -> Vec<(String, String)> {
    let mods_dir = instance_dir.join("mods");
    let Ok(mut entries) = fs::read_dir(&mods_dir).await else {
        return Vec::new();
    };
    let mut mods = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".jar") {
            mods.push((name.clone(), format!("mods/{name}")));
        }
    }
    mods
}

fn normalize_token(input: &str) -> String {
    input
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn match_installed_mod(
    hint: &str,
    installed_mods: &[(String, String)],
) -> Option<String> {
    let clean_hint = hint.trim().trim_end_matches(".jar");
    let norm_hint = normalize_token(clean_hint);
    if norm_hint.len() < 3 {
        return None;
    }

    for (file_name, rel_path) in installed_mods {
        if file_name.eq_ignore_ascii_case(hint.trim()) {
            return Some(rel_path.clone());
        }
    }

    for (file_name, rel_path) in installed_mods {
        let norm_file = normalize_token(file_name.trim_end_matches(".jar"));
        if norm_file.contains(&norm_hint) || norm_hint.contains(&norm_file) {
            return Some(rel_path.clone());
        }
    }

    None
}

fn extract_suspected_mods(
    text: &str,
    installed_mods: &[(String, String)],
) -> Vec<SuspectedMod> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    for line in text.lines() {
        let trimmed = line.trim();

        // Fabric/NeoForge/Forge "Suspected Mods: Mod Name (modid), ..."
        if let Some(rest) = trimmed
            .strip_prefix("Suspected Mods:")
            .or_else(|| trimmed.strip_prefix("Suspected Mod:"))
        {
            for part in rest.split(',') {
                let candidate = part.trim();
                if candidate.is_empty()
                    || candidate.eq_ignore_ascii_case("None")
                    || candidate.eq_ignore_ascii_case("Unknown")
                {
                    continue;
                }
                let (display, mod_id) =
                    if let Some((name, inside)) = candidate.split_once('(') {
                        let id = inside
                            .split([':', ')'])
                            .next()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        (name.trim().to_string(), id)
                    } else {
                        (candidate.to_string(), None)
                    };

                let lower = display.to_ascii_lowercase();
                if matches!(
                    lower.as_str(),
                    "minecraft"
                        | "fabric loader"
                        | "fabricloader"
                        | "quilt loader"
                        | "forge"
                        | "neoforge"
                        | "java"
                ) {
                    continue;
                }

                let file_path = mod_id
                    .as_deref()
                    .and_then(|id| match_installed_mod(id, installed_mods))
                    .or_else(|| match_installed_mod(&display, installed_mods));
                let dedup_key = file_path
                    .clone()
                    .unwrap_or_else(|| display.to_ascii_lowercase());
                if seen.insert(dedup_key) {
                    results.push(SuspectedMod {
                        name: display,
                        mod_id,
                        can_disable: file_path.is_some(),
                        file_path,
                    });
                }
            }
        }

        // Mixin / crash references mentioning a `.jar` directly (e.g. "from mod foo (foo-1.2.jar)" or "[foo.jar:?]")
        for token in trimmed.split(|ch: char| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    '(' | ')'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | ','
                        | ';'
                        | ':'
                        | '\''
                        | '"'
                )
        }) {
            if token.ends_with(".jar") && token.len() > 4 {
                let jar_name =
                    token.rsplit(['/', '\\']).next().unwrap_or(token);
                if let Some(rel_path) =
                    match_installed_mod(jar_name, installed_mods)
                    && seen.insert(rel_path.clone())
                {
                    results.push(SuspectedMod {
                        name: jar_name.to_string(),
                        mod_id: None,
                        file_path: Some(rel_path),
                        can_disable: true,
                    });
                }
            }
        }
    }

    results
}

fn analyze_text(
    instance_id: &str,
    crash_file: Option<String>,
    exit_code: Option<i32>,
    current_memory_mb: u32,
    text: &str,
    installed_mods: &[(String, String)],
) -> CrashAnalysis {
    let lower = text.to_ascii_lowercase();
    let mut causes = Vec::new();
    let suspected_mods = extract_suspected_mods(text, installed_mods);

    // 1. Out of Memory
    if lower.contains("outofmemoryerror")
        || lower.contains("java heap space")
        || lower.contains("gc overhead limit exceeded")
        || matches!(exit_code, Some(-805306369 | 137))
    {
        let suggested = (current_memory_mb + 2048).clamp(4096, 16384);
        causes.push(CrashCause {
            code: "out_of_memory".to_string(),
            severity: CrashSeverity::Error,
            title: "Out of memory (RAM)".to_string(),
            description: format!(
                "Minecraft ran out of allocated heap memory (currently {current_memory_mb} MB). Increase allocated RAM to {suggested} MB."
            ),
            action: Some("increase_ram".to_string()),
            suggested_memory_mb: Some(suggested),
            details: Vec::new(),
        });
    }

    // 2. Wrong Java Version
    if lower.contains("unsupportedclassversionerror")
        || lower.contains(
            "has been compiled by a more recent version of the java runtime",
        )
        || lower.contains("class file version")
    {
        causes.push(CrashCause {
            code: "java_version".to_string(),
            severity: CrashSeverity::Error,
            title: "Incompatible Java version".to_string(),
            description: "Minecraft or a mod requires a newer Java runtime than the one currently configured for this instance.".to_string(),
            action: Some("open_java".to_string()),
            suggested_memory_mb: None,
            details: Vec::new(),
        });
    }

    // 3. Missing / Incompatible Mod Dependencies
    if lower.contains("incompatible mods found")
        || lower.contains("modresolutionexception")
        || lower.contains("missing or unsupported mandatory dependencies")
        || lower.contains("missing dependencies")
    {
        let dep_lines: Vec<String> = text
            .lines()
            .filter(|line| {
                let l = line.to_ascii_lowercase();
                l.contains("requires")
                    || l.contains("missing")
                    || l.contains("replace mod")
                    || l.contains("install ")
                    || l.contains("incompatible")
            })
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .take(8)
            .collect();

        causes.push(CrashCause {
            code: "missing_dependency".to_string(),
            severity: CrashSeverity::Error,
            title: "Missing or incompatible mod dependency".to_string(),
            description: "One or more mods require another mod or a different version of Minecraft / the mod loader.".to_string(),
            action: None,
            suggested_memory_mb: None,
            details: dep_lines,
        });
    }

    // 4. Duplicate Mods
    if lower.contains("duplicate mods found")
        || lower.contains("duplicate mod id")
        || lower.contains("is already registered")
    {
        causes.push(CrashCause {
            code: "duplicate_mod".to_string(),
            severity: CrashSeverity::Warning,
            title: "Duplicate mod detected".to_string(),
            description: "Two mod files register the same mod ID. Remove or disable one of the duplicates.".to_string(),
            action: None,
            suggested_memory_mb: None,
            details: Vec::new(),
        });
    }

    // 5. Mixin / Mod Crash
    if lower.contains("mixinapplyerror")
        || lower.contains("mixintransformererror")
        || lower.contains("invalidmixinexception")
        || !suspected_mods.is_empty()
    {
        let desc = if suspected_mods.is_empty() {
            "A mod failed during Mixin injection or startup. Try updating or disabling recently added mods.".to_string()
        } else {
            let names: Vec<&str> = suspected_mods
                .iter()
                .map(|m| m.name.as_str())
                .take(4)
                .collect();
            format!(
                "The crash log points to {}. Try disabling or updating the suspected mod(s) below.",
                names.join(", ")
            )
        };
        causes.push(CrashCause {
            code: "mod_crash".to_string(),
            severity: CrashSeverity::Error,
            title: "Mod conflict or Mixin error".to_string(),
            description: desc,
            action: (!suspected_mods.is_empty())
                .then(|| "disable_mod".to_string()),
            suggested_memory_mb: None,
            details: Vec::new(),
        });
    }

    // 6. Graphics / OpenGL / Driver Crash
    if lower.contains("glfw error")
        || lower.contains("pixel format not accelerated")
        || lower.contains("nvoglv64")
        || lower.contains("atio6axx")
        || lower.contains("ig75icd64")
    {
        causes.push(CrashCause {
            code: "graphics_driver".to_string(),
            severity: CrashSeverity::Error,
            title: "Graphics driver or OpenGL crash".to_string(),
            description: "The crash happened inside OpenGL / GLFW or your GPU driver. Try updating GPU drivers or disabling shader/rendering mods.".to_string(),
            action: None,
            suggested_memory_mb: None,
            details: Vec::new(),
        });
    }

    if causes.is_empty() {
        causes.push(CrashCause {
            code: "unknown".to_string(),
            severity: CrashSeverity::Info,
            title: "No known crash signature matched".to_string(),
            description: "Review the redacted crash excerpt below or open the full Logs tab for details.".to_string(),
            action: None,
            suggested_memory_mb: None,
            details: Vec::new(),
        });
    }

    let summary = causes
        .first()
        .map(|cause| cause.title.clone())
        .unwrap_or_else(|| "Crash analyzed".to_string());

    let lines: Vec<&str> = text.lines().collect();
    let excerpt_start = lines.len().saturating_sub(MAX_EXCERPT_LINES);
    let excerpt = lines[excerpt_start..].join("\n");

    CrashAnalysis {
        instance_id: instance_id.to_string(),
        crash_file,
        exit_code,
        current_memory_mb,
        summary,
        causes,
        suspected_mods,
        redacted_excerpt: excerpt,
    }
}

/// Inspects the latest crash report and logs of an instance, returning
/// structured root-cause hints, suspected mods, and a redacted excerpt.
pub async fn analyze_latest_crash(
    instance_id: &str,
    exit_code: Option<i32>,
) -> Result<CrashAnalysis> {
    let state = State::get().await?;
    let meta = instance::get(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let settings = crate::api::settings::get().await?;
    let current_memory_mb = meta
        .launch_overrides
        .memory
        .map(|m| m.maximum)
        .unwrap_or(settings.memory.maximum);

    let instance_dir = instance::get_full_path(instance_id).await?;
    let crash_dir = state.directories.crash_reports_dir(&meta.instance.path);
    let logs_dir = instance_dir.join("logs");

    let latest_crash = newest_crash_report(&crash_dir).await;
    let crash_file_name = latest_crash
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string());

    let mut combined = String::new();
    if let Some(crash_path) = &latest_crash
        && let Some(text) = read_tail(crash_path, MAX_READ_BYTES).await
    {
        combined.push_str(&text);
        combined.push('\n');
    }

    let latest_log_path = logs_dir.join("latest.log");
    if let Some(log_text) =
        read_tail(&latest_log_path, MAX_READ_BYTES / 2).await
    {
        if !combined.is_empty() {
            combined.push_str("\n--- latest.log ---\n");
        }
        combined.push_str(&log_text);
    }

    if combined.trim().is_empty() {
        let launcher_log = logs_dir.join("launcher_log.txt");
        if let Some(text) = read_tail(&launcher_log, MAX_READ_BYTES / 2).await {
            combined.push_str(&text);
        }
    }

    let installed_mods = list_enabled_mods(&instance_dir).await;
    let mut analysis = analyze_text(
        instance_id,
        crash_file_name,
        exit_code,
        current_memory_mb,
        &combined,
        &installed_mods,
    );

    analysis.redacted_excerpt = crate::util::redactions::censor_support_text(
        analysis.redacted_excerpt,
        &state.pool,
    )
    .await?;

    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_oom_and_suggests_more_ram() {
        let log = "java.lang.OutOfMemoryError: Java heap space\n\tat net.minecraft.client.main.Main.main(Main.java:1)";
        let analysis = analyze_text("inst-1", None, Some(1), 4096, log, &[]);
        assert!(analysis.causes.iter().any(|c| c.code == "out_of_memory"));
        let oom = analysis
            .causes
            .iter()
            .find(|c| c.code == "out_of_memory")
            .unwrap();
        assert_eq!(oom.suggested_memory_mb, Some(6144));
    }

    #[test]
    fn detects_suspected_mod_and_matches_jar() {
        let log = "Suspected Mods: Sodium (sodium), Iris Shaders (iris)\norg.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError";
        let installed = vec![
            (
                "sodium-fabric-0.5.8.jar".to_string(),
                "mods/sodium-fabric-0.5.8.jar".to_string(),
            ),
            (
                "iris-1.7.0.jar".to_string(),
                "mods/iris-1.7.0.jar".to_string(),
            ),
        ];
        let analysis = analyze_text(
            "inst-1",
            Some("crash-1.txt".into()),
            Some(-1),
            4096,
            log,
            &installed,
        );
        assert!(analysis.causes.iter().any(|c| c.code == "mod_crash"));
        assert_eq!(analysis.suspected_mods.len(), 2);
        assert_eq!(
            analysis.suspected_mods[0].file_path.as_deref(),
            Some("mods/sodium-fabric-0.5.8.jar")
        );
        assert!(analysis.suspected_mods[0].can_disable);
    }

    #[test]
    fn detects_java_version_and_dependencies() {
        let log = "java.lang.UnsupportedClassVersionError: Foo has been compiled by a more recent version of the Java Runtime (class file version 65.0)\nIncompatible mods found!\n - Mod 'example' requires version 2.0 of 'fabric-api'";
        let analysis = analyze_text("inst-1", None, Some(1), 4096, log, &[]);
        assert!(analysis.causes.iter().any(|c| c.code == "java_version"));
        assert!(
            analysis
                .causes
                .iter()
                .any(|c| c.code == "missing_dependency")
        );
    }
}
