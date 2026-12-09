/*
  crates/aiqiezi-cli/src/daemon/runner.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::sync::Arc;
use std::time::{Duration, Instant};

use aiqiezi_client::config::{create_private_dir, media_shard_depth_from_env};
use aiqiezi_client::firewall::ClientHooks;
use aiqiezi_client::{key, ClientConfig, EndpointId};
use anyhow::Context;
use iroh::endpoint::presets;
use iroh::protocol::Router;
use iroh::Endpoint;
use iroh_blobs::store::fs::options::Options;
use iroh_blobs::store::fs::FsStore;
use iroh_blobs::store::GcConfig;
use iroh_blobs::BlobsProtocol;
use iroh_mdns_address_lookup::MdnsAddressLookup;
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::lock::ClientLock;
use crate::shutdown::Shutdown;

const MISSING_SERVER_ID: &str = concat!(
    "aiqiezi-server EndpointId is not configured.\n\n",
    "Get it on the server host:\n",
    "  aiqiezi-server whoami\n\n",
    "Then run:\n",
    "  aiqiezi start <server-endpoint-id>\n\n",
    "Or save it first:\n",
    "  aiqiezi set-server <server-endpoint-id>\n",
    "  aiqiezi start",
);

pub struct AppState {
    pub config: ClientConfig,
    pub endpoint: Endpoint,
    pub client_id: EndpointId,
    pub server_id: Arc<RwLock<Option<EndpointId>>>,
    pub started: Instant,
    pub shutdown: Shutdown,
    pub blobs: FsStore,
}

pub async fn run(
    mut config: ClientConfig,
    server_override: Option<EndpointId>,
) -> anyhow::Result<()> {
    create_private_dir(&config.data_dir)?;
    create_private_dir(&config.runtime_dir)?;
    let lock = ClientLock::acquire(&config.runtime_dir)?;
    info!(lock = %lock.path().display(), "client lock acquired");

    if let Some(server_id) = server_override {
        config.save_server_id(server_id)?;
        config.server_id = Some(server_id);
    }
    let Some(server_id) = config.server_id else {
        return Err(anyhow::anyhow!(MISSING_SERVER_ID));
    };
    info!(server_id = %server_id, "aiqiezi-server EndpointId configured");

    let key = key::load_or_create_key(&config)?;
    let client_id = key.public();
    let server_id = Arc::new(RwLock::new(Some(server_id)));
    let hooks = ClientHooks::new(server_id.clone());

    let endpoint = Endpoint::builder(presets::N0)
        .secret_key(key)
        .hooks(hooks)
        .address_lookup(MdnsAddressLookup::builder())
        .bind()
        .await
        .context("bind client endpoint")?;
    info!("client endpoint id: {client_id}");

    let blobs_dir = config.blobs_dir();
    create_private_dir(&blobs_dir)?;
    let shard_depth = media_shard_depth_from_env()?;
    let mut blobs_options = Options::new_sharded(&blobs_dir, shard_depth);
    blobs_options.gc = Some(GcConfig {
        interval: Duration::from_secs(3600),
        add_protected: None,
    });
    let blobs = FsStore::load_with_opts(blobs_dir.join("blobs.db"), blobs_options)
        .await
        .context("load client blob store")?;
    let blobs_protocol = BlobsProtocol::new(&blobs, None);
    let router = Router::builder(endpoint.clone())
        .accept(iroh_blobs::ALPN, blobs_protocol)
        .spawn();
    info!(
        blobs_dir = %blobs_dir.display(),
        shard_depth,
        "client blob store loaded"
    );

    let shutdown = Shutdown::new();
    let state = Arc::new(AppState {
        config,
        endpoint: endpoint.clone(),
        client_id,
        server_id,
        started: Instant::now(),
        shutdown: shutdown.clone(),
        blobs,
    });

    let signal_task = tokio::spawn(wait_for_signal(shutdown.clone()));
    let result = crate::local_control::serve(state).await;

    shutdown.trigger();
    signal_task.abort();
    if let Err(error) = router.shutdown().await {
        warn!("client router shutdown failed: {error}");
    }
    endpoint.close().await;
    info!("client daemon stopped");
    drop(lock);
    result
}

async fn wait_for_signal(shutdown: Shutdown) {
    #[cfg(unix)]
    let signal = {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install SIGTERM handler");

        tokio::select! {
            _ = tokio::signal::ctrl_c() => "Ctrl+C",
            _ = terminate.recv() => "SIGTERM",
        }
    };

    #[cfg(not(unix))]
    let signal = {
        tokio::signal::ctrl_c().await.ok();
        "Ctrl+C"
    };

    info!("received {signal}, shutting down");
    shutdown.trigger();
}
