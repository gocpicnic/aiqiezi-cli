/*
  crates/aiqiezi-cli/src/local_control/commands/backend_ping.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::time::Duration;

use aiqiezi_client::backend;
use aiqiezi_proto::{error_codes, Response};
use serde_json::{json, Value};

use crate::daemon::AppState;

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    let timeout_secs = params
        .get("timeout")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .max(1);
    let server_id = *state.server_id.read().await;
    let Some(server_id) = server_id else {
        return Response::error(
            request_id,
            error_codes::AUTH_UNAVAILABLE,
            "server_id is not configured; restart with `aiqiezi start <endpoint-id>` or run `aiqiezi set-server <endpoint-id>`",
        );
    };

    match backend::ping(
        &state.endpoint,
        server_id,
        Duration::from_secs(timeout_secs),
    )
    .await
    {
        Ok(result) => Response::success(
            request_id,
            json!({
                "server_id": result.server_id.to_string(),
                "connect_ms": result.connect_ms,
                "latency_ms": result.latency_ms,
                "transport": result.transport,
            }),
        ),
        Err(error) => Response::error(
            request_id,
            error_codes::INTERNAL,
            format!("backend ping failed: {error:#}"),
        ),
    }
}
