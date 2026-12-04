/*
  crates/aiqiezi-cli/src/local_control/commands/import.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::path::Path;

use aiqiezi_client::import;
use aiqiezi_proto::{error_codes, ConflictPolicy, Response};
use serde_json::Value;

use crate::daemon::AppState;

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    let path = match params.get("path").and_then(Value::as_str) {
        Some(path) if !path.is_empty() => path,
        _ => {
            return Response::error(
                request_id,
                error_codes::INVALID_REQUEST,
                "import requires a non-empty path",
            );
        }
    };
    let remote_path = params.get("remote_path").and_then(Value::as_str);
    let check = params
        .get("check")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let conflict_policy = match params.get("conflict_policy").and_then(Value::as_str) {
        Some("skip") => ConflictPolicy::Skip,
        Some("rename") => ConflictPolicy::Rename,
        Some("error") | None => ConflictPolicy::Error,
        Some(other) => {
            return Response::error(
                request_id,
                error_codes::INVALID_REQUEST,
                format!("unknown conflict policy: {other}"),
            );
        }
    };

    let server_id = *state.server_id.read().await;
    let Some(server_id) = server_id else {
        return Response::error(
            request_id,
            error_codes::AUTH_UNAVAILABLE,
            "server_id is not configured; restart with `aiqiezi start <endpoint-id>` or run `aiqiezi set-server <endpoint-id>`",
        );
    };

    match import::import_path(
        &state.endpoint,
        server_id,
        &state.blobs,
        Path::new(path),
        remote_path,
        check,
        conflict_policy,
    )
    .await
    {
        Ok(summary) => match serde_json::to_value(summary) {
            Ok(data) => Response::success(request_id, data),
            Err(error) => Response::error(
                request_id,
                error_codes::INTERNAL,
                format!("encode import summary: {error}"),
            ),
        },
        Err(error) => Response::error(
            request_id,
            error_codes::INTERNAL,
            format!("import failed: {error:#}"),
        ),
    }
}
