//! The declarative `fewrinth.json` instance manifest.
//!
//! Each instance is described by a single text file, `fewrinth.json`, kept
//! stable enough for `git diff` (deterministic key ordering, sorted file list,
//! one trailing newline) and rich enough to be converted to and from `.mrpack`.
//!
//! Every file entry records its content hashes, size, client/server side, and an
//! ordered list of download sources. `config/`, `saves/` and similar mutable or
//! user-owned paths are never routed through the CAS.
mod mrpack;

pub use mrpack::{from_pack_format, to_pack_format};

use crate::api::pack::install_from::EnvType;
use crate::cas::{CasHash, Sha1Hash};
use crate::state::{ModLoader, SideType};
use path_util::SafeRelativeUtf8UnixPathBuf;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

/// File name of the manifest inside an instance directory.
pub const MANIFEST_FILE_NAME: &str = "fewrinth.json";

/// Current manifest schema version.
pub const MANIFEST_FORMAT_VERSION: u32 = 1;

/// Only assets under these top-level directories are content-addressed.
pub const CAS_DIRECTORIES: &[&str] = &["mods", "resourcepacks", "shaderpacks"];

/// Top-level directories that must stay isolated inside each instance.
pub const EXCLUDED_DIRECTORIES: &[&str] = &[
    "config",
    "saves",
    "logs",
    "crash-reports",
    "screenshots",
    "local",
];

/// Files that must stay isolated inside each instance.
pub const EXCLUDED_FILES: &[&str] = &[
    "options.txt",
    "optionsof.txt",
    "optionsshaders.txt",
    "servers.dat",
    "usercache.json",
];

fn default_true() -> bool {
    true
}

/// A full instance description.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FewrinthManifest {
    /// Schema version of this file.
    pub format_version: u32,
    /// Human-readable instance name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Minecraft version the instance targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_version: Option<String>,
    /// Mod loader the instance uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<ModLoader>,
    /// Mod loader version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
    /// Optional folders shared between instances instead of isolated.
    #[serde(default)]
    pub shared: SharedFolders,
    /// The immutable files that make up the instance.
    #[serde(default)]
    pub files: Vec<ManifestFile>,
}

/// Folders that may be shared across instances instead of isolated.
///
/// Both default to `false` so that, out of the box, worlds and options stay
/// private to each instance.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "camelCase")]
pub struct SharedFolders {
    /// Share the `config/` directory between instances.
    #[serde(default)]
    pub config: bool,
    /// Share the `saves/` directory between instances.
    #[serde(default)]
    pub saves: bool,
}

/// Which side(s) of Minecraft a file applies to.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "snake_case")]
pub enum FileSide {
    /// Applies to both the client and the server.
    #[default]
    Both,
    /// Client-only (e.g. most mods with UI).
    Client,
    /// Server-only.
    Server,
}

/// Where a file's bytes can be obtained from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum FileSource {
    /// A specific file version on the Modrinth CDN.
    Modrinth {
        project_id: String,
        version_id: Option<String>,
        url: String,
        filename: Option<String>,
    },
    /// A specific file on CurseForge. `url` is absent when the author disabled
    /// third-party downloads, in which case the file must be fetched manually.
    Curseforge {
        project_id: u32,
        file_id: u32,
        url: Option<String>,
        filename: Option<String>,
    },
    /// A GitHub release asset.
    Github { url: String },
    /// Any other direct URL.
    Url { url: String },
}

/// A single immutable file within an instance.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    /// Relative Unix-style path within the instance directory.
    pub path: SafeRelativeUtf8UnixPathBuf,
    /// Expected SHA-512, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha512: Option<String>,
    /// Expected SHA-1, used for sources that only expose a SHA-1 (CurseForge).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    /// Expected size in bytes.
    pub file_size: u64,
    /// Which side(s) of the game this file belongs to.
    #[serde(default)]
    pub side: FileSide,
    /// Download sources, in priority order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<FileSource>,
    /// Whether this file may be content-addressed. Defaults to `true`, but is
    /// only honoured for paths under [`CAS_DIRECTORIES`].
    #[serde(default = "default_true")]
    pub cas: bool,
    /// Per-environment requirement map, mirroring `.mrpack`'s `env`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<EnvType, SideType>,
}

impl ManifestFile {
    /// True if this file should be stored in and linked from the CAS.
    pub fn uses_cas(&self) -> bool {
        self.cas && contains_cas_path(&self.path)
    }

    /// True if at least one usable content hash is present.
    pub fn has_content_hash(&self) -> bool {
        option_is_present(&self.sha512) || option_is_present(&self.sha1)
    }
}

fn option_is_present(value: &Option<String>) -> bool {
    value
        .as_deref()
        .map(str::trim)
        .is_some_and(|value| !value.is_empty())
}

