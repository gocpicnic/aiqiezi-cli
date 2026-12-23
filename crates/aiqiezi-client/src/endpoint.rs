/*
  crates/aiqiezi-client/src/endpoint.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

//! Client iroh endpoint configuration and construction.

use std::collections::HashMap;
use std::fmt;
use std::net::SocketAddr;

use anyhow::Context;
use iroh::address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver};
use iroh::endpoint::presets;
use iroh::{Endpoint, RelayMap, RelayMode, SecretKey};
use iroh_mdns_address_lookup::MdnsAddressLookup;
use tracing::{info, warn};
use url::Url;

use crate::firewall::ClientHooks;

/// Endpoint deployment settings read from the client daemon environment.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ClientEndpointConfig {
    /// `AIQIEZI_RELAY_URL`: custom iroh relay URL.
    pub relay_url: Option<String>,
    /// `AIQIEZI_RELAY_TOKEN`: optional custom relay authentication token.
    pub relay_token: Option<String>,
    /// `AIQIEZI_DNS_SERVER`: custom Pkarr/DNS discovery server.
    pub dns_server: Option<String>,
    /// `AIQIEZI_BIND_ADDR`: optional local UDP bind address (`IP:port`).
    pub bind_addr: Option<SocketAddr>,
}

impl fmt::Debug for ClientEndpointConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientEndpointConfig")
            .field("relay_url", &self.relay_url)
            .field(
                "relay_token",
                &self.relay_token.as_ref().map(|_| "<redacted>"),
            )
            .field("dns_server", &self.dns_server)
            .field("bind_addr", &self.bind_addr)
            .finish()
    }
}

impl ClientEndpointConfig {
    /// Load endpoint settings from the daemon environment.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(std::env::vars())
    }

    /// Load endpoint settings from an explicit environment map.
    pub fn from_vars<I, K, V>(vars: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let vars: HashMap<String, String> = vars
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect();

        let bind_addr = match optional_nonempty(&vars, "AIQIEZI_BIND_ADDR") {
            Some(value) => Some(value.parse::<SocketAddr>().with_context(|| {
                format!("invalid AIQIEZI_BIND_ADDR: {value}; expected IP:port")
            })?),
            None => None,
        };

        Ok(Self {
            relay_url: optional_nonempty(&vars, "AIQIEZI_RELAY_URL"),
            relay_token: optional_nonempty(&vars, "AIQIEZI_RELAY_TOKEN"),
            dns_server: optional_nonempty(&vars, "AIQIEZI_DNS_SERVER"),
            bind_addr,
        })
    }
}

/// Build and bind the persistent client iroh endpoint.
pub async fn bind_endpoint(
    key: SecretKey,
    hooks: ClientHooks,
    config: &ClientEndpointConfig,
) -> anyhow::Result<Endpoint> {
    let mut builder = apply_address_lookup(
        Endpoint::builder(presets::N0)
            .relay_mode(relay_mode(config))
            .secret_key(key)
            .hooks(hooks),
        config,
    );

    if let Some(bind_addr) = config.bind_addr {
        builder = builder
            .bind_addr(bind_addr)
            .with_context(|| format!("invalid bind address {bind_addr}"))?;
    }

    builder.bind().await.context("bind client endpoint")
}

fn optional_nonempty(vars: &HashMap<String, String>, name: &str) -> Option<String> {
    vars.get(name)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

/// Resolve the relay mode from endpoint config.
fn relay_mode(config: &ClientEndpointConfig) -> RelayMode {
    let Some(url) = config.relay_url.as_deref() else {
        return RelayMode::Default;
    };

    match RelayMap::try_from_iter([url]) {
        Ok(map) => {
            let map = match config.relay_token.as_deref() {
                Some(token) => map.with_auth_token(token),
                None => map,
            };
            RelayMode::Custom(map)
        }
        Err(error) => {
            warn!("invalid relay URL {url}: {error}; using default relays");
            RelayMode::Default
        }
    }
}

/// Configure mDNS plus the default n0 DNS services or a custom DNS server.
fn apply_address_lookup(
    builder: iroh::endpoint::Builder,
    config: &ClientEndpointConfig,
) -> iroh::endpoint::Builder {
    let builder = builder
        .clear_address_lookup()
        .address_lookup(MdnsAddressLookup::builder());

    match dns_server_config(config) {
        Some((pkarr_url, origin)) => {
            info!("discovery: custom dns server pkarr={pkarr_url} origin={origin}");
            builder
                .address_lookup(PkarrPublisher::builder(pkarr_url.clone()))
                .address_lookup(PkarrResolver::builder(pkarr_url))
                .address_lookup(DnsAddressLookup::builder(origin))
        }
        None => builder
            .address_lookup(PkarrPublisher::n0_dns())
            .address_lookup(PkarrResolver::n0_dns())
            .address_lookup(DnsAddressLookup::n0_dns()),
    }
}

fn dns_server_config(config: &ClientEndpointConfig) -> Option<(Url, String)> {
    let raw = config.dns_server.as_deref()?.trim();
    if raw.is_empty() {
        return None;
    }

    let candidate = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let mut url: Url = match candidate.parse() {
        Ok(url) => url,
        Err(error) => {
            warn!("invalid DNS server {raw}: {error}; using default discovery");
            return None;
        }
    };
    if matches!(url.path().trim_matches('/'), "" | "pkarr") {
        url.set_path("/pkarr");
    }
    let Some(host) = url
        .host_str()
        .map(|host| host.trim_end_matches('.').to_string())
    else {
        warn!("invalid DNS server {raw}: missing host; using default discovery");
        return None;
    };
    if host.is_empty() || url.set_host(Some(&host)).is_err() {
        warn!("invalid DNS server {raw}: invalid host; using default discovery");
        return None;
    }

    Some((url, format!("{host}.")))
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    use iroh::RelayMode;

    use super::{dns_server_config, relay_mode, ClientEndpointConfig};

    #[test]
    fn defaults_are_empty() {
        let config = ClientEndpointConfig::from_vars([("OTHER", "value")]).unwrap();
        assert_eq!(config, ClientEndpointConfig::default());
    }

    #[test]
    fn parses_endpoint_environment() {
        let config = ClientEndpointConfig::from_vars([
            ("AIQIEZI_RELAY_URL", " https://relay.example "),
            ("AIQIEZI_RELAY_TOKEN", " secret-token "),
            ("AIQIEZI_DNS_SERVER", " dns.example "),
            ("AIQIEZI_BIND_ADDR", "127.0.0.1:4433"),
        ])
        .unwrap();

        assert_eq!(config.relay_url.as_deref(), Some("https://relay.example"));
        assert_eq!(config.relay_token.as_deref(), Some("secret-token"));
        assert_eq!(config.dns_server.as_deref(), Some("dns.example"));
        assert_eq!(
            config.bind_addr,
            Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 4433))
        );
    }

    #[test]
    fn ignores_empty_endpoint_values() {
        let config = ClientEndpointConfig::from_vars([
            ("AIQIEZI_RELAY_URL", "   "),
            ("AIQIEZI_RELAY_TOKEN", ""),
            ("AIQIEZI_DNS_SERVER", " "),
            ("AIQIEZI_BIND_ADDR", " "),
        ])
        .unwrap();

        assert_eq!(config, ClientEndpointConfig::default());
    }

    #[test]
    fn rejects_invalid_bind_address() {
        let error =
            ClientEndpointConfig::from_vars([("AIQIEZI_BIND_ADDR", "not-an-address")]).unwrap_err();
        assert!(error.to_string().contains("AIQIEZI_BIND_ADDR"));
    }

    #[test]
    fn debug_redacts_relay_token() {
        let config = ClientEndpointConfig {
            relay_token: Some("secret-token".to_string()),
            ..ClientEndpointConfig::default()
        };
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-token"));
        assert!(debug.contains("<redacted>"));
    }

    #[test]
    fn relay_mode_uses_custom_or_falls_back_to_default() {
        let custom = ClientEndpointConfig {
            relay_url: Some("https://relay.example".to_string()),
            ..ClientEndpointConfig::default()
        };
        assert!(matches!(relay_mode(&custom), RelayMode::Custom(_)));

        let invalid = ClientEndpointConfig {
            relay_url: Some("not a valid relay url".to_string()),
            ..ClientEndpointConfig::default()
        };
        assert!(matches!(relay_mode(&invalid), RelayMode::Default));
    }

    #[test]
    fn dns_server_normalizes_host_and_url() {
        let config = ClientEndpointConfig {
            dns_server: Some("dns.example.".to_string()),
            ..ClientEndpointConfig::default()
        };
        let (url, origin) = dns_server_config(&config).unwrap();
        assert_eq!(url.as_str(), "https://dns.example/pkarr");
        assert_eq!(origin, "dns.example.");

        let config = ClientEndpointConfig {
            dns_server: Some("https://dns.example/custom".to_string()),
            ..ClientEndpointConfig::default()
        };
        let (url, origin) = dns_server_config(&config).unwrap();
        assert_eq!(url.as_str(), "https://dns.example/custom");
        assert_eq!(origin, "dns.example.");
    }

    #[test]
    fn invalid_dns_server_falls_back_to_default() {
        let config = ClientEndpointConfig {
            dns_server: Some("not a url".to_string()),
            ..ClientEndpointConfig::default()
        };
        assert!(dns_server_config(&config).is_none());
    }
}
