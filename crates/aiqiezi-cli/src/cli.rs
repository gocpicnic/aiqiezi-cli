/*
  crates/aiqiezi-cli/src/cli.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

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

#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum ImportConflictPolicy {
    #[default]
    Error,
    Skip,
    Rename,
}

#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// Maximum number of entries
    #[arg(long, default_value_t = 50)]
    pub limit: usize,
    /// Return entries older than this history id
    #[arg(long)]
    pub before: Option<i64>,
    /// Match a substring of the local source path
    #[arg(long)]
    pub local_path: Option<String>,
    /// Match a substring of the remote VFS path
    #[arg(long)]
    pub remote_path: Option<String>,
    /// Match an exact content hash
    #[arg(long)]
    pub hash: Option<String>,
    /// Match an action, for example queued or register
    #[arg(long)]
    pub action: Option<String>,
    /// Include check-only preflight entries
    #[arg(long)]
    pub include_check: bool,
    /// Only entries imported at or after this RFC 3339 time
    #[arg(long)]
    pub since: Option<String>,
    /// Only entries imported at or before this RFC 3339 time
    #[arg(long)]
    pub until: Option<String>,
    /// Print a human-readable table
    #[arg(long, conflicts_with = "plain")]
    pub human: bool,
    /// Print tab-separated entries
    #[arg(long, conflicts_with = "human")]
    pub plain: bool,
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
        /// What to do when a path already contains different content
        #[arg(long, value_enum, default_value_t)]
        on_conflict: ImportConflictPolicy,
        /// Print a human-readable entry table
        #[arg(long)]
        human: bool,
        /// Print tab-separated entries for shell pipelines
        #[arg(long, conflicts_with = "human")]
        plain: bool,
    },
    /// Show local upload history
    History(HistoryArgs),
    /// Show detailed server media and storage status
    #[command(name = "media-status")]
    MediaStatus {
        /// Probe every tagged/stored blob and cross-check completed assets
        #[arg(long)]
        deep: bool,
        /// Print a human-readable report
        #[arg(long)]
        human: bool,
        /// Exit nonzero when the server reports an inconsistency
        #[arg(long)]
        strict: bool,
    },
    /// List one VFS folder
    VfsLs {
        /// VFS path (default: /)
        path: Option<String>,
        /// Maximum entries to return (1-1000)
        #[arg(long, default_value_t = 200)]
        limit: u32,
        /// Continue after this name
        #[arg(long)]
        cursor: Option<String>,
        /// Print a human-readable listing
        #[arg(long)]
        human: bool,
    },
    /// Walk a VFS folder recursively
    VfsTree {
        /// VFS path (default: /)
        path: Option<String>,
        /// Maximum depth below the selected path
        #[arg(long, default_value_t = 3)]
        depth: u32,
        /// Show only folders
        #[arg(long)]
        dirs_only: bool,
        /// Maximum entries before truncating
        #[arg(long, default_value_t = 5000)]
        max_nodes: u32,
        /// Print a human-readable tree
        #[arg(long)]
        human: bool,
        /// Use ASCII tree characters
        #[arg(long)]
        ascii: bool,
    },
    /// Show one VFS node
    VfsStat {
        /// VFS path
        path: String,
        /// Print human-readable details
        #[arg(long)]
        human: bool,
    },
    /// Count a VFS subtree
    VfsCount {
        /// VFS path (default: /)
        path: Option<String>,
        /// Print a human-readable summary
        #[arg(long)]
        human: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::{Cli, Command, ImportConflictPolicy};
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
    fn parses_media_status_flags() {
        let cli = Cli::try_parse_from(["aiqiezi", "media-status", "--deep", "--human", "--strict"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::MediaStatus {
                deep: true,
                human: true,
                strict: true
            }
        ));
    }

    #[test]
    fn parses_vfs_commands() {
        let ls = Cli::try_parse_from(["aiqiezi", "vfs-ls", "/2024", "--limit", "10"]).unwrap();
        assert!(matches!(
            ls.command,
            Command::VfsLs {
                path: Some(path),
                limit: 10,
                cursor: None,
                human: false
            } if path == "/2024"
        ));

        let tree = Cli::try_parse_from([
            "aiqiezi",
            "vfs-tree",
            "/",
            "--depth",
            "2",
            "--dirs-only",
            "--human",
            "--ascii",
        ])
        .unwrap();
        assert!(matches!(
            tree.command,
            Command::VfsTree {
                depth: 2,
                dirs_only: true,
                human: true,
                ascii: true,
                ..
            }
        ));

        let stat = Cli::try_parse_from(["aiqiezi", "vfs-stat", "/photo.jpg", "--human"]).unwrap();
        assert!(matches!(stat.command, Command::VfsStat { human: true, .. }));

        let count = Cli::try_parse_from(["aiqiezi", "vfs-count"]).unwrap();
        assert!(matches!(
            count.command,
            Command::VfsCount {
                path: None,
                human: false
            }
        ));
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
                ..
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
                on_conflict: ImportConflictPolicy::Error,
                human: false,
                plain: false,
            } if path.as_path() == std::path::Path::new("photo.jpg")
        ));
    }

    #[test]
    fn parses_history_filters_and_modes() {
        let cli = Cli::try_parse_from([
            "aiqiezi",
            "history",
            "--limit",
            "10",
            "--before",
            "42",
            "--hash",
            "abcd",
            "--include-check",
            "--since",
            "2026-12-09T00:00:00Z",
            "--human",
        ])
        .unwrap();
        match cli.command {
            Command::History(args) => {
                assert_eq!(args.limit, 10);
                assert_eq!(args.before, Some(42));
                assert_eq!(args.hash.as_deref(), Some("abcd"));
                assert!(args.include_check);
                assert_eq!(args.since.as_deref(), Some("2026-12-09T00:00:00Z"));
                assert!(args.human);
                assert!(!args.plain);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn history_human_and_plain_conflict() {
        assert!(Cli::try_parse_from(["aiqiezi", "history", "--human", "--plain"]).is_err());
    }

    #[test]
    fn parses_import_conflict_policy_and_output_modes() {
        let cli = Cli::try_parse_from([
            "aiqiezi",
            "import",
            "photo.jpg",
            "--on-conflict",
            "rename",
            "--human",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Import {
                on_conflict: ImportConflictPolicy::Rename,
                human: true,
                plain: false,
                ..
            }
        ));

        assert!(
            Cli::try_parse_from(["aiqiezi", "import", "photo.jpg", "--human", "--plain"]).is_err()
        );
    }
}
