/*
  crates/aiqiezi-cli/src/local_control/commands/media_status.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::{Response, ALPN_JSON, COMMAND_SERVER_CHECK};
use serde_json::Value;

use crate::daemon::backend::backend_request;
use crate::daemon::AppState;

pub(super) async fn handle(
    state: &AppState,
    request_id: Option<String>,
    params: &Value,
) -> Response {
    backend_request(
        state,
        request_id,
        ALPN_JSON,
        COMMAND_SERVER_CHECK,
        params.clone(),
        true,
    )
    .await
}