/// True if a path belongs to a directory that is content-addressed.
///
/// Everything outside [`CAS_DIRECTORIES`] — most importantly mutable state such
/// as `config/`, `saves/`, `options.txt` and `servers.dat` — returns `false`.
pub fn contains_cas_path(path: &SafeRelativeUtf8UnixPathBuf) -> bool {
    let key = canonical_path_key(path);

    // Windows paths are case-insensitive; match directory names case-insensitively.
    let top_level = key
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    if EXCLUDED_DIRECTORIES.contains(&top_level.as_str()) {
        return false;
    }

    if !key.contains('/')
        && EXCLUDED_FILES.contains(&key.to_ascii_lowercase().as_str())
    {
        return false;
    }

    // Require a real file inside the directory (never the bare directory name).
    CAS_DIRECTORIES.contains(&top_level.as_str()) && key.contains('/')
}

/// A normalised string form of a path, used for comparisons and sorting.
///
/// [`SafeRelativeUtf8UnixPathBuf`] guarantees a safe relative Unix path, but two
/// values that differ only by redundant separators or `.` components can still
/// compare unequal, so comparisons go through this canonical form.
pub fn canonical_path_key(path: &SafeRelativeUtf8UnixPathBuf) -> String {
    let mut key = String::new();

    for component in path.components() {
        let part: &str = component.as_ref();

        // Drop `.` components, including a leading `./` that the parser keeps.
        if part == "." {
            continue;
        }

        if !key.is_empty() {
            key.push('/');
        }
        key.push_str(part);
    }

    key
}

impl FewrinthManifest {
    /// Normalises the manifest in place: canonical hashes and loader spelling.
    ///
    /// Applied on load and before saving so the on-disk form is canonical.
    pub fn normalize(&mut self) {
        // `Some(Vanilla)` and `None` both mean "no mod loader"; unify on `None`
        // so the value survives an `.mrpack` round-trip.
        if self.loader == Some(ModLoader::Vanilla) {
            self.loader = None;
        }

        for file in &mut self.files {
            if let Some(sha512) = file.sha512.as_mut() {
                *sha512 = sha512.trim().to_ascii_lowercase();
            }
            if let Some(sha1) = file.sha1.as_mut() {
                *sha1 = sha1.trim().to_ascii_lowercase();
            }

            // `env` is the source of truth; keep the coarse `side` in sync with it
            // so the two can never disagree.
            if !file.env.is_empty() {
                file.side = mrpack::derive_side(&file.env);
            }
        }
    }

    /// Fills in a missing `sha512` for each file from already-resolved hashes.
    ///
    /// Returns how many entries were changed. Used after a run that computed a
    /// SHA-512 for a file that only carried a SHA-1 (typically CurseForge), so
    /// the next run does not re-download it.
    pub fn enrich_hashes(
        &mut self,
        resolved: &BTreeMap<SafeRelativeUtf8UnixPathBuf, CasHash>,
    ) -> usize {
        let mut changed = 0;

        for file in &mut self.files {
            if option_is_present(&file.sha512) {
                continue;
            }

            if let Some(hash) = resolved.get(&file.path) {
                file.sha512 = Some(hash.as_str().to_string());
                changed += 1;
            }
        }

        changed
    }

    /// Reads and validates `fewrinth.json` from an instance directory.
    ///
    /// Returns `Ok(None)` when the file does not exist.
    pub async fn load(instance_dir: &Path) -> crate::Result<Option<Self>> {
        let path = instance_dir.join(MANIFEST_FILE_NAME);

        let bytes = match fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => {
                return Err(crate::ErrorKind::FSError(format!(
                    "Failed to read {}: {error}",
                    path.display()
                ))
                .into());
            }
        };

        let mut manifest: FewrinthManifest = serde_json::from_slice(&bytes)
            .map_err(|error| {
                crate::ErrorKind::ManifestError(format!(
                    "Failed to parse {}: {error}",
                    path.display()
                ))
            })?;

        manifest.normalize();
        manifest.validate()?;

