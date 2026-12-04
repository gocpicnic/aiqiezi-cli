/*
  crates/aiqiezi-cli/src/cli_commands/vfs_tree.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::ClientConfig;
use aiqiezi_proto::{VfsTreeParams, VfsTreeResult};

use super::{ensure_ok, local_request, print_response, vfs_render};

#[allow(clippy::too_many_arguments)]
pub async fn run(
    config: &ClientConfig,
    path: Option<String>,
    depth: u32,
    dirs_only: bool,
    max_nodes: u32,
    human: bool,
    ascii: bool,
) -> anyhow::Result<()> {
    let params = VfsTreeParams {
        path: path.unwrap_or_else(|| "/".to_string()),
        max_depth: Some(depth),
        dirs_only,
        max_nodes: Some(max_nodes),
    };
    let response = local_request(config, "vfs-tree", serde_json::to_value(params)?).await?;
    if !human || !response.ok {
        print_response(&response)?;
        return ensure_ok(&response);
    }

    let result: VfsTreeResult = super::response_data(&response)?;
    print!("{}", vfs_render::format_tree(&result, ascii));
    Ok(())
}
