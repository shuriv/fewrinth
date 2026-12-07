//! Multi-source resolution and instance materialization.
//!
//! [`apply_manifest`] turns a [`FewrinthManifest`] into files on disk: it picks
//! the right sources, streams downloads straight into the CAS (or, for
//! `cas: false` entries, straight into the instance), and hard-links immutable
//! assets from the CAS. A [`FetchSemaphore`] permit is held only while a network
//! response body is being streamed, never while waiting on the user.
//!
//! Files that no automatic source can deliver are collected into a single batch
//! and handed to [`DownloadsWatcher::wait_for_all`], so the user is asked to
//! download them once, in any order, rather than one at a time.
pub mod cf_watch;

pub use cf_watch::{
    DownloadsWatcher, FoundDownload, MatchedDownload, WatchRequest,
};

use crate::api::pack::install_from::EnvType;
use crate::cas::{
    CasHash, CasStore, ExpectedDigests, MaterializeMethod, Sha1Hash,
};
use crate::manifest::{
    FewrinthManifest, FileSide, FileSource, MANIFEST_FILE_NAME, ManifestFile,
    canonical_path_key,
};
use crate::state::SideType;
use crate::util::fetch::FetchSemaphore;
use futures::TryStreamExt;
use path_util::SafeRelativeUtf8UnixPathBuf;
use reqwest::StatusCode;
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;
use tokio::fs;
use tokio_util::io::StreamReader;
use tokio_util::sync::CancellationToken;
use url::Url;

/// HTTP client used for downloads, with a redirect policy that refuses to follow
/// redirects into private or loopback addresses.
pub(crate) static SOURCES_CLIENT: LazyLock<reqwest::Client> =
    LazyLock::new(|| {
        crate::install_crypto_provider();
        reqwest::Client::builder()
            .user_agent(crate::launcher_user_agent())
            .redirect(Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    return attempt.stop();
                }
                if url_host_is_private(attempt.url()) {
                    return attempt.stop();
                }
                attempt.follow()
            }))
            .build()
            .expect("failed to build the sources HTTP client")
    });

/// Why a file was left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// The file does not apply to the requested side.
    WrongSide,
    /// A non-CAS file already exists and may hold user changes.
    NonCasPresent,
    /// The instance already has the correct content.
    AlreadyMaterialized,
    /// Nothing was written because this was a dry run.
    DryRun,
}

/// A file that no automatic source could deliver and that the user must download.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedFileInfo {
    /// Relative canonical path within the instance.
    pub path: String,
    /// File name (last path component).
    pub name: String,
    /// CurseForge file page, when the file came from CurseForge.
    pub curseforge_url: Option<String>,
}

/// Progress emitted while applying a manifest.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ApplyEvent {
    /// Some files could not be fetched automatically and are waiting to be
    /// downloaded manually; the watcher is now waiting for the whole batch.
    WaitingForDownloads { files: Vec<BlockedFileInfo> },
    /// A manually-downloaded file was detected in the downloads folder and
    /// ingested into the CAS.
    DownloadMatched { path: String, name: String },
    /// A file was downloaded from a network source into the CAS.
    Fetched {
        path: String,
        hash: CasHash,
        #[serde(rename = "sourceIndex")]
        source_index: usize,
    },
    /// A file was hard-linked from the CAS.
    Linked { path: String },
    /// A file was copied from the CAS (hard link not possible).
    Copied { path: String },
    /// A file was left alone.
    Skipped { path: String, reason: SkipReason },
    /// A file could not be applied.
    Failed { path: String, error: String },
}

/// Options controlling [`apply_manifest`].
#[derive(Debug, Clone)]
pub struct ApplyOpts {
    /// Which side the instance is being built for.
    pub side: FileSide,
    /// Re-hash instance files instead of trusting size/inode shortcuts.
    pub verify: bool,
    /// Do not write anything; only report what would happen.
    pub dry_run: bool,
    /// Overwrite existing `cas: false` files (configs, options, ...).
    pub overwrite_non_cas: bool,
    /// Permit `http://` and private hosts. Only for tests with a local server.
    pub allow_http: bool,
    /// Per-request network timeout.
    pub timeout: Duration,
    /// How long to wait for the whole batch of manually-downloaded files.
    pub wait_timeout: Duration,
}

impl Default for ApplyOpts {
    fn default() -> Self {
        Self {
            side: FileSide::Both,
            verify: false,
            dry_run: false,
            overwrite_non_cas: false,
            allow_http: false,
            timeout: Duration::from_secs(300),
            wait_timeout: Duration::from_secs(15 * 60),
        }
    }
}

