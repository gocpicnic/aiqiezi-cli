/*
  crates/aiqiezi-cli/src/cli_commands/backend_ping.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::time::Duration;

use aiqiezi_client::ClientConfig;
use anyhow::bail;
use serde_json::{json, Value};

use super::local_request;

pub async fn run(
    config: &ClientConfig,
    timeout: u64,
    count: u64,
    interval: f64,
    json_output: bool,
) -> anyhow::Result<()> {
    if !interval.is_finite() || interval < 0.0 {
        bail!("--interval must be a non-negative number");
    }

    let mut sent = 0u64;
    let mut successes = 0u64;
    let mut failures = 0u64;

    loop {
        if count != 0 && sent >= count {
            break;
        }

        let response = local_request(config, "backendping", json!({"timeout": timeout})).await?;
        sent += 1;

        if response.ok {
            successes += 1;
            if json_output {
                println!("{}", serde_json::to_string(&response)?);
            } else {
                print_ping(response.data.as_ref().unwrap_or(&Value::Null));
            }
        } else {
            failures += 1;
            if json_output {
                println!("{}", serde_json::to_string(&response)?);
            } else {
                eprintln!("{}", response_error(&response));
            }
        }

        if count != 0 && sent >= count {
            break;
        }
        tokio::time::sleep(Duration::from_secs_f64(interval)).await;
    }

    if count != 0 && successes == 0 && failures > 0 {
        bail!("no successful pings");
    }
    Ok(())
}

fn print_ping(data: &Value) {
    let server_id = data
        .get("server_id")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let latency_ms = data.get("latency_ms").and_then(Value::as_u64).unwrap_or(0);
    let transport = data
        .get("transport")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    println!("{server_id}  {latency_ms}ms  {transport}");
}

fn response_error(response: &aiqiezi_client::aiqiezi_proto::Response) -> String {
    response
        .error
        .as_ref()
        .map(|error| format!("{}: {}", error.code, error.message))
        .unwrap_or_else(|| "unknown backend error".to_string())
}