        Ok(Some(manifest))
    }

    /// Serialises the manifest to a deterministic, `git`-friendly JSON string.
    ///
    /// File entries are sorted by their canonical path and map keys are ordered,
    /// so identical content always produces identical bytes. A single trailing
    /// newline is appended.
    pub fn to_json_string(&self) -> crate::Result<String> {
        let mut normalized = self.clone();
        normalized.normalize();
        normalized.files.sort_by(|a, b| {
            canonical_path_key(&a.path).cmp(&canonical_path_key(&b.path))
        });

        let mut json =
            serde_json::to_string_pretty(&normalized).map_err(|error| {
                crate::ErrorKind::ManifestError(format!(
                    "Failed to serialize manifest: {error}"
                ))
            })?;
        json.push('\n');

        Ok(json)
    }

    /// Validates the manifest, returning [`crate::ErrorKind::ManifestError`] on
    /// any structural problem.
    pub fn validate(&self) -> crate::Result<()> {
        if self.format_version == 0
            || self.format_version > MANIFEST_FORMAT_VERSION
        {
            return Err(crate::ErrorKind::ManifestError(format!(
                "Unsupported formatVersion {} (this build supports up to {MANIFEST_FORMAT_VERSION})",
                self.format_version
            ))
            .into());
        }

        if let Some(loader) = self.loader
            && loader != ModLoader::Vanilla
            && !option_is_present(&self.loader_version)
        {
            return Err(crate::ErrorKind::ManifestError(format!(
                "Loader {} requires a loaderVersion",
                loader.as_str()
            ))
            .into());
        }

        let mut seen = HashSet::with_capacity(self.files.len());

        for file in &self.files {
            let key = canonical_path_key(&file.path);

            if key.is_empty() {
                return Err(crate::ErrorKind::ManifestError(
                    "File path is empty after normalization".to_string(),
                )
                .into());
            }

            // Case-insensitive on purpose: such paths collide on Windows/macOS.
            if !seen.insert(key.to_ascii_lowercase()) {
                return Err(crate::ErrorKind::ManifestError(format!(
                    "Duplicate file path in manifest: {key}"
                ))
                .into());
            }

            if !file.has_content_hash() {
                return Err(crate::ErrorKind::ManifestError(format!(
                    "File {key} has neither a sha512 nor a sha1"
                ))
                .into());
            }

            if let Some(sha512) = file.sha512.as_deref().map(str::trim)
                && !sha512.is_empty()
            {
                CasHash::from_hex(sha512).map_err(|error| {
                    crate::ErrorKind::ManifestError(format!(
                        "File {key} has an invalid sha512: {error}"
                    ))
                })?;
            }

            if let Some(sha1) = file.sha1.as_deref().map(str::trim)
                && !sha1.is_empty()
            {
                Sha1Hash::from_hex(sha1).map_err(|error| {
                    crate::ErrorKind::ManifestError(format!(
                        "File {key} has an invalid sha1: {error}"
                    ))
                })?;
            }
        }

        Ok(())
    }

    /// Validates and atomically writes `fewrinth.json` into an instance
    /// directory (temporary file, `sync_all`, rename over the target).
    pub async fn save(&self, instance_dir: &Path) -> crate::Result<()> {
        let mut normalized = self.clone();
        normalized.normalize();
        normalized.validate()?;
        let json = normalized.to_json_string()?;

        write_atomic(&instance_dir.join(MANIFEST_FILE_NAME), json.as_bytes())
            .await
    }
}

