/*
  crates/aiqiezi-cli/src/local_control/commands/change_password.rs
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
    let old_password = params
        .get("old_password")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let new_password = params
        .get("new_password")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if old_password.is_empty() || new_password.is_empty() {
        return Response::error(
            request_id,
            error_codes::INVALID_REQUEST,
            "change-password requires old_password and new_password",
        );
    }

    backend_request(
        state,
        request_id,
        ALPN_AUTH,
        "change-password",
        json!({
            "old_password": old_password,
            "new_password": new_password,
        }),
        false,
    )
    .await
}