/// Summary of an [`apply_manifest`] run.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    /// Files downloaded into the CAS or written directly into the instance.
    pub fetched: usize,
    /// Files hard-linked from the CAS.
    pub linked: usize,
    /// Files copied from the CAS.
    pub copied: usize,
    /// Files left alone.
    pub skipped: usize,
    /// Paths that could not be applied.
    pub failed: Vec<String>,
    /// The SHA-512 actually used for each applied file, so a manifest that only
    /// carried a SHA-1 can be enriched with the computed `sha512`.
    pub resolved_hashes: BTreeMap<SafeRelativeUtf8UnixPathBuf, CasHash>,
}

/// Result of resolving a single file's sources.
#[derive(Debug, Clone)]
pub enum FetchOutcome {
    /// The file was stored in the CAS from the given source (by index).
    Stored { hash: CasHash, source_index: usize },
    /// Every automatic source was blocked; the file must be fetched manually.
    Blocked,
}

/// Shared context for source resolution.
pub struct FetchCtx<'a> {
    pub store: &'a CasStore,
    pub semaphore: &'a FetchSemaphore,
    pub allow_http: bool,
    pub timeout: Duration,
    pub cancel: Option<&'a CancellationToken>,
}

/// Downloads a file from its sources into the CAS, trying each source in order.
pub async fn resolve_and_fetch(
    file: &ManifestFile,
    ctx: &FetchCtx<'_>,
) -> crate::Result<FetchOutcome> {
    try_sources(file, ctx, Destination::Cas).await
}

/// Loads `fewrinth.json`, applies it to the instance, and enriches it with any
/// SHA-512 computed during the run.
///
/// A manifest entry that only carried a SHA-1 (typically from CurseForge) gets
/// its SHA-512 filled in and is saved, so the next run can skip re-downloading
/// it.
pub async fn sync_instance(
    store: &CasStore,
    instance_dir: &Path,
    opts: &ApplyOpts,
    semaphore: &FetchSemaphore,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> crate::Result<ApplyReport> {
    let manifest =
        FewrinthManifest::load(instance_dir).await?.ok_or_else(|| {
            crate::ErrorKind::ManifestError(format!(
                "No {MANIFEST_FILE_NAME} in {}",
                instance_dir.display()
            ))
        })?;

    let report = apply_manifest(
        store,
        instance_dir,
        &manifest,
        opts,
        semaphore,
        cancel,
        &on_event,
    )
    .await?;

    if !opts.dry_run && !report.resolved_hashes.is_empty() {
        let mut updated = manifest;
        if updated.enrich_hashes(&report.resolved_hashes) > 0 {
            updated.save(instance_dir).await?;
        }
    }

    Ok(report)
}

enum FileOutcome {
    Done,
    Blocked {
        info: BlockedFileInfo,
        request: WatchRequest,
    },
}

/// Applies a manifest to an instance directory.
pub async fn apply_manifest(
    store: &CasStore,
    instance_dir: &Path,
    manifest: &FewrinthManifest,
    opts: &ApplyOpts,
    semaphore: &FetchSemaphore,
    cancel: Option<&CancellationToken>,
    on_event: impl Fn(ApplyEvent),
) -> crate::Result<ApplyReport> {
    let mut manifest = manifest.clone();
    manifest.normalize();
    manifest.validate()?;

    fs::create_dir_all(instance_dir).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to create instance directory {}: {error}",
            instance_dir.display()
        ))
    })?;

    let ctx = FetchCtx {
        store,
        semaphore,
        allow_http: opts.allow_http,
        timeout: opts.timeout,
        cancel,
    };

    let mut report = ApplyReport::default();
    // Files that must be downloaded manually: (manifest file, target, info, request).
    let mut blocked: Vec<(
        ManifestFile,
        PathBuf,
        BlockedFileInfo,
        WatchRequest,
    )> = Vec::new();

    for file in &manifest.files {
        let key = canonical_path_key(&file.path);

        if !side_allows(file, opts.side) {
            report.skipped += 1;
            on_event(ApplyEvent::Skipped {
                path: key,
                reason: SkipReason::WrongSide,
            });
            continue;
        }

        let target = instance_dir.join(&key);
        if let Err(error) = ensure_within_instance(instance_dir, &target).await
        {
            report.failed.push(key.clone());
            on_event(ApplyEvent::Failed {
                path: key,
                error: error.to_string(),
            });
            continue;
        }

        let result = if file.uses_cas() {
            apply_cas_file(
                file,
                &key,
                &target,
                &ctx,
                opts,
                store,
                &mut report,
                &on_event,
            )
            .await
        } else {
            apply_non_cas_file(
                file,
                &key,
                &target,
                &ctx,
                opts,
                &mut report,
                &on_event,
            )
            .await
        };

        match result {
            Ok(FileOutcome::Done) => {}
            Ok(FileOutcome::Blocked { info, request }) => {
                blocked.push((file.clone(), target, info, request));
            }
            Err(error) => {
                report.failed.push(key.clone());
                on_event(ApplyEvent::Failed {
                    path: key,
                    error: error.to_string(),
                });
            }
        }
    }

    if !blocked.is_empty() && !opts.dry_run {
        wait_for_blocked(store, &mut report, &blocked, opts, cancel, &on_event)
            .await;
    }

    Ok(report)
}

