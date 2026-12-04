/*
  crates/aiqiezi-cli/src/cli_commands/media_render.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::fmt::Write;

use serde::Deserialize;

use super::vfs_render::format_size;

#[derive(Debug, Clone, Deserialize)]
pub struct ServerCheckReport {
    pub name: String,
    pub version: String,
    pub build_date: String,
    pub ok: bool,
    pub database: DatabaseView,
    pub media: MediaView,
    #[serde(default)]
    pub assets: Option<Assets>,
    #[serde(default)]
    pub queue: Option<Queue>,
    pub store: Store,
    #[serde(default)]
    pub consistency: Option<Consistency>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseView {
    pub status: String,
    #[serde(default)]
    pub migrations: Option<Migrations>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Migrations {
    pub status: String,
    pub applied: usize,
    pub pending: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaView {
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Assets {
    pub total: i64,
    pub pending: i64,
    pub downloading: i64,
    pub complete: i64,
    pub failed: i64,
    pub missing: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Queue {
    pub pending: i64,
    pub failed: i64,
    pub missing: i64,
    pub due: i64,
    #[serde(default)]
    pub oldest_next_attempt_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Store {
    pub tags: usize,
    pub blob_tags: usize,
    #[serde(default)]
    pub stored_blobs: Option<usize>,
    #[serde(default)]
    pub complete_blobs: Option<usize>,
    #[serde(default)]
    pub incomplete_blobs: Option<usize>,
    #[serde(default)]
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Consistency {
    pub database_checked: bool,
    pub complete_assets: usize,
    pub complete_assets_missing_from_store: usize,
    pub complete_assets_without_blob_tag: usize,
    pub size_mismatches: usize,
    pub blob_tags_missing_from_store: usize,
    pub blob_tags_without_asset: usize,
    pub stored_blobs_without_blob_tag: usize,
    pub consistent: bool,
}

pub fn format_server_check(report: &ServerCheckReport) -> String {
    let mut output = String::new();
    let _ = writeln!(
        output,
        "{} {} (build {})",
        report.name, report.version, report.build_date
    );
    let _ = writeln!(output, "{:<20} {}", "health:", yes_no(report.ok));
    let _ = writeln!(output, "{:<20} {}", "media store:", report.media.status);
    let _ = writeln!(output, "{:<20} {}", "database:", report.database.status);
    match &report.database.migrations {
        Some(migrations) => {
            let _ = writeln!(
                output,
                "{:<20} {} (applied {}, pending {})",
                "migrations:", migrations.status, migrations.applied, migrations.pending
            );
        }
        None => {
            let _ = writeln!(output, "{:<20} -", "migrations:");
        }
    }

    let _ = writeln!(output);
    match &report.assets {
        Some(assets) => {
            let _ = writeln!(output, "assets:");
            let _ = writeln!(output, "  {:<20} {}", "total:", assets.total);
            let _ = writeln!(output, "  {:<20} {}", "complete:", assets.complete);
            let _ = writeln!(output, "  {:<20} {}", "pending:", assets.pending);
            let _ = writeln!(output, "  {:<20} {}", "downloading:", assets.downloading);
            let _ = writeln!(output, "  {:<20} {}", "failed:", assets.failed);
            let _ = writeln!(output, "  {:<20} {}", "missing:", assets.missing);
        }
        None => {
            let _ = writeln!(output, "{:<20} not configured", "assets:");
        }
    }

    let _ = writeln!(output);
    match &report.queue {
        Some(queue) => {
            let _ = writeln!(output, "queue:");
            let _ = writeln!(output, "  {:<20} {}", "pending:", queue.pending);
            let _ = writeln!(output, "  {:<20} {}", "failed:", queue.failed);
            let _ = writeln!(output, "  {:<20} {}", "missing:", queue.missing);
            let _ = writeln!(output, "  {:<20} {}", "due now:", queue.due);
            let _ = writeln!(
                output,
                "  {:<20} {}",
                "oldest retry:",
                queue.oldest_next_attempt_at.as_deref().unwrap_or("-")
            );
            let _ = writeln!(
                output,
                "  {:<20} {}",
                "last error:",
                queue.last_error.as_deref().unwrap_or("-")
            );
        }
        None => {
            let _ = writeln!(output, "{:<20} not configured", "queue:");
        }
    }

    let _ = writeln!(output);
    let _ = writeln!(output, "store:");
    let _ = writeln!(output, "  {:<20} {}", "tags:", report.store.tags);
    let _ = writeln!(output, "  {:<20} {}", "blob tags:", report.store.blob_tags);
    match (
        report.store.stored_blobs,
        report.store.complete_blobs,
        report.store.incomplete_blobs,
        report.store.total_bytes,
    ) {
        (Some(stored), Some(complete), Some(incomplete), Some(total)) => {
            let _ = writeln!(output, "  {:<20} {}", "stored blobs:", stored);
            let _ = writeln!(output, "  {:<20} {}", "complete:", complete);
            let _ = writeln!(output, "  {:<20} {}", "incomplete:", incomplete);
            let _ = writeln!(
                output,
                "  {:<20} {} bytes ({})",
                "total size:",
                total,
                format_size(total)
            );
        }
        _ => {
            let _ = writeln!(output, "  {:<20} not requested; use --deep", "blob scan:");
        }
    }

    let _ = writeln!(output);
    match &report.consistency {
        Some(consistency) => {
            let _ = writeln!(output, "consistency:");
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "database checked:",
                yes_no(consistency.database_checked)
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "complete assets:", consistency.complete_assets
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "complete assets missing:", consistency.complete_assets_missing_from_store
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "complete assets without tag:", consistency.complete_assets_without_blob_tag
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "size mismatches:", consistency.size_mismatches
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "blob tags missing from store:", consistency.blob_tags_missing_from_store
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "blob tags without asset:", consistency.blob_tags_without_asset
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "stored blobs without blob tag:", consistency.stored_blobs_without_blob_tag
            );
            let _ = writeln!(
                output,
                "  {:<34} {}",
                "consistent:",
                yes_no(consistency.consistent)
            );
        }
        None => {
            let _ = writeln!(output, "{:<20} not checked; use --deep", "consistency:");
        }
    }

    output
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests {
    use super::{
        format_server_check, Assets, Consistency, DatabaseView, MediaView, Migrations, Queue,
        ServerCheckReport, Store,
    };

    fn report() -> ServerCheckReport {
        ServerCheckReport {
            name: "aiqiezi-server".to_string(),
            version: "0.8.0".to_string(),
            build_date: "20261204000000".to_string(),
            ok: true,
            database: DatabaseView {
                status: "ok".to_string(),
                migrations: Some(Migrations {
                    status: "current".to_string(),
                    applied: 4,
                    pending: 0,
                }),
            },
            media: MediaView {
                status: "ok".to_string(),
            },
            assets: Some(Assets {
                total: 2,
                pending: 1,
                downloading: 0,
                complete: 1,
                failed: 0,
                missing: 0,
            }),
            queue: Some(Queue {
                pending: 1,
                failed: 0,
                missing: 0,
                due: 1,
                oldest_next_attempt_at: None,
                last_error: None,
            }),
            store: Store {
                tags: 2,
                blob_tags: 1,
                stored_blobs: Some(2),
                complete_blobs: Some(2),
                incomplete_blobs: Some(0),
                total_bytes: Some(2048),
            },
            consistency: Some(Consistency {
                database_checked: true,
                complete_assets: 1,
                complete_assets_missing_from_store: 0,
                complete_assets_without_blob_tag: 0,
                size_mismatches: 0,
                blob_tags_missing_from_store: 0,
                blob_tags_without_asset: 1,
                stored_blobs_without_blob_tag: 0,
                consistent: false,
            }),
        }
    }

    #[test]
    fn formats_full_server_check() {
        let output = format_server_check(&report());
        assert!(output.contains("health:"));
        assert!(output.contains("migrations:"));
        assert!(output.contains("2.0 KiB"));
        assert!(output
            .lines()
            .any(|line| line.contains("consistent:") && line.ends_with("no")));
    }
}
