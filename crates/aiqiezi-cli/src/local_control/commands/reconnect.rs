/*
  crates/aiqiezi-cli/src/local_control/commands/reconnect.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::Response;
use serde_json::json;

use crate::daemon::AppState;

pub(super) async fn handle(state: &AppState, request_id: Option<String>) -> Response {
    state.endpoint.network_change().await;
    Response::success(request_id, json!({"message": "network state refreshed"}))
}