/// Hands the whole batch of blocked files to the downloads watcher at once.
async fn wait_for_blocked(
    store: &CasStore,
    report: &mut ApplyReport,
    blocked: &[(ManifestFile, PathBuf, BlockedFileInfo, WatchRequest)],
    opts: &ApplyOpts,
    cancel: Option<&CancellationToken>,
    on_event: &impl Fn(ApplyEvent),
) {
    on_event(ApplyEvent::WaitingForDownloads {
        files: blocked.iter().map(|(_, _, info, _)| info.clone()).collect(),
    });

    let requests: Vec<WatchRequest> = blocked
        .iter()
        .map(|(_, _, _, request)| request.clone())
        .collect();

    let watcher = DownloadsWatcher::default();
    let matched = watcher
        .wait_for_all_with_progress(
            store,
            &requests,
            opts.wait_timeout,
            cancel,
            |matched_item| {
                if let Some((_, _, info, _)) =
                    blocked.get(matched_item.request_index)
                {
                    on_event(ApplyEvent::DownloadMatched {
                        path: info.path.clone(),
                        name: info.name.clone(),
                    });
                }
            },
        )
        .await
        .unwrap_or_else(|error| {
            tracing::warn!("Downloads watcher failed: {error}");
            Vec::new()
        });

    let mut matched_by_index: BTreeMap<usize, FoundDownload> = matched
        .into_iter()
        .map(|matched| (matched.request_index, matched.found))
        .collect();

    for (index, (file, target, info, _)) in blocked.iter().enumerate() {
        let key = info.path.clone();

        let Some(found) = matched_by_index.remove(&index) else {
            report.failed.push(key.clone());
            on_event(ApplyEvent::Failed {
                path: key,
                error: "file was not found in the downloads folder".to_string(),
            });
            continue;
        };

        report.fetched += 1;
        report
            .resolved_hashes
            .insert(file.path.clone(), found.hash.clone());

        match store.materialize(&found.hash, target).await {
            Ok(MaterializeMethod::HardLink) => {
                report.linked += 1;
                on_event(ApplyEvent::Linked { path: key });
            }
            Ok(MaterializeMethod::Copy) => {
                report.copied += 1;
                on_event(ApplyEvent::Copied { path: key });
            }
            Err(error) => {
                report.failed.push(key.clone());
                on_event(ApplyEvent::Failed {
                    path: key,
                    error: error.to_string(),
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn apply_cas_file(
    file: &ManifestFile,
    key: &str,
    target: &Path,
    ctx: &FetchCtx<'_>,
    opts: &ApplyOpts,
    store: &CasStore,
    report: &mut ApplyReport,
    on_event: &impl Fn(ApplyEvent),
) -> crate::Result<FileOutcome> {
    let known_hash = present_hash(&file.sha512)
        .map(CasHash::from_hex)
        .transpose()?;

    if let Some(hash) = &known_hash {
        if store.is_materialized(hash, target, opts.verify).await? {
            report.skipped += 1;
            report
                .resolved_hashes
                .insert(file.path.clone(), hash.clone());
            on_event(ApplyEvent::Skipped {
                path: key.to_string(),
                reason: SkipReason::AlreadyMaterialized,
            });
            return Ok(FileOutcome::Done);
        }

        if opts.dry_run {
            report.skipped += 1;
            on_event(ApplyEvent::Skipped {
                path: key.to_string(),
                reason: SkipReason::DryRun,
            });
            return Ok(FileOutcome::Done);
        }

        // Already in the CAS from a previous run: verify if requested, then link.
        if store.contains(hash).await
            && (!opts.verify || store.verify(hash).await.unwrap_or(false))
        {
            let hash = hash.clone();
            materialize_and_record(
                file, key, target, &hash, store, report, on_event,
            )
            .await?;
            return Ok(FileOutcome::Done);
        }
    } else if opts.dry_run {
        report.skipped += 1;
        on_event(ApplyEvent::Skipped {
            path: key.to_string(),
            reason: SkipReason::DryRun,
        });
        return Ok(FileOutcome::Done);
    }

    match resolve_and_fetch(file, ctx).await? {
        FetchOutcome::Stored { hash, source_index } => {
            report.fetched += 1;
            on_event(ApplyEvent::Fetched {
                path: key.to_string(),
                hash: hash.clone(),
                source_index,
            });
            materialize_and_record(
                file, key, target, &hash, store, report, on_event,
            )
            .await?;
            Ok(FileOutcome::Done)
        }
        FetchOutcome::Blocked => Ok(FileOutcome::Blocked {
            info: BlockedFileInfo {
                path: key.to_string(),
                name: key.rsplit('/').next().unwrap_or(key).to_string(),
                curseforge_url: curseforge_url(file),
            },
            request: WatchRequest::from_manifest_file(file)?,
        }),
    }
}

async fn materialize_and_record(
    file: &ManifestFile,
    key: &str,
    target: &Path,
    hash: &CasHash,
    store: &CasStore,
    report: &mut ApplyReport,
    on_event: &impl Fn(ApplyEvent),
) -> crate::Result<()> {
    let method = store.materialize(hash, target).await?;
    report
        .resolved_hashes
        .insert(file.path.clone(), hash.clone());

    match method {
        MaterializeMethod::HardLink => {
            report.linked += 1;
            on_event(ApplyEvent::Linked {
                path: key.to_string(),
            });
        }
        MaterializeMethod::Copy => {
            report.copied += 1;
            on_event(ApplyEvent::Copied {
                path: key.to_string(),
            });
        }
    }

    Ok(())
}

async fn apply_non_cas_file(
    file: &ManifestFile,
    key: &str,
    target: &Path,
    ctx: &FetchCtx<'_>,
    opts: &ApplyOpts,
    report: &mut ApplyReport,
    on_event: &impl Fn(ApplyEvent),
) -> crate::Result<FileOutcome> {
    if target.exists() && !opts.overwrite_non_cas {
        report.skipped += 1;
        on_event(ApplyEvent::Skipped {
            path: key.to_string(),
            reason: SkipReason::NonCasPresent,
        });
        return Ok(FileOutcome::Done);
    }

    if opts.dry_run {
        report.skipped += 1;
        on_event(ApplyEvent::Skipped {
            path: key.to_string(),
            reason: SkipReason::DryRun,
        });
        return Ok(FileOutcome::Done);
    }

    match try_sources(file, ctx, Destination::Path(target)).await? {
        FetchOutcome::Stored { hash, source_index } => {
            report.fetched += 1;
            report
                .resolved_hashes
                .insert(file.path.clone(), hash.clone());
            on_event(ApplyEvent::Fetched {
                path: key.to_string(),
                hash,
                source_index,
            });
        }
        FetchOutcome::Blocked => {
            report.failed.push(key.to_string());
            on_event(ApplyEvent::Failed {
                path: key.to_string(),
                error: "all sources for this file are blocked and it is not content-addressed".to_string(),
            });
        }
    }

    Ok(FileOutcome::Done)
}

enum Destination<'a> {
    Cas,
    Path(&'a Path),
}

async fn try_sources(
    file: &ManifestFile,
    ctx: &FetchCtx<'_>,
    destination: Destination<'_>,
) -> crate::Result<FetchOutcome> {
    let sha512 = present_hash(&file.sha512)
        .map(CasHash::from_hex)
        .transpose()?;
    let sha1 = present_hash(&file.sha1)
        .map(Sha1Hash::from_hex)
        .transpose()?;
    let expected = ExpectedDigests {
        sha512: sha512.as_ref(),
        sha1: sha1.as_ref(),
        file_size: (file.file_size > 0).then_some(file.file_size),
    };

    let mut blocked = false;
    let mut last_error: Option<crate::Error> = None;

    for (index, source) in file.sources.iter().enumerate() {
        let url = match source_download_url(source) {
            SourceUrl::Url(url) => url,
            SourceUrl::Blocked => {
                blocked = true;
                continue;
            }
        };

        let result = match destination {
            Destination::Cas => download_into_cas(ctx, &url, expected).await,
            Destination::Path(path) => {
                download_into_path(ctx, &url, path, expected).await
            }
        };

        match result {
            Ok(hash) => {
                return Ok(FetchOutcome::Stored {
                    hash,
                    source_index: index,
                });
            }
            Err(DownloadError::Blocked) => blocked = true,
            Err(DownloadError::Failed(error)) => last_error = Some(error),
        }
    }

    if blocked {
        return Ok(FetchOutcome::Blocked);
    }

    Err(last_error.unwrap_or_else(|| {
        crate::ErrorKind::ManifestError(format!(
            "No usable download source for {}",
            canonical_path_key(&file.path)
        ))
        .into()
    }))
}

enum SourceUrl {
    Url(String),
    Blocked,
}

fn source_download_url(source: &FileSource) -> SourceUrl {
    match source {
        FileSource::Modrinth { url, .. }
        | FileSource::Github { url }
        | FileSource::Url { url } => SourceUrl::Url(url.clone()),
        FileSource::Curseforge { url: Some(url), .. } => {
            SourceUrl::Url(url.clone())
        }
        FileSource::Curseforge { url: None, .. } => SourceUrl::Blocked,
    }
}

fn curseforge_url(file: &ManifestFile) -> Option<String> {
    file.sources.iter().find_map(|source| match source {
        FileSource::Curseforge {
            project_id,
            file_id,
            ..
        } => Some(format!(
            "https://www.curseforge.com/projects/{project_id}/files/{file_id}"
        )),
        _ => None,
    })
}

enum DownloadError {
    /// The source refused to serve the file (403/404/410); try another source.
    Blocked,
    /// The download or verification failed.
    Failed(crate::Error),
}

/// Opens a validated response, rejecting redirects to private hosts.
async fn send_response(
    ctx: &FetchCtx<'_>,
    url: &str,
) -> Result<reqwest::Response, DownloadError> {
    validate_url(url, ctx.allow_http).map_err(DownloadError::Failed)?;

    let request = SOURCES_CLIENT.get(url).timeout(ctx.timeout).send();

    let response = match ctx.cancel {
        Some(token) => tokio::select! {
            result = request => result,
            _ = token.cancelled() => {
                return Err(DownloadError::Failed(cancelled_error()));
            }
        },
        None => request.await,
    }
    .map_err(|error| DownloadError::Failed(error.into()))?;

    let status = response.status();
    if matches!(
        status,
        StatusCode::FORBIDDEN
            | StatusCode::NOT_FOUND
            | StatusCode::UNAUTHORIZED
            | StatusCode::GONE
    ) {
        return Err(DownloadError::Blocked);
    }

    if status.is_redirection() {
        return Err(DownloadError::Failed(
            crate::ErrorKind::InputError(format!(
                "Refusing an unexpected redirect while downloading '{url}'"
            ))
            .into(),
        ));
    }

    let response = response
        .error_for_status()
        .map_err(|error| DownloadError::Failed(error.into()))?;

    // Re-validate the final URL: a redirect must not downgrade to http or land
    // on a private host.
    validate_url(response.url().as_str(), ctx.allow_http)
        .map_err(DownloadError::Failed)?;

    Ok(response)
}

async fn download_into_cas(
    ctx: &FetchCtx<'_>,
    url: &str,
    expected: ExpectedDigests<'_>,
) -> Result<CasHash, DownloadError> {
    let permit = acquire_permit(ctx.semaphore, ctx.cancel).await?;

    let response = send_response(ctx, url).await?;

    // The permit is held only while the body streams into the CAS.
    let stream = response.bytes_stream().map_err(std::io::Error::other);
    let mut reader = Box::pin(StreamReader::new(stream));
    let result = ctx.store.insert_reader(&mut reader, expected).await;

    drop(permit);

    result
        .map(|insert| insert.hash)
        .map_err(DownloadError::Failed)
}

async fn download_into_path(
    ctx: &FetchCtx<'_>,
    url: &str,
    target: &Path,
    expected: ExpectedDigests<'_>,
) -> Result<CasHash, DownloadError> {
    let permit = acquire_permit(ctx.semaphore, ctx.cancel).await?;

    let response = send_response(ctx, url).await?;

    let parent = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&parent).await.map_err(|error| {
        DownloadError::Failed(
            crate::ErrorKind::FSError(format!(
                "Failed to create directory {}: {error}",
                parent.display()
            ))
            .into(),
        )
    })?;

    let (hash, _size, tmp_path) = {
        let stream = response.bytes_stream().map_err(std::io::Error::other);
        let mut reader = Box::pin(StreamReader::new(stream));
        ctx.store
            .write_temp_verified(&parent, &mut reader, expected)
            .await
            .map_err(DownloadError::Failed)?
    };

    drop(permit);

    let guard = TempFileGuard(tmp_path.clone());

    fs::rename(&tmp_path, target).await.map_err(|error| {
        DownloadError::Failed(
            crate::ErrorKind::FSError(format!(
                "Failed to move downloaded file into {}: {error}",
                target.display()
            ))
            .into(),
        )
    })?;

    drop(guard);

    Ok(hash)
}

async fn acquire_permit<'a>(
    semaphore: &'a FetchSemaphore,
    cancel: Option<&CancellationToken>,
) -> Result<tokio::sync::SemaphorePermit<'a>, DownloadError> {
    let acquire = semaphore.0.acquire();

    match cancel {
        Some(token) => tokio::select! {
            result = acquire => {
                result.map_err(|error| DownloadError::Failed(error.into()))
            }
            _ = token.cancelled() => {
                Err(DownloadError::Failed(cancelled_error()))
            }
        },
        None => acquire
            .await
            .map_err(|error| DownloadError::Failed(error.into())),
    }
}

/// Removes a partially written temporary file when dropped.
struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn cancelled_error() -> crate::Error {
    crate::ErrorKind::CasError("download cancelled".to_string()).into()
}

/// Returns a trimmed, non-empty hash string, if present.
fn present_hash(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// True if the file applies to the requested side.
fn side_allows(file: &ManifestFile, side: FileSide) -> bool {
    match side {
        FileSide::Both => true,
        FileSide::Client => {
            file.side != FileSide::Server
                && !matches!(
                    file.env.get(&EnvType::Client),
                    Some(SideType::Unsupported)
                )
        }
        FileSide::Server => {
            file.side != FileSide::Client
                && !matches!(
                    file.env.get(&EnvType::Server),
                    Some(SideType::Unsupported)
                )
        }
    }
}

/// Only allows `https` (and `http` when explicitly permitted) to non-private
/// hosts.
fn validate_url(url: &str, allow_http: bool) -> crate::Result<()> {
    let parsed = Url::parse(url).map_err(|error| {
        crate::ErrorKind::InputError(format!("Invalid URL '{url}': {error}"))
    })?;

    match parsed.scheme() {
        "https" => {}
        "http" if allow_http => {}
        scheme => {
            return Err(crate::ErrorKind::InputError(format!(
                "Disallowed URL scheme '{scheme}' in '{url}'"
            ))
            .into());
        }
    }

    let host = parsed.host().ok_or_else(|| {
        crate::ErrorKind::InputError(format!("URL has no host: '{url}'"))
    })?;

    if !allow_http && host_is_private(&host) {
        return Err(crate::ErrorKind::InputError(format!(
            "Refusing to download from a private or loopback host: '{host}'"
        ))
        .into());
    }

    Ok(())
}

/// True for loopback, private, link-local and unspecified addresses, plus the
/// `localhost` hostname.
fn host_is_private(host: &url::Host<&str>) -> bool {
    match host {
        url::Host::Domain(domain) => domain.eq_ignore_ascii_case("localhost"),
        url::Host::Ipv4(ip) => {
            let octets = ip.octets();
            let carrier_grade_nat =
                octets[0] == 100 && (64..=127).contains(&octets[1]);

            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || carrier_grade_nat
        }
        url::Host::Ipv6(ip) => {
            let unique_local = (ip.segments()[0] & 0xfe00) == 0xfc00;
            let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
            let mapped_private = ip.to_ipv4_mapped().is_some_and(|mapped| {
                mapped.is_private()
                    || mapped.is_loopback()
                    || mapped.is_link_local()
                    || mapped.is_unspecified()
            });

            ip.is_loopback()
                || ip.is_unspecified()
                || unique_local
                || link_local
                || mapped_private
        }
    }
}

fn url_host_is_private(url: &Url) -> bool {
    url.host()
        .map(|host| host_is_private(&host))
        .unwrap_or(true)
}

/// Refuses to write through a symlink that resolves outside the instance.
async fn ensure_within_instance(
    instance_dir: &Path,
    target: &Path,
) -> crate::Result<()> {
    let root = fs::canonicalize(instance_dir)
        .await
        .unwrap_or_else(|_| instance_dir.to_path_buf());

    let Ok(relative) = target.strip_prefix(instance_dir) else {
        return Err(crate::ErrorKind::InputError(
            "Path escapes the instance directory".to_string(),
        )
        .into());
    };

    let mut current = instance_dir.to_path_buf();

    for component in relative.components() {
        current.push(component);

        if let Ok(meta) = fs::symlink_metadata(&current).await
            && meta.file_type().is_symlink()
        {
            let resolved =
                fs::canonicalize(&current).await.map_err(|error| {
                    crate::ErrorKind::FSError(format!(
                        "Failed to resolve {}: {error}",
                        current.display()
                    ))
                })?;

            if !resolved.starts_with(&root) {
                return Err(crate::ErrorKind::InputError(format!(
                    "Refusing to write through a symlink that escapes the instance: {}",
                    current.display()
                ))
                .into());
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::{CasStore, hash_bytes};
    use crate::manifest::{
        FewrinthManifest, MANIFEST_FORMAT_VERSION, SharedFolders,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::Semaphore;

    fn path(value: &str) -> SafeRelativeUtf8UnixPathBuf {
        SafeRelativeUtf8UnixPathBuf::try_from(value.to_string()).unwrap()
    }

    fn semaphore() -> FetchSemaphore {
        FetchSemaphore(Semaphore::new(4))
    }

    /// Serves `body` with `status` to every request.
    async fn spawn_mock(body: Vec<u8>, status: u16) -> std::net::SocketAddr {
        let listener =
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let body = body.clone();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 2048];
                    let _ = socket.read(&mut buffer).await;
                    let reason = if status == 200 { "OK" } else { "Error" };
                    let header = format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(header.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        addr
    }

    fn url_file(path_str: &str, url: String) -> ManifestFile {
        ManifestFile {
            path: path(path_str),
            sha512: None,
            sha1: None,
            file_size: 0,
            side: FileSide::Both,
            sources: vec![FileSource::Url { url }],
            cas: true,
            env: BTreeMap::new(),
        }
    }

    #[test]
    fn validates_urls() {
        assert!(validate_url("https://cdn.modrinth.com/data/x", false).is_ok());
        assert!(validate_url("http://example.com/x", false).is_err());
        assert!(validate_url("file:///etc/passwd", false).is_err());
        assert!(validate_url("https://127.0.0.1/x", false).is_err());
        assert!(validate_url("https://localhost/x", false).is_err());
        assert!(validate_url("https://[::1]/x", false).is_err());
        assert!(validate_url("http://127.0.0.1:1234/x", true).is_ok());
    }

    #[test]
    fn side_filtering() {
        let mut client = url_file("mods/a.jar", "https://example.com/a".into());
        client.side = FileSide::Client;
        assert!(side_allows(&client, FileSide::Both));
        assert!(side_allows(&client, FileSide::Client));
        assert!(!side_allows(&client, FileSide::Server));

        let mut server_only =
            url_file("mods/b.jar", "https://example.com/b".into());
        server_only.env =
            BTreeMap::from([(EnvType::Client, SideType::Unsupported)]);
        assert!(!side_allows(&server_only, FileSide::Client));
        assert!(side_allows(&server_only, FileSide::Server));
    }

    #[test]
    fn curseforge_page_url() {
        let mut file = url_file("mods/x.jar", "https://example.com/x".into());
        assert!(curseforge_url(&file).is_none());

        file.sources = vec![FileSource::Curseforge {
            project_id: 1234,
            file_id: 5678,
            url: None,
            filename: None,
        }];
        assert_eq!(
            curseforge_url(&file).as_deref(),
            Some("https://www.curseforge.com/projects/1234/files/5678")
        );
    }

    #[tokio::test]
    async fn fetches_url_source_into_cas() {
        let payload = b"mock mod bytes".to_vec();
        let addr = spawn_mock(payload.clone(), 200).await;

        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let semaphore = semaphore();

        let mut file =
            url_file("mods/mod.jar", format!("http://{addr}/mod.jar"));
        file.sha512 = Some(hash_bytes(&payload).as_str().to_string());
        file.file_size = payload.len() as u64;

        let ctx = FetchCtx {
            store: &store,
            semaphore: &semaphore,
            allow_http: true,
            timeout: Duration::from_secs(10),
            cancel: None,
        };

        match resolve_and_fetch(&file, &ctx).await.unwrap() {
            FetchOutcome::Stored { hash, source_index } => {
                assert_eq!(source_index, 0);
                assert_eq!(hash, hash_bytes(&payload));
                assert!(store.contains(&hash).await);
            }
            FetchOutcome::Blocked => panic!("expected the file to be stored"),
        }
    }

    #[tokio::test]
    async fn blocked_source_is_reported_not_failed() {
        let addr = spawn_mock(b"nope".to_vec(), 403).await;

        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let semaphore = semaphore();

        let mut file =
            url_file("mods/mod.jar", format!("http://{addr}/mod.jar"));
        file.sha512 = Some(hash_bytes(b"nope").as_str().to_string());

        let ctx = FetchCtx {
            store: &store,
            semaphore: &semaphore,
            allow_http: true,
            timeout: Duration::from_secs(10),
            cancel: None,
        };

        assert!(matches!(
            resolve_and_fetch(&file, &ctx).await.unwrap(),
            FetchOutcome::Blocked
        ));
    }

    #[tokio::test]
    async fn applies_manifest_into_instance() {
        let payload = b"hello mod".to_vec();
        let addr = spawn_mock(payload.clone(), 200).await;

        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let instance = tempfile::tempdir().unwrap();

        let mut file =
            url_file("mods/hello.jar", format!("http://{addr}/hello.jar"));
        file.sha512 = Some(hash_bytes(&payload).as_str().to_string());
        file.file_size = payload.len() as u64;

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file],
        };

        let semaphore = semaphore();
        let opts = ApplyOpts {
            allow_http: true,
            ..ApplyOpts::default()
        };

        let report = apply_manifest(
            &store,
            instance.path(),
            &manifest,
            &opts,
            &semaphore,
            None,
            |_| {},
        )
        .await
        .unwrap();

        assert_eq!(report.linked + report.copied, 1);
        assert_eq!(report.fetched, 1);
        assert!(report.failed.is_empty());

        let target = instance.path().join("mods").join("hello.jar");
        assert_eq!(fs::read(&target).await.unwrap(), payload);
        assert!(report.resolved_hashes.contains_key(&path("mods/hello.jar")));
    }

    #[tokio::test]
    async fn non_cas_file_written_once_and_not_overwritten() {
        let payload = b"user settings".to_vec();
        let addr = spawn_mock(payload.clone(), 200).await;

        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let instance = tempfile::tempdir().unwrap();

        let mut file =
            url_file("options.txt", format!("http://{addr}/options.txt"));
        file.sha512 = Some(hash_bytes(&payload).as_str().to_string());
        file.file_size = payload.len() as u64;
        file.cas = false;

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file],
        };

        let semaphore = semaphore();
        let opts = ApplyOpts {
            allow_http: true,
            ..ApplyOpts::default()
        };

        let report = apply_manifest(
            &store,
            instance.path(),
            &manifest,
            &opts,
            &semaphore,
            None,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(report.fetched, 1);

        let target = instance.path().join("options.txt");
        assert_eq!(fs::read(&target).await.unwrap(), payload);

        let report = apply_manifest(
            &store,
            instance.path(),
            &manifest,
            &opts,
            &semaphore,
            None,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(report.skipped, 1);
        assert_eq!(report.fetched, 0);
        assert_eq!(fs::read(&target).await.unwrap(), payload);
    }

    #[tokio::test]
    async fn skips_files_for_the_other_side() {
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let instance = tempfile::tempdir().unwrap();

        let mut file =
            url_file("mods/client-mod.jar", "https://example.com/x".into());
        file.sha512 = Some(hash_bytes(b"x").as_str().to_string());
        file.side = FileSide::Client;

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file],
        };

        let semaphore = semaphore();
        let opts = ApplyOpts {
            side: FileSide::Server,
            ..ApplyOpts::default()
        };

        let report = apply_manifest(
            &store,
            instance.path(),
            &manifest,
            &opts,
            &semaphore,
            None,
            |_| {},
        )
        .await
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert_eq!(report.fetched, 0);
    }

    #[tokio::test]
    async fn dry_run_writes_nothing() {
        let cas_root = tempfile::tempdir().unwrap();
        let store = CasStore::new(cas_root.path());
        let instance = tempfile::tempdir().unwrap();

        let mut file = url_file("mods/a.jar", "https://example.com/a".into());
        file.sha512 = Some(hash_bytes(b"a").as_str().to_string());

        let manifest = FewrinthManifest {
            format_version: MANIFEST_FORMAT_VERSION,
            name: None,
            game_version: None,
            loader: None,
            loader_version: None,
            shared: SharedFolders::default(),
            files: vec![file],
        };

        let semaphore = semaphore();
        let opts = ApplyOpts {
            dry_run: true,
            ..ApplyOpts::default()
        };

        let report = apply_manifest(
            &store,
            instance.path(),
            &manifest,
            &opts,
            &semaphore,
            None,
            |_| {},
        )
        .await
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert!(!instance.path().join("mods").join("a.jar").exists());
    }
}
