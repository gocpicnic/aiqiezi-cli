/*
  crates/aiqiezi-client/src/backend.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aiqiezi_proto::{Request, Response, ALPN_JSON, PROTOCOL_VERSION};
use anyhow::{bail, Context};
use iroh::{Endpoint, EndpointAddr, EndpointId};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tracing::warn;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const RETRY_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(15);
static REQUEST_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingResult {
    pub server_id: EndpointId,
    pub connect_ms: u64,
    pub latency_ms: u64,
    pub transport: String,
}

/// Ping the backend without retrying.
///
/// Measures the connection setup separately from the ping round trip. The
/// selected iroh path is reported as `direct`, `relay`, or `unknown`.
pub async fn ping(
    endpoint: &Endpoint,
    server: impl Into<EndpointAddr>,
    timeout: Duration,
) -> anyhow::Result<PingResult> {
    let server = server.into();
    tokio::time::timeout(timeout, ping_inner(endpoint, server))
        .await
        .with_context(|| format!("backend ping timed out after {}s", timeout.as_secs()))?
}

async fn ping_inner(endpoint: &Endpoint, server: EndpointAddr) -> anyhow::Result<PingResult> {
    let server_id = server.id;
    let connect_started = Instant::now();
    let connection = endpoint
        .connect(server, ALPN_JSON)
        .await
        .with_context(|| format!("connect to backend {server_id}"))?;
    let connect_ms = millis(connect_started.elapsed());

    if connection.remote_id() != server_id {
        connection.close(403u32.into(), b"wrong server");
        bail!(
            "connected peer is {}, expected server {}",
            connection.remote_id(),
            server_id
        );
    }

    let transport = connection
        .paths()
        .iter()
        .find(|path| path.is_selected())
        .map(|path| {
            if path.is_relay() {
                "relay"
            } else if path.is_ip() {
                "direct"
            } else {
                "unknown"
            }
        })
        .unwrap_or("unknown")
        .to_string();

    let (mut send, recv) = connection.open_bi().await.context("open backend stream")?;
    let request = Request {
        version: PROTOCOL_VERSION,
        request_id: Some(format!(
            "ping-{}-{}",
            std::process::id(),
            REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        )),
        command: "ping".to_string(),
        params: json!({}),
    };
    let mut encoded = serde_json::to_vec(&request).context("encode backend ping")?;
    encoded.push(b'\n');

    let ping_started = Instant::now();
    send.write_all(&encoded)
        .await
        .context("write backend ping")?;
    send.flush().await.context("flush backend ping")?;

    let mut reader = BufReader::new(recv);
    let mut line = String::new();
    let bytes = reader
        .read_line(&mut line)
        .await
        .context("read backend ping response")?;
    let latency_ms = millis(ping_started.elapsed());
    connection.close(0u32.into(), b"ping complete");

    if bytes == 0 {
        bail!("backend closed the stream without a ping response");
    }

    let response: Response = serde_json::from_str(&line).context("parse backend ping response")?;
    if !response.ok {
        let error = response
            .error
            .map(|error| format!("{}: {}", error.code, error.message))
            .unwrap_or_else(|| "unknown backend error".to_string());
        bail!("backend ping failed: {error}");
    }
    if response.data.as_ref().and_then(|data| data.get("pong")) != Some(&Value::Bool(true)) {
        bail!("backend did not answer pong");
    }

    Ok(PingResult {
        server_id,
        connect_ms,
        latency_ms,
        transport,
    })
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

pub async fn request(
    endpoint: &Endpoint,
    server_id: EndpointId,
    alpn: &[u8],
    command: &str,
    params: Value,
) -> anyhow::Result<Response> {
    request_with_timeout(endpoint, server_id, alpn, command, params, REQUEST_TIMEOUT).await
}

pub async fn request_with_timeout(
    endpoint: &Endpoint,
    server_id: EndpointId,
    alpn: &[u8],
    command: &str,
    params: Value,
    timeout: Duration,
) -> anyhow::Result<Response> {
    tokio::time::timeout(
        timeout,
        request_inner(endpoint, server_id, alpn, command, params),
    )
    .await
    .with_context(|| format!("backend request timed out after {}s", timeout.as_secs()))?
}

/// Request a read-only resource, retrying once after notifying iroh about a
/// possible network change. Use only for idempotent commands.
pub async fn request_with_network_retry(
    endpoint: &Endpoint,
    server_id: EndpointId,
    alpn: &[u8],
    command: &str,
    params: Value,
) -> anyhow::Result<Response> {
    match tokio::time::timeout(
        RETRY_ATTEMPT_TIMEOUT,
        request_inner(endpoint, server_id, alpn, command, params.clone()),
    )
    .await
    {
        Ok(result) => result,
        Err(_) => {
            warn!(
                command,
                "backend request timed out; notifying iroh about a network change"
            );
            endpoint.network_change().await;
            tokio::time::timeout(
                RETRY_ATTEMPT_TIMEOUT,
                request_inner(endpoint, server_id, alpn, command, params),
            )
            .await
            .context("backend request timed out after network refresh")?
        }
    }
}

async fn request_inner(
    endpoint: &Endpoint,
    server_id: EndpointId,
    alpn: &[u8],
    command: &str,
    params: Value,
) -> anyhow::Result<Response> {
    let connection = endpoint
        .connect(server_id, alpn)
        .await
        .with_context(|| format!("connect to backend {server_id}"))?;

    if connection.remote_id() != server_id {
        connection.close(403u32.into(), b"wrong server");
        bail!(
            "connected peer is {}, expected server {}",
            connection.remote_id(),
            server_id
        );
    }

    let (mut send, recv) = connection.open_bi().await.context("open backend stream")?;
    let request = Request {
        version: PROTOCOL_VERSION,
        request_id: Some(format!(
            "client-{}-{}",
            std::process::id(),
            REQUEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        )),
        command: command.to_string(),
        params,
    };
    let mut encoded = serde_json::to_vec(&request).context("encode backend request")?;
    encoded.push(b'\n');
    send.write_all(&encoded)
        .await
        .context("write backend request")?;
    send.flush().await.context("flush backend request")?;

    let mut reader = BufReader::new(recv);
    let mut line = String::new();
    let bytes = reader
        .read_line(&mut line)
        .await
        .context("read backend response")?;
    if bytes == 0 {
        bail!("backend closed the stream without a response");
    }

    let response = serde_json::from_str(&line).context("parse backend response")?;
    connection.close(0u32.into(), b"request complete");
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::ping;
    use aiqiezi_proto::{Request, Response, ALPN_JSON};
    use iroh::endpoint::{presets, Connection};
    use iroh::protocol::{AcceptError, ProtocolHandler, Router};
    use iroh::{Endpoint, RelayMode};
    use serde_json::json;
    use std::net::SocketAddr;
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    #[derive(Clone, Debug)]
    struct PingHandler;

    impl ProtocolHandler for PingHandler {
        async fn accept(&self, conn: Connection) -> Result<(), AcceptError> {
            tokio::spawn(async move {
                while let Ok((mut send, recv)) = conn.accept_bi().await {
                    let mut reader = BufReader::new(recv);
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        break;
                    }
                    let request: Request = match serde_json::from_str(line.trim()) {
                        Ok(request) => request,
                        Err(_) => break,
                    };
                    let response = Response::success(request.request_id, json!({"pong": true}));
                    let mut encoded = serde_json::to_vec(&response).unwrap();
                    encoded.push(b'\n');
                    if send.write_all(&encoded).await.is_err() || send.flush().await.is_err() {
                        break;
                    }
                }
            });
            Ok(())
        }
    }

    async fn test_endpoint() -> Endpoint {
        Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .bind_addr("127.0.0.1:0".parse::<SocketAddr>().unwrap())
            .unwrap()
            .bind()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn ping_reports_pong_and_latency() {
        let server_endpoint = test_endpoint().await;
        let router = Router::builder(server_endpoint.clone())
            .accept(ALPN_JSON, PingHandler)
            .spawn();
        let client = test_endpoint().await;

        let result = ping(&client, server_endpoint.addr(), Duration::from_secs(5))
            .await
            .unwrap();

        assert_eq!(result.server_id, server_endpoint.id());
        assert!(result.connect_ms <= 5_000);
        assert!(result.latency_ms <= 5_000);
        assert!(matches!(
            result.transport.as_str(),
            "direct" | "relay" | "unknown"
        ));

        client.close().await;
        router.shutdown().await.unwrap();
        server_endpoint.close().await;
    }
}
