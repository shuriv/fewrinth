//! Server Pack Generator: detects client-only mods and exports a ready-to-run
//! server directory or `.zip` archive with startup scripts, EULA, and configs.

use crate::api::instance::{
    get as get_instance, get_content_items, get_full_path,
};
use crate::state::ProjectType;
use crate::{ErrorKind, Result};
use async_walkdir::WalkDir;
use futures::StreamExt;
use path_util::SafeRelativeUtf8UnixPathBuf;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tokio::fs;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const KNOWN_CLIENT_ONLY_PATTERNS: &[&str] = &[
    "sodium",
    "iris",
    "oculus",
    "embeddium",
    "rubidium",
    "immediatelyfast",
    "entityculling",
    "entity_culling",
    "modmenu",
    "xaerominimap",
    "xaeros_minimap",
    "xaeroworldmap",
    "xaerosworldmap",
    "journeymap",
    "replaymod",
    "zoomify",
    "okzoomer",
    "ok-zoomer",
    "soundphysics",
    "sound-physics",
    "ambientsounds",
    "presencefootsteps",
    "fallingleaves",
    "visuality",
    "mousetweaks",
    "inventoryprofiles",
    "shulkerboxtooltip",
    "chat_heads",
    "chatheads",
    "lambdynamiclights",
    "continuity",
    "indium",
    "cullleaves",
    "betterf3",
    "fancymenu",
    "drippyloadingscreen",
    "eatinganimation",
    "firstperson",
    "notenoughanimations",
    "3dskinlayers",
    "skinlayers3d",
    "waveycapes",
    "distanthorizons",
    "bobby",
    "freecam",
    "litematica",
    "minihud",
    "tweakeroo",
    "itemscroller",
    "controlling",
    "betterclouds",
    "blur",
    "dynamiccrosshair",
    "fpsreducer",
    "nvidium",
    "vulkanmod",
    "optifine",
    "citresewn",
    "entity_texture_features",
    "entity_model_features",
    "animatica",
    "capes",
    "customlan",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerExportModItem {
    pub file_name: String,
    pub file_path: String,
    pub title: String,
    pub side: String,
    pub reason: String,
    pub included_by_default: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerExportPreview {
    pub instance_id: String,
    pub instance_name: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub mods: Vec<ServerExportModItem>,
    pub has_config_dir: bool,
    pub worlds: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerExportOptions {
    pub output_path: String,
    pub as_zip: bool,
    pub included_mod_paths: Vec<String>,
    pub include_configs: bool,
    #[serde(default)]
    pub include_world: Option<String>,
    #[serde(default = "default_ram_gb")]
    pub ram_gb: u32,
    #[serde(default)]
    pub accept_eula: bool,
    #[serde(default = "default_server_port")]
    pub server_port: u16,
    #[serde(default)]
    pub motd: String,
}

fn default_ram_gb() -> u32 {
    4
}

fn default_server_port() -> u16 {
    25565
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerExportResult {
    pub output_path: String,
    pub mods_exported: usize,
    pub configs_exported: usize,
    pub world_exported: bool,
}

fn inspect_jar_side(jar_path: &Path) -> Option<(String, String)> {
    let file = std::fs::File::open(jar_path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;

    if let Ok(mut entry) = archive.by_name("fabric.mod.json") {
        let mut text = String::new();
        if entry.read_to_string(&mut text).is_ok()
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(env) = val.get("environment").and_then(|v| v.as_str())
        {
            return match env.to_ascii_lowercase().as_str() {
                "client" => Some((
                    "client_only".to_string(),
                    "fabric.mod.json (environment=client)".to_string(),
                )),
                "server" => Some((
                    "server".to_string(),
                    "fabric.mod.json (environment=server)".to_string(),
                )),
                "*" => Some((
                    "both".to_string(),
                    "fabric.mod.json (environment=*)".to_string(),
                )),
                _ => None,
            };
        }
    }

    if let Ok(mut entry) = archive.by_name("quilt.mod.json") {
        let mut text = String::new();
        if entry.read_to_string(&mut text).is_ok()
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(env) = val
                .pointer("/minecraft/environment")
                .and_then(|v| v.as_str())
        {
            return match env.to_ascii_lowercase().as_str() {
                "client" => Some((
                    "client_only".to_string(),
                    "quilt.mod.json (environment=client)".to_string(),
                )),
                "dedicated_server" | "server" => Some((
                    "server".to_string(),
                    "quilt.mod.json (environment=server)".to_string(),
                )),
                "*" => Some((
                    "both".to_string(),
                    "quilt.mod.json (environment=*)".to_string(),
                )),
                _ => None,
            };
        }
    }

    for toml_name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut entry) = archive.by_name(toml_name) {
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                let lower = text.to_ascii_lowercase();
                if lower.contains("clientsideonly=true")
                    || lower.contains("clientsideonly = true")
                {
                    return Some((
                        "client_only".to_string(),
                        format!("{toml_name} (clientSideOnly=true)"),
                    ));
                }
                if lower.contains("side=\"client\"")
                    || lower.contains("side = \"client\"")
                {
                    return Some((
                        "client_only".to_string(),
                        format!("{toml_name} (side=CLIENT)"),
                    ));
                }
            }
        }
    }

    None
}

fn classify_mod_side(
    jar_path: &Path,
    file_name: &str,
    title: &str,
) -> (String, String) {
    if let Some(detected) = inspect_jar_side(jar_path) {
        return detected;
    }

    let normalized_file =
        file_name.to_ascii_lowercase().replace(['-', '_'], "");
    let normalized_title =
        title.to_ascii_lowercase().replace(['-', '_', ' '], "");

    for pattern in KNOWN_CLIENT_ONLY_PATTERNS {
        let p = pattern.replace(['-', '_'], "");
        if normalized_file.contains(&p) || normalized_title.contains(&p) {
            return (
                "client_only".to_string(),
                format!("Known client-only mod ({pattern})"),
            );
        }
    }

    ("both".to_string(), "Server compatible".to_string())
}

/// Scans an instance and predicts which mods belong on a dedicated server.
pub async fn preview_server_export(
    instance_id: &str,
) -> Result<ServerExportPreview> {
    let meta = get_instance(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = get_full_path(instance_id).await?;
    let content_items = get_content_items(instance_id, None).await?;

    let enabled_mods: Vec<_> = content_items
        .into_iter()
        .filter(|item| item.project_type == ProjectType::Mod && item.enabled)
        .collect();

    let dir_clone = instance_dir.clone();
    let mut mods = tokio::task::spawn_blocking(move || {
        let mut results = Vec::with_capacity(enabled_mods.len());
        for item in enabled_mods {
            let title = item
                .project
                .as_ref()
                .map(|p| p.title.clone())
                .or_else(|| {
                    item.embedded_metadata.as_ref().and_then(|m| m.name.clone())
                })
                .unwrap_or_else(|| item.file_name.clone());
            let full_path = dir_clone.join(&item.file_path);
            let (side, reason) =
                classify_mod_side(&full_path, &item.file_name, &title);
            let included_by_default = side != "client_only";
            results.push(ServerExportModItem {
                file_name: item.file_name,
                file_path: item.file_path,
                title,
                side,
                reason,
                included_by_default,
                size: item.size,
            });
        }
        results
    })
    .await?;

    mods.sort_by(|a, b| {
        b.included_by_default
            .cmp(&a.included_by_default)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    let has_config_dir = instance_dir.join("config").is_dir();

    let mut worlds = Vec::new();
    let saves_dir = instance_dir.join("saves");
    if let Ok(mut entries) = fs::read_dir(&saves_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            if entry.file_type().await.map(|t| t.is_dir()).unwrap_or(false)
                && entry.path().join("level.dat").is_file()
            {
                worlds.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    worlds.sort();

    Ok(ServerExportPreview {
        instance_id: meta.instance.id,
        instance_name: meta.instance.name,
        game_version: meta.applied_content_set.game_version,
        loader: meta.applied_content_set.loader.as_str().to_string(),
        loader_version: meta.applied_content_set.loader_version,
        mods,
        has_config_dir,
        worlds,
    })
}

fn generate_start_bat(ram_gb: u32) -> String {
    let mem = ram_gb.clamp(1, 64);
    format!(
        "@echo off\r\ntitle Fewrinth Minecraft Server\r\njava -Xms{mem}G -Xmx{mem}G -XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1 -jar server.jar nogui\r\npause\r\n"
    )
}

fn generate_start_sh(ram_gb: u32) -> String {
    let mem = ram_gb.clamp(1, 64);
    format!(
        "#!/usr/bin/env bash\nset -e\njava -Xms{mem}G -Xmx{mem}G -XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1 -jar server.jar nogui\n"
    )
}

fn generate_server_properties(port: u16, motd: &str) -> String {
    let clean_motd = if motd.trim().is_empty() {
        "Fewrinth Minecraft Server"
    } else {
        motd.trim()
    };
    format!(
        "server-port={port}\nmotd={clean_motd}\nonline-mode=true\nenable-command-block=false\nmax-players=20\nview-distance=10\nsimulation-distance=8\nlevel-name=world\n"
    )
}

fn generate_readme(
    instance_name: &str,
    game_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    mods_count: usize,
) -> String {
    let lv = loader_version.unwrap_or("latest");
    let loader_hint = match loader {
        "fabric" => format!(
            "Download Fabric Server Launcher for Minecraft {game_version} (loader {lv}) from https://fabricmc.net/use/server/ and save it as server.jar in this folder."
        ),
        "neoforge" => format!(
            "Download NeoForge installer {lv} for Minecraft {game_version} from https://neoforged.net/ and run `java -jar neoforge-installer.jar --installServer` in this folder."
        ),
        "forge" => format!(
            "Download Forge installer {lv} for Minecraft {game_version} from https://files.minecraftforge.net/ and run `java -jar forge-installer.jar --installServer` in this folder."
        ),
        "quilt" => format!(
            "Download Quilt Server Installer for Minecraft {game_version} (loader {lv}) from https://quiltmc.org/en/install/server/ and install into this folder."
        ),
        _ => format!(
            "Download the official Minecraft {game_version} server.jar from https://www.minecraft.net/en-us/download/server and place it in this folder."
        ),
    };

    format!(
        "Fewrinth Server Pack Export\n===========================\nInstance: {instance_name}\nMinecraft: {game_version}\nLoader: {loader} ({lv})\nExported mods: {mods_count}\n\nSetup:\n1. {loader_hint}\n2. Review eula.txt and server.properties.\n3. Run start.bat (Windows) or ./start.sh (Linux/macOS).\n"
    )
}

async fn collect_files_under(
    base_dir: &Path,
    dest_prefix: &str,
    skip_session_lock: bool,
) -> Vec<(PathBuf, String)> {
    let mut list = Vec::new();
    if !base_dir.is_dir() {
        return list;
    }
    let mut walker = WalkDir::new(base_dir);
    while let Some(Ok(entry)) = walker.next().await {
        let Ok(ft) = entry.file_type().await else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        let path = entry.path();
        if skip_session_lock
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "session.lock")
        {
            continue;
        }
        let Ok(rel) = path.strip_prefix(base_dir) else {
            continue;
        };
        let rel_unix = rel.to_string_lossy().replace('\\', "/");
        list.push((path, format!("{dest_prefix}/{rel_unix}")));
    }
    list
}

/// Exports selected server mods, optional configs/world, and launch scripts to
/// either a folder or a `.zip` archive.
pub async fn export_server_pack(
    instance_id: &str,
    options: ServerExportOptions,
) -> Result<ServerExportResult> {
    let meta = get_instance(instance_id).await?.ok_or_else(|| {
        ErrorKind::UnmanagedInstanceError(instance_id.to_string())
    })?;
    let instance_dir = get_full_path(instance_id).await?;
    let output_path = PathBuf::from(&options.output_path);

    let mut files_to_copy: Vec<(PathBuf, String)> = Vec::new();
    let mut seen_dests: HashSet<String> = HashSet::new();
    let mut mods_exported = 0usize;

    for raw_mod_path in &options.included_mod_paths {
        let safe = SafeRelativeUtf8UnixPathBuf::try_from(
            raw_mod_path.replace('\\', "/"),
        )
        .map_err(|err| {
            ErrorKind::InputError(format!("Unsafe mod path: {err}"))
        })?;
        if !safe.as_str().starts_with("mods/") {
            continue;
        }
        let src = instance_dir.join(safe.as_str());
        if !src.is_file() {
            continue;
        }
        let dest_rel = safe.as_str().to_string();
        if seen_dests.insert(dest_rel.clone()) {
            files_to_copy.push((src, dest_rel));
            mods_exported += 1;
        }
    }

    let mut configs_exported = 0usize;
    if options.include_configs {
        let config_files =
            collect_files_under(&instance_dir.join("config"), "config", false)
                .await;
        for (src, dest_rel) in config_files {
            if seen_dests.insert(dest_rel.clone()) {
                files_to_copy.push((src, dest_rel));
                configs_exported += 1;
            }
        }
    }

    let mut world_exported = false;
    if let Some(world_name) = options
        .include_world
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if world_name.contains('/')
            || world_name.contains('\\')
            || world_name.contains("..")
        {
            return Err(ErrorKind::InputError(
                "Invalid world folder name".to_string(),
            )
            .into());
        }
        let world_dir = instance_dir.join("saves").join(world_name);
        if world_dir.is_dir() {
            let world_files =
                collect_files_under(&world_dir, "world", true).await;
            if !world_files.is_empty() {
                world_exported = true;
                for (src, dest_rel) in world_files {
                    if seen_dests.insert(dest_rel.clone()) {
                        files_to_copy.push((src, dest_rel));
                    }
                }
            }
        }
    }

    let eula_text = format!(
        "# Generated by Fewrinth\neula={}\n",
        if options.accept_eula { "true" } else { "false" }
    );
    let props_text =
        generate_server_properties(options.server_port, &options.motd);
    let start_bat = generate_start_bat(options.ram_gb);
    let start_sh = generate_start_sh(options.ram_gb);
    let readme = generate_readme(
        &meta.instance.name,
        &meta.applied_content_set.game_version,
        meta.applied_content_set.loader.as_str(),
        meta.applied_content_set.loader_version.as_deref(),
        mods_exported,
    );

    let generated_files: Vec<(&str, Vec<u8>)> = vec![
        ("eula.txt", eula_text.into_bytes()),
        ("server.properties", props_text.into_bytes()),
        ("start.bat", start_bat.into_bytes()),
        ("start.sh", start_sh.into_bytes()),
        ("SERVER-README.txt", readme.into_bytes()),
    ];

    if options.as_zip {
        let out_clone = output_path.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            if let Some(parent) = out_clone.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            let file = std::fs::File::create(&out_clone)?;
            let mut zip = ZipWriter::new(file);
            let deflated = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated);
            let stored = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored);

            for (name, bytes) in generated_files {
                zip.start_file(name, deflated)?;
                zip.write_all(&bytes)?;
            }

            for (src, dest_rel) in files_to_copy {
                let opts = if dest_rel.ends_with(".jar")
                    || dest_rel.ends_with(".zip")
                {
                    stored
                } else {
                    deflated
                };
                zip.start_file(&dest_rel, opts)?;
                let mut reader = std::fs::File::open(&src)?;
                std::io::copy(&mut reader, &mut zip)?;
            }

            zip.finish()?;
            Ok(())
        })
        .await??;
    } else {
        fs::create_dir_all(&output_path).await?;
        for (name, bytes) in generated_files {
            fs::write(output_path.join(name), bytes).await?;
        }
        for (src, dest_rel) in files_to_copy {
            let dst = output_path.join(&dest_rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).await?;
            }
            fs::copy(&src, &dst).await?;
        }
    }

    Ok(ServerExportResult {
        output_path: options.output_path,
        mods_exported,
        configs_exported,
        world_exported,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_client_only_from_fabric_mod_json() {
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("custom-hud-1.0.jar");
        let file = std::fs::File::create(&jar_path).unwrap();
        let mut zip = ZipWriter::new(file);
        zip.start_file("fabric.mod.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(
            br#"{"schemaVersion":1,"id":"hud","environment":"client"}"#,
        )
        .unwrap();
        zip.finish().unwrap();

        let (side, reason) =
            classify_mod_side(&jar_path, "custom-hud-1.0.jar", "Custom HUD");
        assert_eq!(side, "client_only");
        assert!(reason.contains("fabric.mod.json"));
    }

    #[test]
    fn detects_known_client_only_heuristic() {
        let missing = PathBuf::from("nonexistent.jar");
        let (side, _) =
            classify_mod_side(&missing, "sodium-fabric-0.6.0.jar", "Sodium");
        assert_eq!(side, "client_only");

        let (server_side, _) =
            classify_mod_side(&missing, "lithium-fabric-0.14.0.jar", "Lithium");
        assert_eq!(server_side, "both");
    }
}
