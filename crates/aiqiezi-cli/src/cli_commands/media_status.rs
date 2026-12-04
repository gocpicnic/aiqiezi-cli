/*
  crates/aiqiezi-cli/src/cli_commands/media_status.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use aiqiezi_client::ClientConfig;
use serde_json::json;

use super::{ensure_ok, local_request, media_render, print_response};

pub async fn run(
    config: &ClientConfig,
    deep: bool,
    human: bool,
    strict: bool,
) -> anyhow::Result<()> {
    let response = local_request(config, "media-status", json!({"deep": deep})).await?;
    if !response.ok {
        print_response(&response)?;
        return ensure_ok(&response);
    }

    let report: media_render::ServerCheckReport = super::response_data(&response)?;
    if human {
        print!("{}", media_render::format_server_check(&report));
    } else {
        print_response(&response)?;
    }

    if strict {
        let inconsistent = !report.ok
            || (deep
                && report
                    .consistency
                    .as_ref()
                    .is_some_and(|consistency| !consistency.consistent));
        if inconsistent {
            anyhow::bail!("media-status reported an inconsistency");
        }
    }
    Ok(())
}
