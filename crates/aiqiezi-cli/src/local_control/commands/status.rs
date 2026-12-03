/*
  crates/aiqiezi-cli/src/local_control/commands/status.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::Response;
use serde_json::json;

use crate::daemon::AppState;

pub(super) async fn handle(state: &AppState, request_id: Option<String>) -> Response {
    let server_id = *state.server_id.read().await;
    Response::success(
        request_id,
        json!({
            "client_id": state.client_id.to_string(),
            "server_id": server_id.map(|endpoint_id| endpoint_id.to_string()),
            "uptime_secs": state.started.elapsed().as_secs(),
            "version": crate::version::VERSION,
            "build_date": crate::version::BUILD_DATE,
            "socket": state.config.socket_path.display().to_string(),
        }),
    )
}
