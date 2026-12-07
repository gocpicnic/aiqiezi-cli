/*
  crates/aiqiezi-cli/src/local_control/server.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::sync::Arc;

use aiqiezi_client::local;
use aiqiezi_proto::{error_codes, Request, Response, PROTOCOL_VERSION};
use anyhow::Context;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tracing::{info, warn};

use super::commands;
use crate::daemon::AppState;

pub(crate) async fn serve(state: Arc<AppState>) -> anyhow::Result<()> {
    let listener = local::bind(&state.config.socket_path)?;
    info!(
        socket = %state.config.socket_path.display(),
        "local socket listening"
    );

    loop {
        tokio::select! {
            _ = state.shutdown.wait() => {
                info!("local socket stopping");
                return Ok(());
            }
            accepted = local::accept(&listener) => {
                match accepted {
                    Ok(stream) => {
                        let state = state.clone();
                        tokio::spawn(async move {
                            if let Err(error) = handle_local(stream, state).await {
                                warn!("local command error: {error}");
                            }
                        });
                    }
                    Err(error) => {
                        return Err(error).context("accept local command");
                    }
                }
            }
        }
    }
}

async fn handle_local(stream: local::LocalStream, state: Arc<AppState>) -> anyhow::Result<()> {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    let bytes = reader
        .read_line(&mut line)
        .await
        .context("read local command")?;
    if bytes == 0 {
        return Ok(());
    }

    let response = match serde_json::from_str::<Request>(line.trim()) {
        Ok(request) if request.version == PROTOCOL_VERSION => {
            if request.command == "import-stream" {
                commands::import_stream(&state, request, &mut write_half).await?;
                return Ok(());
            }
            commands::execute(&state, request).await
        }
        Ok(request) => Response::error(
            request.request_id,
            error_codes::UNSUPPORTED_PROTOCOL,
            format!(
                "unsupported protocol version {}, expected {}",
                request.version, PROTOCOL_VERSION
            ),
        ),
        Err(error) => Response::error(
            None,
            error_codes::INVALID_JSON,
            format!("invalid local JSON request: {error}"),
        ),
    };

    let mut encoded = serde_json::to_vec(&response).context("encode local response")?;
    encoded.push(b'\n');
    write_half
        .write_all(&encoded)
        .await
        .context("write local response")?;
    write_half.flush().await.context("flush local response")?;
    Ok(())
}
