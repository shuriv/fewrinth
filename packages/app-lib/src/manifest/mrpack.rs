//! Conversion between [`FewrinthManifest`] and the `.mrpack` [`PackFormat`].
//!
//! The `.mrpack` format already carries the Minecraft version and loader info in
//! `pack.dependencies`, so conversion is fully self-contained and does not need
//! out-of-band arguments.
use super::{
    FewrinthManifest, FileSide, FileSource, MANIFEST_FORMAT_VERSION,
    ManifestFile, SharedFolders, canonical_path_key,
};
use crate::api::pack::install_from::{
    EnvType, PackDependency, PackFile, PackFileHash, PackFormat,
};
use crate::state::{ModLoader, SideType};
use std::collections::{BTreeMap, HashMap};

/// Builds a [`FewrinthManifest`] from a parsed `.mrpack` index.
pub fn from_pack_format(pack: &PackFormat) -> crate::Result<FewrinthManifest> {
    let game_version = pack
        .dependencies
        .get(&PackDependency::Minecraft)
        .and_then(|version| non_empty(version));

    let (loader, loader_version) = if let Some(version) =
        pack.dependencies.get(&PackDependency::FabricLoader)
    {
        (Some(ModLoader::Fabric), non_empty(version))
    } else if let Some(version) =
        pack.dependencies.get(&PackDependency::QuiltLoader)
    {
        (Some(ModLoader::Quilt), non_empty(version))
    } else if let Some(version) =
        pack.dependencies.get(&PackDependency::NeoForge)
    {
        (Some(ModLoader::NeoForge), non_empty(version))
    } else if let Some(version) = pack.dependencies.get(&PackDependency::Forge)
    {
        (Some(ModLoader::Forge), non_empty(version))
    } else {
        (None, None)
    };

    let mut files = Vec::with_capacity(pack.files.len());

    for pack_file in &pack.files {
        let sha512 = pack_file
            .hashes
            .get(&PackFileHash::Sha512)
            .and_then(|hash| non_empty(hash));
        let sha1 = pack_file
            .hashes
            .get(&PackFileHash::Sha1)
            .and_then(|hash| non_empty(hash));

        let env: BTreeMap<EnvType, SideType> = pack_file
            .env
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();

        let sources = pack_file
            .downloads
            .iter()
            .map(|url| source_from_url(url))
            .collect();

        files.push(ManifestFile {
            path: pack_file.path.clone(),
            sha512,
            sha1,
            file_size: pack_file.file_size as u64,
            side: derive_side(&env),
            sources,
            cas: true,
            env,
        });
    }

    let manifest = FewrinthManifest {
        format_version: MANIFEST_FORMAT_VERSION,
        name: non_empty(&pack.name),
        game_version,
        loader,
        loader_version,
        shared: SharedFolders::default(),
        files,
    };

    manifest.validate()?;

    Ok(manifest)
}

