/*
  crates/aiqiezi-cli/src/local_control/commands/import.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::path::Path;

use aiqiezi_client::import::{self, ImportEntry, ImportProgressEvent};
use aiqiezi_client::local::LocalStreamMessage;
use aiqiezi_proto::{error_codes, ConflictPolicy, ImportAction, Request, Response};
use serde_json::Value;
use tokio::io::{AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tracing::warn;

use crate::daemon::AppState;
use crate::history::{HistoryStore, NewHistoryEntry};

struct ImportRequest {
    path: String,
    remote_path: Option<String>,
    check: bool,
    conflict_policy: ConflictPolicy,
}

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    let request = match parse_request(request_id.clone(), params) {
        Ok(request) => request,
        Err(response) => return response,
    };
    let Some(server_id) = server_id(state, request_id.clone()).await else {
        return server_id_error(request_id);
    };
    let history = open_history(state);

    match import::import_path(
        &state.endpoint,
        server_id,
        &state.blobs,
        Path::new(&request.path),
        request.remote_path.as_deref(),
        request.check,
        request.conflict_policy,
    )
    .await
    {
        Ok(summary) => {
            if let Some(history) = &history {
                record_entries(
                    history,
                    server_id,
                    state.client_id,
                    &request,
                    &summary.entries,
                );
            }
            summary_response(request_id, summary)
        }
        Err(error) => import_error(request_id, error),
    }
}

pub(super) async fn handle_stream<W>(
    state: &AppState,
    request: Request,
    writer: &mut W,
) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
{
    let request_id = request.request_id;
    let request = match parse_request(request_id.clone(), &request.params) {
        Ok(request) => request,
        Err(response) => {
            write_stream_message(writer, LocalStreamMessage::Result { response }).await?;
            return Ok(());
        }
    };
    let Some(server_id) = server_id(state, request_id.clone()).await else {
        write_stream_message(
            writer,
            LocalStreamMessage::Result {
                response: server_id_error(request_id),
            },
        )
        .await?;
        return Ok(());
    };
    let history = open_history(state);

    let (progress_tx, mut progress_rx) = mpsc::unbounded_channel();
    let endpoint = state.endpoint.clone();
    let server_id_value = server_id;
    let blobs = state.blobs.clone();
    let path = Path::new(&request.path).to_path_buf();
    let remote_path = request.remote_path.clone();
    let check = request.check;
    let conflict_policy = request.conflict_policy;
    let mut task = tokio::spawn(async move {
        import::import_path_with_progress(
            &endpoint,
            server_id_value,
            &blobs,
            &path,
            remote_path.as_deref(),
            check,
            conflict_policy,
            Some(progress_tx),
        )
        .await
    });

    loop {
        tokio::select! {
            Some(event) = progress_rx.recv() => {
                if let ImportProgressEvent::EntryFinished { entry, .. } = &event {
                    if let Some(history) = &history {
                        record_entry(history, server_id, state.client_id, &request, entry);
                    }
                }
                if let Err(error) = write_stream_progress(writer, event).await {
                    task.abort();
                    return Err(error);
                }
            }
            result = &mut task => {
                while let Ok(event) = progress_rx.try_recv() {
                    write_stream_progress(writer, event).await?;
                }
                let response = match result {
                    Ok(Ok(summary)) => summary_response(request_id, summary),
                    Ok(Err(error)) => import_error(request_id, error),
                    Err(error) => Response::error(
                        request_id,
                        error_codes::INTERNAL,
                        format!("import task failed: {error}"),
                    ),
                };
                write_stream_message(writer, LocalStreamMessage::Result { response }).await?;
                return Ok(());
            }
        }
    }
}

fn parse_request(request_id: Option<String>, params: &Value) -> Result<ImportRequest, Response> {
    let path = match params.get("path").and_then(Value::as_str) {
        Some(path) if !path.is_empty() => path.to_string(),
        _ => {
            return Err(Response::error(
                request_id,
                error_codes::INVALID_REQUEST,
                "import requires a non-empty path",
            ));
        }
    };
    let remote_path = params
        .get("remote_path")
        .and_then(Value::as_str)
        .map(str::to_string);
    let check = params
        .get("check")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let conflict_policy = match params.get("conflict_policy").and_then(Value::as_str) {
        Some("skip") => ConflictPolicy::Skip,
        Some("rename") => ConflictPolicy::Rename,
        Some("error") | None => ConflictPolicy::Error,
        Some(other) => {
            return Err(Response::error(
                request_id,
                error_codes::INVALID_REQUEST,
                format!("unknown conflict policy: {other}"),
            ));
        }
    };

    Ok(ImportRequest {
        path,
        remote_path,
        check,
        conflict_policy,
    })
}

async fn server_id(state: &AppState, _request_id: Option<String>) -> Option<iroh::EndpointId> {
    *state.server_id.read().await
}

fn server_id_error(request_id: Option<String>) -> Response {
    Response::error(
        request_id,
        error_codes::AUTH_UNAVAILABLE,
        "server_id is not configured; restart with `aiqiezi start <endpoint-id>` or run `aiqiezi set-server <endpoint-id>`",
    )
}

fn summary_response(request_id: Option<String>, summary: import::ImportSummary) -> Response {
    match serde_json::to_value(summary) {
        Ok(data) => Response::success(request_id, data),
        Err(error) => Response::error(
            request_id,
            error_codes::INTERNAL,
            format!("encode import summary: {error}"),
        ),
    }
}

fn import_error(request_id: Option<String>, error: anyhow::Error) -> Response {
    Response::error(
        request_id,
        error_codes::INTERNAL,
        format!("import failed: {error:#}"),
    )
}

fn open_history(state: &AppState) -> Option<HistoryStore> {
    match HistoryStore::open(&state.config.data_dir) {
        Ok(store) => Some(store),
        Err(error) => {
            warn!(error = %error, "open upload history failed");
            None
        }
    }
}

fn record_entries(
    history: &HistoryStore,
    server_id: iroh::EndpointId,
    client_id: iroh::EndpointId,
    request: &ImportRequest,
    entries: &[ImportEntry],
) {
    for entry in entries {
        record_entry(history, server_id, client_id, request, entry);
    }
}

fn record_entry(
    history: &HistoryStore,
    server_id: iroh::EndpointId,
    client_id: iroh::EndpointId,
    request: &ImportRequest,
    entry: &ImportEntry,
) {
    let record = NewHistoryEntry {
        server_id: server_id.to_string(),
        client_id: client_id.to_string(),
        local_path: entry.local_path.clone(),
        remote_path: entry.path.clone(),
        kind: entry.kind.clone(),
        content_hash: entry.content_hash.clone(),
        size_bytes: entry.size_bytes,
        action: entry.action.map(action_name).map(str::to_string),
        executed: entry.executed,
        transferred: entry.transferred,
        check_only: request.check,
        conflict_policy: conflict_policy_name(request.conflict_policy).to_string(),
        asset_id: entry.asset_id.clone(),
        vfs_node_id: entry.vfs_node_id.clone(),
        existing_content_hash: entry.existing_content_hash.clone(),
        message: entry.message.clone(),
    };
    if let Err(error) = history.record(&record) {
        warn!(
            error = %error,
            local_path = %entry.local_path,
            "record upload history failed"
        );
    }
}

fn action_name(action: ImportAction) -> &'static str {
    match action {
        ImportAction::Skip => "skip",
        ImportAction::Register => "register",
        ImportAction::Upload => "upload",
        ImportAction::Queued => "queued",
        ImportAction::Create => "create",
        ImportAction::Conflict => "conflict",
        ImportAction::ParentMissing => "parent_missing",
    }
}

fn conflict_policy_name(policy: ConflictPolicy) -> &'static str {
    match policy {
        ConflictPolicy::Error => "error",
        ConflictPolicy::Skip => "skip",
        ConflictPolicy::Rename => "rename",
    }
}

async fn write_stream_progress<W>(writer: &mut W, event: ImportProgressEvent) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
{
    write_stream_message(writer, LocalStreamMessage::Progress { event }).await
}

async fn write_stream_message<W>(writer: &mut W, message: LocalStreamMessage) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
{
    let mut encoded = serde_json::to_vec(&message)?;
    encoded.push(b'\n');
    writer.write_all(&encoded).await?;
    writer.flush().await?;
    Ok(())
}
