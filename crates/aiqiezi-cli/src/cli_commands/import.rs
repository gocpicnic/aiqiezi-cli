/*
  crates/aiqiezi-cli/src/cli_commands/import.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::path::PathBuf;

use aiqiezi_client::aiqiezi_proto::ImportAction;
use aiqiezi_client::import::{ImportEntry, ImportSummary};
use aiqiezi_client::ClientConfig;
use anyhow::Context;
use serde_json::json;

use super::local_request;

pub async fn run(
    config: &ClientConfig,
    path: PathBuf,
    remote_path: Option<String>,
    check: bool,
    json: bool,
) -> anyhow::Result<()> {
    let absolute = std::fs::canonicalize(&path)
        .with_context(|| format!("resolve local path {}", path.display()))?;
    let absolute = absolute.to_str().context("local path is not valid UTF-8")?;

    let response = local_request(
        config,
        "import",
        json!({
            "path": absolute,
            "remote_path": remote_path,
            "check": check,
        }),
    )
    .await?;

    if let Some(error) = response.error.clone() {
        anyhow::bail!("{}: {}", error.code, error.message);
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&response)?);
    }

    let data = response.data.context("import response has no data")?;
    let summary: ImportSummary = serde_json::from_value(data).context("parse import summary")?;

    if !json {
        print_summary(&summary);
    }

    if !summary.ok {
        anyhow::bail!("import completed with conflicts or errors");
    }
    Ok(())
}

fn print_summary(summary: &ImportSummary) {
    for entry in &summary.entries {
        let label = action_label(entry, summary.check);
        let mut line = format!("{label:<10} {}", entry.path);
        if let Some(size) = entry.size_bytes {
            line.push_str(&format!("  ({})", format_size(size)));
        }
        if let Some(message) = &entry.message {
            line.push_str(&format!("  {message}"));
        }
        println!("{line}");
    }

    let counts = &summary.counts;
    if summary.check {
        println!(
            "summary: would queue {}, would register {}, skip {}, mkdir {}, conflicts {}, errors {}",
            counts.queued,
            counts.registered,
            counts.skipped,
            counts.folders_created,
            counts.conflicts,
            counts.errors
        );
    } else {
        println!(
            "summary: queued {}, registered {}, skipped {}, folders created {}, conflicts {}, errors {}",
            counts.queued,
            counts.registered,
            counts.skipped,
            counts.folders_created,
            counts.conflicts,
            counts.errors
        );
        if counts.queued > 0 {
            println!(
                "note: keep the aiqiezi daemon running until the server finishes downloading queued files"
            );
        }
    }
}

fn action_label(entry: &ImportEntry, check: bool) -> &'static str {
    match entry.action {
        Some(ImportAction::Queued | ImportAction::Upload) if check => "queue?",
        Some(ImportAction::Queued | ImportAction::Upload) => "queued",
        Some(ImportAction::Register) if check => "register?",
        Some(ImportAction::Register) => "register",
        Some(ImportAction::Skip) => "skip",
        Some(ImportAction::Create) if check => "mkdir?",
        Some(ImportAction::Create) => "mkdir",
        Some(ImportAction::Conflict) => "conflict",
        Some(ImportAction::ParentMissing) => "parent-missing",
        None => "error",
    }
}

fn format_size(size: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    const GIB: u64 = 1024 * MIB;

    if size >= GIB {
        format!("{:.1} GiB", size as f64 / GIB as f64)
    } else if size >= MIB {
        format!("{:.1} MiB", size as f64 / MIB as f64)
    } else if size >= KIB {
        format!("{:.1} KiB", size as f64 / KIB as f64)
    } else {
        format!("{size} B")
    }
}