/// Builds a `.mrpack` [`PackFormat`] from a [`FewrinthManifest`].
pub fn to_pack_format(
    manifest: &FewrinthManifest,
) -> crate::Result<PackFormat> {
    manifest.validate()?;

    let mut dependencies = HashMap::new();

    if let Some(game_version) = manifest
        .game_version
        .as_ref()
        .and_then(|value| non_empty(value))
    {
        dependencies.insert(PackDependency::Minecraft, game_version);
    }

    if let Some(loader) = manifest.loader {
        let dependency = match loader {
            ModLoader::Fabric => Some(PackDependency::FabricLoader),
            ModLoader::Quilt => Some(PackDependency::QuiltLoader),
            ModLoader::Forge => Some(PackDependency::Forge),
            ModLoader::NeoForge => Some(PackDependency::NeoForge),
            ModLoader::Vanilla => None,
        };

        if let (Some(dependency), Some(version)) = (
            dependency,
            manifest
                .loader_version
                .as_ref()
                .and_then(|value| non_empty(value)),
        ) {
            dependencies.insert(dependency, version);
        }
    }

    let mut files = Vec::with_capacity(manifest.files.len());

    for file in &manifest.files {
        let mut hashes = HashMap::new();

        if let Some(sha512) =
            file.sha512.as_ref().and_then(|value| non_empty(value))
        {
            hashes.insert(PackFileHash::Sha512, sha512);
        }

        if let Some(sha1) =
            file.sha1.as_ref().and_then(|value| non_empty(value))
        {
            hashes.insert(PackFileHash::Sha1, sha1);
        }

        let downloads = file.sources.iter().filter_map(source_url).collect();

        // Synthesize an env from the coarse side when there is none, so the side
        // survives an `.mrpack` round-trip. `Unknown` is not a valid `.mrpack`
        // value and is dropped.
        let mut env_map: HashMap<EnvType, SideType> = file
            .env
            .iter()
            .filter(|(_, value)| !matches!(value, SideType::Unknown))
            .map(|(key, value)| (*key, value.clone()))
            .collect();

        if env_map.is_empty() {
            match file.side {
                FileSide::Both => {}
                FileSide::Client => {
                    env_map.insert(EnvType::Client, SideType::Required);
                    env_map.insert(EnvType::Server, SideType::Unsupported);
                }
                FileSide::Server => {
                    env_map.insert(EnvType::Client, SideType::Unsupported);
                    env_map.insert(EnvType::Server, SideType::Required);
                }
            }
        }

        let env = if env_map.is_empty() {
            None
        } else {
            Some(env_map)
        };

        let file_size = u32::try_from(file.file_size).map_err(|_| {
            crate::ErrorKind::ManifestError(format!(
                "File {} exceeds the .mrpack size limit of 4 GiB",
                canonical_path_key(&file.path)
            ))
        })?;

        files.push(PackFile {
            path: file.path.clone(),
            hashes,
            env,
            downloads,
            file_size,
        });
    }

    Ok(PackFormat {
        // `.mrpack`'s `game` is the game identifier, not the game version.
        game: "minecraft".to_string(),
        format_version: 1,
        version_id: "1".to_string(),
        name: manifest.name.clone().unwrap_or_default(),
        summary: None,
        files,
        dependencies,
    })
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Maps a download URL to the most specific source representation.
fn source_from_url(url: &str) -> FileSource {
    if let Some((project_id, version_id, filename)) = parse_modrinth_cdn(url) {
        return FileSource::Modrinth {
            project_id,
            version_id: Some(version_id),
            url: url.to_string(),
            filename: Some(filename),
        };
    }

    if is_github_release(url) {
        return FileSource::Github {
            url: url.to_string(),
        };
    }

    FileSource::Url {
        url: url.to_string(),
    }
}

/// True for a GitHub release asset URL
/// (`https://github.com/.../releases/download/...`).
fn is_github_release(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);

    rest.starts_with("github.com/") && url.contains("/releases/download/")
}

/// Parses `https://cdn.modrinth.com/data/<project>/versions/<version>/<file>`.
fn parse_modrinth_cdn(url: &str) -> Option<(String, String, String)> {
    let rest = url.strip_prefix("https://cdn.modrinth.com/data/")?;
    let mut parts = rest.splitn(4, '/');

    let project_id = parts.next()?;
    let kind = parts.next()?;
    let version_id = parts.next()?;
    let filename = parts.next()?;

    if kind != "versions"
        || project_id.is_empty()
        || version_id.is_empty()
        || filename.is_empty()
    {
        return None;
    }

    Some((
        project_id.to_string(),
        version_id.to_string(),
        filename.to_string(),
    ))
}

/// The primary URL of a source, if it has one.
fn source_url(source: &FileSource) -> Option<String> {
    match source {
        FileSource::Modrinth { url, .. }
        | FileSource::Github { url }
        | FileSource::Url { url } => Some(url.clone()),
        FileSource::Curseforge { url, .. } => url.clone(),
    }
}

