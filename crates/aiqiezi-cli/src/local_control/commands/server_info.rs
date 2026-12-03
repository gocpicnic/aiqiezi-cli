/*
  crates/aiqiezi-cli/src/local_control/commands/server_info.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::{Response, ALPN_JSON};
use serde_json::json;

use crate::daemon::backend::backend_request;
use crate::daemon::AppState;

pub(super) async fn handle(state: &AppState, request_id: Option<String>) -> Response {
    backend_request(state, request_id, ALPN_JSON, "server-info", json!({}), true).await
}
