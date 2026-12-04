/*
  crates/aiqiezi-cli/src/local_control/commands/mod.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_proto::{error_codes, Request, Response};
use tokio::io::AsyncWrite;

use crate::daemon::AppState;

mod backend_ping;
mod change_password;
mod import;
mod login;
mod media_status;
mod reconnect;
mod server_info;
mod set_server;
mod shutdown;
mod status;
mod vfs_count;
mod vfs_ls;
mod vfs_stat;
mod vfs_tree;

pub(super) async fn import_stream<W>(
    state: &AppState,
    request: Request,
    writer: &mut W,
) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
{
    import::handle_stream(state, request, writer).await
}

pub(crate) async fn execute(state: &AppState, request: Request) -> Response {
    let request_id = request.request_id;
    match request.command.as_str() {
        "status" => status::handle(state, request_id).await,
        "set-server" => set_server::handle(state, request_id, &request.params).await,
        "shutdown" => shutdown::handle(state, request_id),
        "login" => login::handle(state, request_id, &request.params).await,
        "change-password" => change_password::handle(state, request_id, &request.params).await,
        "server-info" => server_info::handle(state, request_id).await,
        "backendping" => backend_ping::handle(state, request_id, &request.params).await,
        "reconnect" => reconnect::handle(state, request_id).await,
        "import" => import::handle(state, request_id, &request.params).await,
        "media-status" => media_status::handle(state, request_id, &request.params).await,
        "vfs-ls" => vfs_ls::handle(state, request_id, &request.params).await,
        "vfs-tree" => vfs_tree::handle(state, request_id, &request.params).await,
        "vfs-stat" => vfs_stat::handle(state, request_id, &request.params).await,
        "vfs-count" => vfs_count::handle(state, request_id, &request.params).await,
        _ => Response::error(
            request_id,
            error_codes::UNKNOWN_COMMAND,
            format!("unknown local command: {}", request.command),
        ),
    }
}