/// Best-effort derivation of the coarse client/server side from `.mrpack`'s env.
pub(crate) fn derive_side(env: &BTreeMap<EnvType, SideType>) -> FileSide {
    if env.is_empty() {
        return FileSide::Both;
    }

    let client_supported =
        !matches!(env.get(&EnvType::Client), Some(SideType::Unsupported));
    let server_supported =
        !matches!(env.get(&EnvType::Server), Some(SideType::Unsupported));

    match (client_supported, server_supported) {
        (true, false) => FileSide::Client,
        (false, true) => FileSide::Server,
        _ => FileSide::Both,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::{hash_bytes, hash_bytes_sha1};
    use path_util::SafeRelativeUtf8UnixPathBuf;

    const MODRINTH_URL: &str =
        "https://cdn.modrinth.com/data/AABBCC/versions/112233/mymod-1.0.jar";
    const GITHUB_URL: &str =
        "https://github.com/owner/repo/releases/download/v1.0/thing.jar";
    const DIRECT_URL: &str = "https://example.com/thing.jar";

    fn path(value: &str) -> SafeRelativeUtf8UnixPathBuf {
        SafeRelativeUtf8UnixPathBuf::try_from(value.to_string()).unwrap()
    }

    fn manifest() -> FewrinthManifest {
        let sha_a = hash_bytes(b"a");
        let sha_b = hash_bytes(b"b");
        let sha1_a = hash_bytes_sha1(b"a");

        FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: Some("Roundtrip".to_string()),
            game_version: Some("1.20.1".to_string()),
            loader: Some(ModLoader::Fabric),
            loader_version: Some("0.15.0".to_string()),
            shared: SharedFolders::default(),
            files: vec![
                ManifestFile {
                    path: path("mods/sodium.jar"),
                    sha512: Some(sha_a.as_str().to_string()),
                    sha1: Some(sha1_a.as_str().to_string()),
                    file_size: 1234,
                    side: FileSide::Client,
                    sources: vec![FileSource::Modrinth {
                        project_id: "AABBCC".to_string(),
                        version_id: Some("112233".to_string()),
                        url: MODRINTH_URL.to_string(),
                        filename: Some("mymod-1.0.jar".to_string()),
                    }],
                    cas: true,
                    env: BTreeMap::from([
                        (EnvType::Client, SideType::Required),
                        (EnvType::Server, SideType::Unsupported),
                    ]),
                },
                ManifestFile {
                    path: path("mods/lib.jar"),
                    sha512: Some(sha_b.as_str().to_string()),
                    sha1: None,
                    file_size: 5678,
                    side: FileSide::Both,
                    sources: vec![
                        FileSource::Github {
                            url: GITHUB_URL.to_string(),
                        },
                        FileSource::Url {
                            url: DIRECT_URL.to_string(),
                        },
                    ],
                    cas: true,
                    env: BTreeMap::new(),
                },
            ],
        }
    }

    #[test]
    fn roundtrips_through_pack_format() {
        let original = manifest();
        let pack = to_pack_format(&original).unwrap();
        let back = from_pack_format(&pack).unwrap();

        assert_eq!(back, original);
    }

    #[test]
    fn extracts_loader_from_dependencies() {
        let mut pack = to_pack_format(&manifest()).unwrap();

        // The manifest's game version must be recovered from dependencies, not
        // from the (here deliberately wrong) `game` field.
        pack.game = "wrong".to_string();

        let back = from_pack_format(&pack).unwrap();

        assert_eq!(back.game_version.as_deref(), Some("1.20.1"));
        assert_eq!(back.loader, Some(ModLoader::Fabric));
        assert_eq!(back.loader_version.as_deref(), Some("0.15.0"));
        assert_eq!(
            pack.dependencies
                .get(&PackDependency::Minecraft)
                .map(String::as_str),
            Some("1.20.1")
        );
        assert_eq!(
            pack.dependencies
                .get(&PackDependency::FabricLoader)
                .map(String::as_str),
            Some("0.15.0")
        );
    }

    #[test]
    fn maps_download_urls() {
        assert_eq!(
            source_from_url(MODRINTH_URL),
            FileSource::Modrinth {
                project_id: "AABBCC".to_string(),
                version_id: Some("112233".to_string()),
                url: MODRINTH_URL.to_string(),
                filename: Some("mymod-1.0.jar".to_string()),
            }
        );

        assert_eq!(
            source_from_url(GITHUB_URL),
            FileSource::Github {
                url: GITHUB_URL.to_string(),
            }
        );

        assert_eq!(
            source_from_url(DIRECT_URL),
            FileSource::Url {
                url: DIRECT_URL.to_string(),
            }
        );

        // A GitHub URL that is not a release asset stays a plain URL.
        assert_eq!(
            source_from_url("https://github.com/owner/repo"),
            FileSource::Url {
                url: "https://github.com/owner/repo".to_string(),
            }
        );
    }

    #[test]
    fn writes_game_identifier_not_version() {
        let pack = to_pack_format(&manifest()).unwrap();

        assert_eq!(pack.game, "minecraft");
        assert_eq!(
            pack.dependencies
                .get(&PackDependency::Minecraft)
                .map(String::as_str),
            Some("1.20.1")
        );
    }

    #[test]
    fn preserves_side_without_env() {
        let mut original = manifest();
        original.files = vec![ManifestFile {
            path: path("mods/client-only.jar"),
            sha512: Some(hash_bytes(b"x").as_str().to_string()),
            sha1: None,
            file_size: 42,
            side: FileSide::Client,
            sources: Vec::new(),
            cas: true,
            env: BTreeMap::new(),
        }];

        let pack = to_pack_format(&original).unwrap();

        // A client-only side is encoded into the `.mrpack` env.
        let env = pack.files[0].env.as_ref().unwrap();
        assert_eq!(env.get(&EnvType::Client), Some(&SideType::Required));
        assert_eq!(env.get(&EnvType::Server), Some(&SideType::Unsupported));

        // ...and decoded back to the same side.
        let back = from_pack_format(&pack).unwrap();
        assert_eq!(back.files[0].side, FileSide::Client);
    }

    #[test]
    fn rejects_oversized_files() {
        let mut original = manifest();
        original.files[0].file_size = u32::MAX as u64 + 1;

        assert!(to_pack_format(&original).is_err());
    }

    #[test]
    fn accepts_http_github_releases() {
        assert_eq!(
            source_from_url(
                "http://github.com/owner/repo/releases/download/v1/thing.jar"
            ),
            FileSource::Github {
                url: "http://github.com/owner/repo/releases/download/v1/thing.jar"
                    .to_string(),
            }
        );
    }
}
