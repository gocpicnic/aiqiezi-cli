/*
  crates/aiqiezi-cli/src/cli_commands/mod.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

pub mod backend_ping;
pub mod change_password;
mod dispatch;
pub mod history;
pub mod import;
pub mod login;
mod media_render;
pub mod media_status;
pub mod reconnect;
pub mod server_info;
pub mod set_server;
mod shared;
pub mod start;
pub mod status;
pub mod stop;
pub mod vfs_count;
pub mod vfs_ls;
mod vfs_render;
pub mod vfs_stat;
pub mod vfs_tree;
pub mod whoami;

pub(crate) use dispatch::run;
pub(crate) use shared::{
    ensure_ok, local_request, print_response, read_secret_line, response_data,
};
