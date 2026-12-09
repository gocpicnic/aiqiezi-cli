/*
  crates/aiqiezi-cli/src/cli_commands/dispatch.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use super::{
    backend_ping, change_password, history, import, login, media_status, reconnect, server_info,
    set_server, start, status, stop, vfs_count, vfs_ls, vfs_stat, vfs_tree, whoami,
};
use crate::cli::Command;
use aiqiezi_client::ClientConfig;

pub(crate) async fn run(command: Command, config: ClientConfig, json: bool) -> anyhow::Result<()> {
    match command {
        Command::Start { endpoint_id } => start::run(config, endpoint_id).await,
        Command::Stop => stop::run(&config).await,
        Command::Status => status::run(&config).await,
        Command::Reconnect => reconnect::run(&config).await,
        Command::Whoami => whoami::run(&config, json),
        Command::SetServer { endpoint_id } => set_server::run(&config, &endpoint_id, json).await,
        Command::Login { password_stdin } => login::run(&config, password_stdin).await,
        Command::ChangePassword { password_stdin } => {
            change_password::run(&config, password_stdin).await
        }
        Command::ServerInfo => server_info::run(&config).await,
        Command::BackendPing {
            timeout,
            count,
            interval,
        } => backend_ping::run(&config, timeout, count, interval, json).await,
        Command::Import {
            path,
            remote_path,
            check,
            on_conflict,
            human,
            plain,
        } => {
            import::run(
                &config,
                path,
                remote_path,
                check,
                on_conflict,
                human,
                plain,
                json,
            )
            .await
        }
        Command::History(args) => history::run(&config, args, json).await,
        Command::MediaStatus {
            deep,
            human,
            strict,
        } => media_status::run(&config, deep, human, strict).await,
        Command::VfsLs {
            path,
            limit,
            cursor,
            human,
        } => vfs_ls::run(&config, path, limit, cursor, human).await,
        Command::VfsTree {
            path,
            depth,
            dirs_only,
            max_nodes,
            human,
            ascii,
        } => vfs_tree::run(&config, path, depth, dirs_only, max_nodes, human, ascii).await,
        Command::VfsStat { path, human } => vfs_stat::run(&config, path, human).await,
        Command::VfsCount { path, human } => vfs_count::run(&config, path, human).await,
    }
}
