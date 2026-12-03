/*
  crates/aiqiezi-cli/src/cli.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "aiqiezi",
    version = crate::version::DISPLAY_VERSION,
    about = "aiqiezi photo and video archive client"
)]
pub struct Cli {
    /// Print machine-readable JSON where the command supports it
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Start the local client daemon in the foreground
    #[command(visible_alias = "run")]
    Start {
        /// aiqiezi-server EndpointId to save before starting
        endpoint_id: Option<String>,
    },
    /// Stop the running local client daemon
    Stop,
    /// Query the local client daemon status
    Status,
    /// Notify the client daemon about a network change and refresh its paths
    Reconnect,
    /// Print the client's persistent EndpointId
    Whoami,
    /// Set the backend server EndpointId
    SetServer {
        /// Backend EndpointId
        endpoint_id: String,
    },
    /// Log in to the backend with the bootstrap password
    Login {
        /// Read the password from stdin instead of prompting
        #[arg(long)]
        password_stdin: bool,
    },
    /// Change the backend password
    ChangePassword {
        /// Read old password, new password, and confirmation from stdin
        #[arg(long)]
        password_stdin: bool,
    },
    /// Request server-info from the backend
    ServerInfo,
    /// Test connectivity to the configured backend
    #[command(name = "backendping", visible_alias = "backend-ping")]
    BackendPing {
        /// Maximum seconds to wait for each ping
        #[arg(long, default_value_t = 10)]
        timeout: u64,
        /// Stop after this many pings (0 means ping forever)
        #[arg(short = 'c', long, default_value_t = 0)]
        count: u64,
        /// Seconds between pings
        #[arg(short = 'i', long, default_value_t = 1.0)]
        interval: f64,
    },
    /// Import a local file or directory
    Import {
        /// Local file or directory path
        path: PathBuf,
        /// Destination VFS path (default: /<name>)
        #[arg(long)]
        remote_path: Option<String>,
        /// Check the server without uploading or writing metadata
        #[arg(long)]
        check: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::{Cli, Command};
    use clap::Parser;

    #[test]
    fn parses_login_password_stdin() {
        let cli = Cli::try_parse_from(["aiqiezi", "login", "--password-stdin"]).unwrap();
        assert!(!cli.json);
        assert!(matches!(
            cli.command,
            Command::Login {
                password_stdin: true
            }
        ));
    }

    #[test]
    fn parses_reconnect() {
        let cli = Cli::try_parse_from(["aiqiezi", "reconnect"]).unwrap();
        assert!(matches!(cli.command, Command::Reconnect));
    }

    #[test]
    fn parses_global_json_after_subcommand() {
        let cli = Cli::try_parse_from(["aiqiezi", "whoami", "--json"]).unwrap();
        assert!(cli.json);
        assert!(matches!(cli.command, Command::Whoami));
    }

    #[test]
    fn parses_start_with_endpoint_id() {
        let cli = Cli::try_parse_from(["aiqiezi", "start", "server-endpoint-id"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Start {
                endpoint_id: Some(endpoint_id)
            } if endpoint_id == "server-endpoint-id"
        ));
    }

    #[test]
    fn parses_start_without_endpoint_id() {
        let cli = Cli::try_parse_from(["aiqiezi", "start"]).unwrap();
        assert!(matches!(cli.command, Command::Start { endpoint_id: None }));
    }

    #[test]
    fn parses_backendping_defaults() {
        let cli = Cli::try_parse_from(["aiqiezi", "backendping"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::BackendPing {
                timeout: 10,
                count: 0,
                interval: 1.0,
            }
        ));
    }

    #[test]
    fn parses_backendping_alias_and_options() {
        let cli = Cli::try_parse_from([
            "aiqiezi",
            "backend-ping",
            "--timeout",
            "5",
            "--count",
            "3",
            "--interval",
            "0.5",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::BackendPing {
                timeout: 5,
                count: 3,
                interval: 0.5,
            }
        ));
    }

    #[test]
    fn parses_import_file_and_options() {
        let cli = Cli::try_parse_from([
            "aiqiezi",
            "import",
            "/tmp/2024",
            "--remote-path",
            "/photos/2024",
            "--check",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Import {
                path,
                remote_path: Some(remote_path),
                check: true,
            } if path.as_path() == std::path::Path::new("/tmp/2024")
                && remote_path == "/photos/2024"
        ));
    }

    #[test]
    fn parses_import_defaults() {
        let cli = Cli::try_parse_from(["aiqiezi", "import", "photo.jpg"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Import {
                path,
                remote_path: None,
                check: false,
            } if path.as_path() == std::path::Path::new("photo.jpg")
        ));
    }
}
