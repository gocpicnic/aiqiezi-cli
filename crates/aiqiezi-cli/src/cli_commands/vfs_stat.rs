/*
  crates/aiqiezi-cli/src/cli_commands/vfs_stat.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::ClientConfig;
use aiqiezi_proto::{VfsEntry, VfsStatParams};

use super::{ensure_ok, local_request, print_response, vfs_render};

pub async fn run(config: &ClientConfig, path: String, human: bool) -> anyhow::Result<()> {
    let params = VfsStatParams { path };
    let response = local_request(config, "vfs-stat", serde_json::to_value(params)?).await?;
    if !human || !response.ok {
        print_response(&response)?;
        return ensure_ok(&response);
    }

    let entry: VfsEntry = super::response_data(&response)?;
    print!("{}", vfs_render::format_stat(&entry));
    Ok(())
}
