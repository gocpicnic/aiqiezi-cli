/*
  crates/aiqiezi-cli/src/local_control/commands/login.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::{error_codes, Response, ALPN_AUTH};
use serde_json::{json, Value};

use crate::daemon::backend::backend_request;
use crate::daemon::AppState;

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    let Some(password) = params.get("password").and_then(Value::as_str) else {
        return Response::error(
            request_id,
            error_codes::INVALID_REQUEST,
            "login requires password",
        );
    };

    backend_request(
        state,
        request_id,
        ALPN_AUTH,
        "login",
        json!({"password": password}),
        true,
    )
    .await
}
