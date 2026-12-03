/*
  crates/aiqiezi-cli/src/local_control/commands/shutdown.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::Response;
use serde_json::json;

use crate::daemon::AppState;

pub(super) fn handle(state: &AppState, request_id: Option<String>) -> Response {
    state.shutdown.trigger();
    Response::success(request_id, json!({"message": "shutting down"}))
}
