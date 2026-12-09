/*
  crates/aiqiezi-client/src/import.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aiqiezi_proto::{
    ConflictPolicy, ImportAction, ImportKind, ImportParams, ImportResult, ALPN_JSON, COMMAND_IMPORT,
};
use anyhow::{bail, Context};
use iroh::{Endpoint, EndpointId};
use iroh_blobs::api::blobs::{AddPathOptions, BlobStatus};
use iroh_blobs::api::proto::ImportMode;
use iroh_blobs::store::fs::FsStore;
use iroh_blobs::{BlobFormat, Hash, HashAndFormat};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};
use walkdir::WalkDir;

use crate::backend;

const IMPORT_TAG_PREFIX: &str = "import/";
pub const IMPORT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ImportProgressEvent {
    Started {
        root: String,
        remote_root: String,
        check: bool,
    },
    EntryStarted {
        index: u64,
        kind: String,
        path: String,
    },
    EntryFinished {
        index: u64,
        kind: String,
        entry: Box<ImportEntry>,
    },
}

struct ImportProgress {
    sender: Option<UnboundedSender<ImportProgressEvent>>,
    index: u64,
}

impl ImportProgress {
    fn new(sender: Option<UnboundedSender<ImportProgressEvent>>) -> Self {
        Self { sender, index: 0 }
    }

    fn started(&self, root: &Path, remote_root: &str, check: bool) {
        self.send(ImportProgressEvent::Started {
            root: root.display().to_string(),
            remote_root: remote_root.to_string(),
            check,
        });
    }

    fn entry_started(&mut self, path: &str, kind: &str) -> u64 {
        self.index += 1;
        let index = self.index;
        self.send(ImportProgressEvent::EntryStarted {
            index,
            kind: kind.to_string(),
            path: path.to_string(),
        });
        index
    }

    fn entry_finished(&self, index: u64, kind: &str, entry: &ImportEntry) {
        self.send(ImportProgressEvent::EntryFinished {
            index,
            kind: kind.to_string(),
            entry: Box::new(entry.clone()),
        });
    }

    fn send(&self, event: ImportProgressEvent) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(event);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportEntry {
    pub path: String,
    /// Full local source path. Client-only; never sent to the server.
    #[serde(default)]
    pub local_path: String,
    /// `file`, `folder`, or `error`.
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ImportAction>,
    pub executed: bool,
    pub transferred: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vfs_node_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_content_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl ImportEntry {
    fn from_result(
        result: ImportResult,
        original_path: &str,
        local_path: &Path,
        kind: &str,
    ) -> Self {
        Self {
            path: result.path.clone(),
            local_path: local_path.display().to_string(),
            kind: kind.to_string(),
            action: Some(result.action),
            executed: result.executed,
            transferred: result.transferred,
            asset_id: result.asset_id,
            vfs_node_id: result.vfs_node_id,
            content_hash: result.content_hash,
            existing_content_hash: result.existing_content_hash,
            renamed_from: if result.path != original_path {
                Some(original_path.to_string())
            } else {
                None
            },
            size_bytes: result.size_bytes,
            message: result.message,
        }
    }

    fn error(
        path: impl Into<String>,
        local_path: &Path,
        kind: &str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            local_path: local_path.display().to_string(),
            kind: kind.to_string(),
            action: None,
            executed: false,
            transferred: false,
            asset_id: None,
            vfs_node_id: None,
            content_hash: None,
            existing_content_hash: None,
            renamed_from: None,
            size_bytes: None,
            message: Some(message.into()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportCounts {
    pub queued: usize,
    pub registered: usize,
    pub skipped: usize,
    pub folders_created: usize,
    pub conflicts: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSummary {
    pub root: String,
    pub check: bool,
    pub ok: bool,
    pub entries: Vec<ImportEntry>,
    pub counts: ImportCounts,
}

impl ImportSummary {
    fn new(root: String, check: bool) -> Self {
        Self {
            root,
            check,
            ok: true,
            entries: Vec::new(),
            counts: ImportCounts::default(),
        }
    }

    fn push(&mut self, entry: ImportEntry) {
        match entry.action {
            Some(ImportAction::Queued | ImportAction::Upload) => self.counts.queued += 1,
            Some(ImportAction::Register) => self.counts.registered += 1,
            Some(ImportAction::Skip) => self.counts.skipped += 1,
            Some(ImportAction::Create) => self.counts.folders_created += 1,
            Some(ImportAction::Conflict) => {
                self.counts.conflicts += 1;
                self.ok = false;
            }
            Some(ImportAction::ParentMissing) | None => {
                self.counts.errors += 1;
                self.ok = false;
            }
        }
        self.entries.push(entry);
    }
}

/// Import one local file or directory into the server.
///
/// Per-entry failures are recorded in the returned summary; an error is
/// returned only when the local path itself cannot be read or enumerated.
pub async fn import_path(
    endpoint: &Endpoint,
    server_id: EndpointId,
    store: &FsStore,
    local_path: &Path,
    remote_path: Option<&str>,
    check: bool,
    conflict_policy: ConflictPolicy,
) -> anyhow::Result<ImportSummary> {
    import_path_with_progress(
        endpoint,
        server_id,
        store,
        local_path,
        remote_path,
        check,
        conflict_policy,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn import_path_with_progress(
    endpoint: &Endpoint,
    server_id: EndpointId,
    store: &FsStore,
    local_path: &Path,
    remote_path: Option<&str>,
    check: bool,
    conflict_policy: ConflictPolicy,
    progress: Option<UnboundedSender<ImportProgressEvent>>,
) -> anyhow::Result<ImportSummary> {
    let absolute = std::fs::canonicalize(local_path)
        .with_context(|| format!("resolve local path {}", local_path.display()))?;
    let metadata = std::fs::metadata(&absolute)
        .with_context(|| format!("read metadata for {}", absolute.display()))?;
    let mut progress = ImportProgress::new(progress);

    info!(
        local = %absolute.display(),
        check,
        "import started"
    );

    if metadata.is_file() {
        let remote = file_remote_path(&absolute, remote_path)?;
        progress.started(&absolute, &remote, check);
        let mut summary = ImportSummary::new(remote.clone(), check);
        let index = progress.entry_started(&remote, "file");
        let entry = import_file(
            endpoint,
            server_id,
            store,
            &absolute,
            &remote,
            check,
            conflict_policy,
        )
        .await;
        progress.entry_finished(index, "file", &entry);
        summary.push(entry);
        log_summary(&summary);
        Ok(summary)
    } else if metadata.is_dir() {
        import_directory(
            endpoint,
            server_id,
            store,
            &absolute,
            remote_path,
            check,
            conflict_policy,
            &mut progress,
        )
        .await
    } else {
        bail!("{} is neither a file nor a directory", absolute.display());
    }
}

#[allow(clippy::too_many_arguments)]
async fn import_directory(
    endpoint: &Endpoint,
    server_id: EndpointId,
    store: &FsStore,
    directory: &Path,
    remote_path: Option<&str>,
    check: bool,
    conflict_policy: ConflictPolicy,
    progress: &mut ImportProgress,
) -> anyhow::Result<ImportSummary> {
    let root = directory_remote_root(directory, remote_path)?;
    info!(
        local = %directory.display(),
        remote = %root,
        check,
        "import directory started"
    );
    progress.started(directory, &root, check);
    let mut summary = ImportSummary::new(root.clone(), check);

    let root_index = progress.entry_started(&root, "folder");
    let root_entry = import_folder(
        endpoint,
        server_id,
        directory,
        &root,
        check,
        conflict_policy,
    )
    .await;
    progress.entry_finished(root_index, "folder", &root_entry);
    let root_ok = matches!(
        root_entry.action,
        Some(ImportAction::Create | ImportAction::Skip)
    );
    summary.push(root_entry);
    if !root_ok {
        log_summary(&summary);
        return Ok(summary);
    }

    let mut failed_dirs: HashSet<PathBuf> = HashSet::new();
    for entry in WalkDir::new(directory).min_depth(1).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                let local_path = error.path().unwrap_or(directory);
                let path = local_path.display().to_string();
                let index = progress.entry_started(&path, "error");
                let entry = ImportEntry::error(
                    path,
                    local_path,
                    "error",
                    format!("walk directory: {error}"),
                );
                progress.entry_finished(index, "error", &entry);
                log_entry(&entry, "error");
                summary.push(entry);
                continue;
            }
        };

        if entry
            .path()
            .ancestors()
            .any(|ancestor| failed_dirs.contains(ancestor))
        {
            continue;
        }

        let remote = match relative_remote_path(&root, directory, entry.path()) {
            Ok(remote) => remote,
            Err(error) => {
                let local_path = entry.path();
                let path = local_path.display().to_string();
                let index = progress.entry_started(&path, "error");
                let entry = ImportEntry::error(path, local_path, "error", format!("{error:#}"));
                progress.entry_finished(index, "error", &entry);
                log_entry(&entry, "error");
                summary.push(entry);
                continue;
            }
        };

        let file_type = entry.file_type();
        if file_type.is_dir() {
            let index = progress.entry_started(&remote, "folder");
            let result = import_folder(
                endpoint,
                server_id,
                entry.path(),
                &remote,
                check,
                conflict_policy,
            )
            .await;
            progress.entry_finished(index, "folder", &result);
            if matches!(
                result.action,
                Some(ImportAction::Conflict | ImportAction::ParentMissing)
            ) {
                failed_dirs.insert(entry.path().to_path_buf());
            }
            summary.push(result);
        } else if file_type.is_file() {
            let index = progress.entry_started(&remote, "file");
            let result = import_file(
                endpoint,
                server_id,
                store,
                entry.path(),
                &remote,
                check,
                conflict_policy,
            )
            .await;
            progress.entry_finished(index, "file", &result);
            summary.push(result);
        } else {
            let index = progress.entry_started(&remote, "error");
            let entry = ImportEntry::error(
                remote,
                entry.path(),
                "error",
                "unsupported file type (symlinks are not followed)",
            );
            progress.entry_finished(index, "error", &entry);
            log_entry(&entry, "error");
            summary.push(entry);
        }
    }

    log_summary(&summary);
    Ok(summary)
}

async fn import_file(
    endpoint: &Endpoint,
    server_id: EndpointId,
    store: &FsStore,
    local_path: &Path,
    remote_path: &str,
    check: bool,
    conflict_policy: ConflictPolicy,
) -> ImportEntry {
    let entry = match import_file_inner(
        endpoint,
        server_id,
        store,
        local_path,
        remote_path,
        check,
        conflict_policy,
    )
    .await
    {
        Ok(result) => ImportEntry::from_result(result, remote_path, local_path, "file"),
        Err(error) => ImportEntry::error(remote_path, local_path, "error", format!("{error:#}")),
    };
    log_entry(&entry, "file");
    entry
}

async fn import_file_inner(
    endpoint: &Endpoint,
    server_id: EndpointId,
    store: &FsStore,
    local_path: &Path,
    remote_path: &str,
    check: bool,
    conflict_policy: ConflictPolicy,
) -> anyhow::Result<ImportResult> {
    info!(
        path = %local_path.display(),
        remote = %remote_path,
        check,
        "import file hashing started"
    );
    let tag = store
        .blobs()
        .add_path_with_opts(AddPathOptions {
            path: local_path.to_path_buf(),
            format: BlobFormat::Raw,
            mode: ImportMode::TryReference,
        })
        .await
        .with_context(|| format!("import local file {}", local_path.display()))?;
    let hash = tag.hash;

    let size = match store
        .blobs()
        .status(hash)
        .await
        .context("check imported blob status")?
    {
        BlobStatus::Complete { size } => size,
        _ => bail!("imported blob is incomplete"),
    };
    info!(
        path = %local_path.display(),
        remote = %remote_path,
        hash = %hash,
        size_bytes = size,
        "import file hashed"
    );

    // Protect the blob before submitting the import. The server downloads from
    // this client in the background, so the blob must survive until the server
    // reports that it no longer needs the file.
    if !check {
        protect_import_tag(store, hash).await?;
    }

    let metadata = std::fs::metadata(local_path).ok();
    let source_created_at_ms = metadata
        .as_ref()
        .and_then(|metadata| metadata.created().ok())
        .and_then(system_time_ms);
    let source_modified_at_ms = metadata
        .as_ref()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(system_time_ms);
    let mime_type = mime_guess::from_path(local_path)
        .first_raw()
        .map(ToOwned::to_owned);

    let params = ImportParams {
        kind: ImportKind::File,
        path: remote_path.to_string(),
        content_hash: Some(hash.to_hex()),
        size_bytes: Some(size),
        mime_type,
        source_created_at_ms,
        source_modified_at_ms,
        captured_at_ms: None,
        captured_at_source: None,
        captured_at_offset_minutes: None,
        check_only: check,
        conflict_policy,
    };

    let result = request_import(endpoint, server_id, params).await;
    let result = result.map(|mut result| {
        if result.content_hash.is_none() {
            result.content_hash = Some(hash.to_hex());
        }
        if result.size_bytes.is_none() {
            result.size_bytes = Some(size);
        }
        result
    });
    if let Ok(result) = &result {
        release_import_tag_if_unused(store, hash, result.action).await;
    }
    drop(tag);
    result
}

async fn protect_import_tag(store: &FsStore, hash: Hash) -> anyhow::Result<()> {
    store
        .tags()
        .set(import_tag(hash), HashAndFormat::raw(hash))
        .await
        .with_context(|| format!("protect imported blob {hash}"))?;
    Ok(())
}

async fn release_import_tag_if_unused(store: &FsStore, hash: Hash, action: ImportAction) {
    let release = matches!(action, ImportAction::Skip | ImportAction::Register);
    if !release {
        return;
    }
    if let Err(error) = store.tags().delete(import_tag(hash)).await {
        warn!(%hash, "release import tag failed: {error}");
    }
}

fn import_tag(hash: Hash) -> String {
    format!("{IMPORT_TAG_PREFIX}{hash}")
}

async fn import_folder(
    endpoint: &Endpoint,
    server_id: EndpointId,
    local_path: &Path,
    remote_path: &str,
    check: bool,
    conflict_policy: ConflictPolicy,
) -> ImportEntry {
    let params = ImportParams {
        kind: ImportKind::Folder,
        path: remote_path.to_string(),
        content_hash: None,
        size_bytes: None,
        mime_type: None,
        source_created_at_ms: None,
        source_modified_at_ms: None,
        captured_at_ms: None,
        captured_at_source: None,
        captured_at_offset_minutes: None,
        check_only: check,
        conflict_policy,
    };

    let entry = match request_import(endpoint, server_id, params).await {
        Ok(result) => ImportEntry::from_result(result, remote_path, local_path, "folder"),
        Err(error) => ImportEntry::error(remote_path, local_path, "error", format!("{error:#}")),
    };
    log_entry(&entry, "folder");
    entry
}

fn log_entry(entry: &ImportEntry, kind: &str) {
    let action = action_name(entry.action);
    let detail = entry.message.as_deref().unwrap_or("");
    match entry.action {
        Some(ImportAction::Conflict | ImportAction::ParentMissing) | None => {
            warn!(
                kind,
                path = %entry.path,
                hash = ?entry.content_hash,
                existing_hash = ?entry.existing_content_hash,
                renamed_from = ?entry.renamed_from,
                action,
                size_bytes = ?entry.size_bytes,
                detail,
                "import entry"
            );
        }
        _ => {
            info!(
                kind,
                path = %entry.path,
                hash = ?entry.content_hash,
                existing_hash = ?entry.existing_content_hash,
                renamed_from = ?entry.renamed_from,
                action,
                size_bytes = ?entry.size_bytes,
                detail,
                "import entry"
            );
        }
    }
}

fn action_name(action: Option<ImportAction>) -> &'static str {
    match action {
        Some(ImportAction::Skip) => "skip",
        Some(ImportAction::Register) => "register",
        Some(ImportAction::Upload) => "upload",
        Some(ImportAction::Queued) => "queued",
        Some(ImportAction::Create) => "create",
        Some(ImportAction::Conflict) => "conflict",
        Some(ImportAction::ParentMissing) => "parent_missing",
        None => "error",
    }
}

fn log_summary(summary: &ImportSummary) {
    info!(
        root = %summary.root,
        check = summary.check,
        queued = summary.counts.queued,
        registered = summary.counts.registered,
        skipped = summary.counts.skipped,
        folders_created = summary.counts.folders_created,
        conflicts = summary.counts.conflicts,
        errors = summary.counts.errors,
        ok = summary.ok,
        "import finished"
    );
}

async fn request_import(
    endpoint: &Endpoint,
    server_id: EndpointId,
    params: ImportParams,
) -> anyhow::Result<ImportResult> {
    let response = backend::request_with_timeout(
        endpoint,
        server_id,
        ALPN_JSON,
        COMMAND_IMPORT,
        serde_json::to_value(params).context("encode import request")?,
        IMPORT_TIMEOUT,
    )
    .await
    .context("send import request")?;

    if !response.ok {
        let error = response
            .error
            .map(|error| format!("{}: {}", error.code, error.message))
            .unwrap_or_else(|| "unknown backend error".to_string());
        bail!("{error}");
    }

    serde_json::from_value(response.data.context("import response has no data")?)
        .context("parse import response")
}

fn file_remote_path(local_path: &Path, remote_path: Option<&str>) -> anyhow::Result<String> {
    let name = local_path
        .file_name()
        .and_then(|name| name.to_str())
        .context("local file name is not valid UTF-8")?;

    match remote_path {
        Some(path) => {
            if !path.starts_with('/') {
                bail!("--remote-path must start with /");
            }
            let trimmed = path.trim_end_matches('/');
            if trimmed.is_empty() {
                Ok(format!("/{name}"))
            } else if path.ends_with('/') {
                Ok(format!("{trimmed}/{name}"))
            } else {
                Ok(trimmed.to_string())
            }
        }
        None => Ok(format!("/{name}")),
    }
}

fn directory_remote_root(directory: &Path, remote_path: Option<&str>) -> anyhow::Result<String> {
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .context("local directory name is not valid UTF-8")?;

    match remote_path {
        Some(path) => {
            if !path.starts_with('/') {
                bail!("--remote-path must start with /");
            }
            let trimmed = path.trim_end_matches('/');
            if trimmed.is_empty() {
                bail!("--remote-path cannot be the VFS root");
            }
            Ok(trimmed.to_string())
        }
        None => Ok(format!("/{name}")),
    }
}

fn relative_remote_path(root: &str, local_root: &Path, path: &Path) -> anyhow::Result<String> {
    let relative = path
        .strip_prefix(local_root)
        .with_context(|| format!("strip {} from {}", local_root.display(), path.display()))?;
    let relative = relative
        .to_str()
        .context("local path is not valid UTF-8")?
        .replace('\\', "/");
    if relative.is_empty() {
        Ok(root.to_string())
    } else {
        Ok(format!("{root}/{relative}"))
    }
}

fn system_time_ms(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
}

#[cfg(test)]
mod tests {
    use super::{
        directory_remote_root, file_remote_path, import_tag, protect_import_tag,
        relative_remote_path, release_import_tag_if_unused,
    };
    use aiqiezi_proto::ImportAction;
    use iroh_blobs::store::fs::FsStore;
    use std::path::Path;

    #[tokio::test]
    async fn import_tag_keeps_queued_blobs_and_releases_finished_ones() {
        let dir = tempfile::tempdir().unwrap();
        let store = FsStore::load(dir.path()).await.unwrap();
        let temp = store.blobs().add_slice(b"hello").await.unwrap();
        let hash = temp.hash;

        protect_import_tag(&store, hash).await.unwrap();
        assert!(store.tags().get(import_tag(hash)).await.unwrap().is_some());

        release_import_tag_if_unused(&store, hash, ImportAction::Queued).await;
        assert!(store.tags().get(import_tag(hash)).await.unwrap().is_some());

        release_import_tag_if_unused(&store, hash, ImportAction::Conflict).await;
        assert!(store.tags().get(import_tag(hash)).await.unwrap().is_some());

        release_import_tag_if_unused(&store, hash, ImportAction::Skip).await;
        assert!(store.tags().get(import_tag(hash)).await.unwrap().is_none());

        protect_import_tag(&store, hash).await.unwrap();
        release_import_tag_if_unused(&store, hash, ImportAction::Register).await;
        assert!(store.tags().get(import_tag(hash)).await.unwrap().is_none());
    }

    #[test]
    fn file_path_defaults_to_root() {
        assert_eq!(
            file_remote_path(Path::new("/tmp/photo.jpg"), None).unwrap(),
            "/photo.jpg"
        );
    }

    #[test]
    fn file_path_can_override_name() {
        assert_eq!(
            file_remote_path(Path::new("/tmp/photo.jpg"), Some("/photos/renamed.jpg")).unwrap(),
            "/photos/renamed.jpg"
        );
    }

    #[test]
    fn file_path_appends_to_trailing_slash() {
        assert_eq!(
            file_remote_path(Path::new("/tmp/photo.jpg"), Some("/photos/")).unwrap(),
            "/photos/photo.jpg"
        );
    }

    #[test]
    fn directory_root_defaults_and_overrides() {
        assert_eq!(
            directory_remote_root(Path::new("/tmp/2024"), None).unwrap(),
            "/2024"
        );
        assert_eq!(
            directory_remote_root(Path::new("/tmp/2024"), Some("/photos/2024/")).unwrap(),
            "/photos/2024"
        );
        assert!(directory_remote_root(Path::new("/tmp/2024"), Some("/")).is_err());
    }

    #[test]
    fn relative_paths_use_forward_slashes() {
        let root = Path::new("/tmp/2024");
        assert_eq!(
            relative_remote_path("/2024", root, Path::new("/tmp/2024/trip/photo.jpg")).unwrap(),
            "/2024/trip/photo.jpg"
        );
    }
}
