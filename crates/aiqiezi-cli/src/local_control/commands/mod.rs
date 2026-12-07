/*
  crates/aiqiezi-cli/src/local_control/commands/mod.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

mod backend_ping;
mod change_password;
mod dispatch;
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

pub(crate) use dispatch::{execute, import_stream};
