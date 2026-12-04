/*
  crates/aiqiezi-cli/src/cli_commands/vfs_count.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::ClientConfig;
use aiqiezi_proto::{VfsCountParams, VfsCountResult};

use super::{ensure_ok, local_request, print_response, vfs_render};

pub async fn run(config: &ClientConfig, path: Option<String>, human: bool) -> anyhow::Result<()> {
    let params = VfsCountParams {
        path: path.unwrap_or_else(|| "/".to_string()),
    };
    let response = local_request(config, "vfs-count", serde_json::to_value(params)?).await?;
    if !human || !response.ok {
        print_response(&response)?;
        return ensure_ok(&response);
    }

    let result: VfsCountResult = super::response_data(&response)?;
    print!("{}", vfs_render::format_count(&result));
    Ok(())
}
