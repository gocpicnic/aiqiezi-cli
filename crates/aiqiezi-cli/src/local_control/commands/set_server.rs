/*
  crates/aiqiezi-cli/src/local_control/commands/set_server.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::EndpointId;
use aiqiezi_proto::{error_codes, Response};
use serde_json::{json, Value};

use crate::daemon::AppState;

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    let Some(value) = params.get("endpoint_id").and_then(Value::as_str) else {
        return Response::error(
            request_id,
            error_codes::INVALID_REQUEST,
            "set-server requires endpoint_id",
        );
    };
    let endpoint_id = match value.parse::<EndpointId>() {
        Ok(endpoint_id) => endpoint_id,
        Err(error) => {
            return Response::error(
                request_id,
                error_codes::INVALID_REQUEST,
                format!("invalid EndpointId: {error}"),
            );
        }
    };

    if let Err(error) = state.config.save_server_id(endpoint_id) {
        return Response::error(
            request_id,
            error_codes::INTERNAL,
            format!("failed to save server_id: {error:#}"),
        );
    }
    *state.server_id.write().await = Some(endpoint_id);

    Response::success(request_id, json!({"server_id": endpoint_id.to_string()}))
}
