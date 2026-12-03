/*
  crates/aiqiezi-cli/src/daemon/backend.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::backend;
use aiqiezi_proto::{error_codes, Response};
use serde_json::Value;

use crate::daemon::AppState;

pub(crate) async fn backend_request(
    state: &AppState,
    request_id: Option<String>,
    alpn: &[u8],
    command: &str,
    params: Value,
    retry_on_timeout: bool,
) -> Response {
    let server_id = *state.server_id.read().await;
    let Some(server_id) = server_id else {
        return Response::error(
            request_id,
            error_codes::AUTH_UNAVAILABLE,
            "server_id is not configured; restart with `aiqiezi start <endpoint-id>` or run `aiqiezi set-server <endpoint-id>`",
        );
    };

    let result = if retry_on_timeout {
        backend::request_with_network_retry(&state.endpoint, server_id, alpn, command, params).await
    } else {
        backend::request(&state.endpoint, server_id, alpn, command, params).await
    };

    match result {
        Ok(mut response) => {
            response.request_id = request_id;
            response
        }
        Err(error) => Response::error(
            request_id,
            error_codes::INTERNAL,
            format!("backend request failed: {error:#}"),
        ),
    }
}