/// Removes a partially written temporary file when dropped.
struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Atomically replaces `path` with `bytes`.
async fn write_atomic(path: &Path, bytes: &[u8]) -> crate::Result<()> {
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };

    fs::create_dir_all(&parent).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to create manifest directory {}: {error}",
            parent.display()
        ))
    })?;

    let tmp_path = parent.join(format!(
        ".{MANIFEST_FILE_NAME}.tmp-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let _guard = TempFileGuard(tmp_path.clone());

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .await
        .map_err(|error| {
            crate::ErrorKind::FSError(format!(
                "Failed to create manifest temporary file {}: {error}",
                tmp_path.display()
            ))
        })?;

    file.write_all(bytes).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to write manifest temporary file {}: {error}",
            tmp_path.display()
        ))
    })?;

    file.sync_all().await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to sync manifest temporary file {}: {error}",
            tmp_path.display()
        ))
    })?;
    drop(file);

    fs::rename(&tmp_path, path).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to move manifest into place at {}: {error}",
            path.display()
        ))
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(value: &str) -> SafeRelativeUtf8UnixPathBuf {
        SafeRelativeUtf8UnixPathBuf::try_from(value.to_string()).unwrap()
    }

    fn file(path_str: &str, sha512: &str) -> ManifestFile {
        ManifestFile {
            path: path(path_str),
            sha512: Some(sha512.to_string()),
            sha1: None,
            file_size: 10,
            side: FileSide::Both,
            sources: Vec::new(),
            cas: true,
            env: BTreeMap::new(),
        }
    }

    fn manifest_with(files: Vec<ManifestFile>) -> FewrinthManifest {
        FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files,
        }
    }

    const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_AA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn cas_path_filtering() {
        assert!(contains_cas_path(&path("mods/sodium.jar")));
        assert!(contains_cas_path(&path("resourcepacks/faithful.zip")));
        assert!(contains_cas_path(&path("shaderpacks/bsl.zip")));

        assert!(!contains_cas_path(&path("config/sodium.json")));
        assert!(!contains_cas_path(&path("saves/world/level.dat")));
        assert!(!contains_cas_path(&path("options.txt")));
        assert!(!contains_cas_path(&path("servers.dat")));
        assert!(!contains_cas_path(&path("logs/latest.log")));
        assert!(!contains_cas_path(&path("usercache.json")));

        // Case-insensitive top-level match (Windows-friendly).
        assert!(contains_cas_path(&path("Mods/sodium.jar")));
    }

    #[test]
    fn sorting_is_deterministic() {
        let mut manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file("mods/z.jar", SHA_A), file("mods/a.jar", SHA_AA)],
        };

        let first = manifest.to_json_string().unwrap();
        manifest.files.reverse();
        let second = manifest.to_json_string().unwrap();

        assert_eq!(first, second);
        assert!(first.ends_with('\n'));
        // "mods/a.jar" must sort before "mods/z.jar".
        let a = first.find("mods/a.jar").unwrap();
        let z = first.find("mods/z.jar").unwrap();
        assert!(a < z);
    }

    #[test]
    fn rejects_duplicate_paths() {
        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file("mods/a.jar", SHA_A), file("mods/a.jar", SHA_AA)],
        };

        assert!(matches!(
            manifest.validate(),
            Err(error) if matches!(
                error.downcast_ref::<crate::ErrorKind>(),
                Some(crate::ErrorKind::ManifestError(_))
            )
        ));
    }

    #[test]
    fn rejects_missing_hashes() {
        let mut entry = file("mods/a.jar", SHA_A);
        entry.sha512 = None;
        entry.sha1 = None;

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![entry],
        };

        assert!(manifest.validate().is_err());
    }

    #[test]
    fn accepts_sha1_only() {
        let mut entry = file("mods/a.jar", SHA_A);
        entry.sha512 = None;
        entry.sha1 =
            Some("a9993e364706816aba3e25717850c26c9cd0d89d".to_string());

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![entry],
        };

        assert!(manifest.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_hash() {
        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file("mods/a.jar", "not-a-hash")],
        };

        assert!(manifest.validate().is_err());
    }

    #[tokio::test]
    async fn save_then_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: Some("Test Pack".to_string()),
            game_version: Some("1.20.1".to_string()),
            loader: Some(ModLoader::Fabric),
            loader_version: Some("0.15.0".to_string()),
            shared: SharedFolders::default(),
            files: vec![file("mods/a.jar", SHA_A)],
        };

        manifest.save(dir.path()).await.unwrap();
        let loaded = FewrinthManifest::load(dir.path()).await.unwrap().unwrap();

        assert_eq!(loaded, manifest);
    }

    #[tokio::test]
    async fn load_missing_file_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(FewrinthManifest::load(dir.path()).await.unwrap().is_none());
    }

    #[test]
    fn canonicalizes_leading_dot_slash() {
        assert_eq!(canonical_path_key(&path("./mods/a.jar")), "mods/a.jar");
        assert_eq!(canonical_path_key(&path("mods/./a.jar")), "mods/a.jar");
        assert!(contains_cas_path(&path("./mods/a.jar")));
        // A bare directory name is not a content-addressed file.
        assert!(!contains_cas_path(&path("mods")));
    }

    #[test]
    fn rejects_dot_slash_duplicate() {
        let manifest = manifest_with(vec![
            file("./mods/a.jar", SHA_A),
            file("mods/a.jar", SHA_AA),
        ]);
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn rejects_case_insensitive_duplicate() {
        let manifest = manifest_with(vec![
            file("mods/A.jar", SHA_A),
            file("mods/a.jar", SHA_AA),
        ]);
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn rejects_future_format_version() {
        let mut manifest = manifest_with(vec![file("mods/a.jar", SHA_A)]);
        manifest.format_version = MANIFEST_FORMAT_VERSION + 1;
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn rejects_loader_without_version() {
        let mut manifest = manifest_with(Vec::new());
        manifest.loader = Some(ModLoader::Fabric);
        manifest.loader_version = None;
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn normalizes_hashes_and_loader() {
        let mut entry = file("mods/a.jar", SHA_A);
        entry.sha512 = Some(format!("  {}  ", SHA_A.to_ascii_uppercase()));
        let mut manifest = manifest_with(vec![entry]);
        manifest.loader = Some(ModLoader::Vanilla);

        manifest.normalize();

        assert_eq!(manifest.loader, None);
        assert_eq!(manifest.files[0].sha512.as_deref(), Some(SHA_A));
    }

    #[test]
    fn reconciles_side_from_env() {
        let mut entry = file("mods/a.jar", SHA_A);
        entry.side = FileSide::Client; // Contradicts env below.
        entry.env = BTreeMap::from([
            (EnvType::Client, SideType::Required),
            (EnvType::Server, SideType::Required),
        ]);

        let mut manifest = manifest_with(vec![entry]);
        manifest.normalize();

        assert_eq!(manifest.files[0].side, FileSide::Both);
    }
}
