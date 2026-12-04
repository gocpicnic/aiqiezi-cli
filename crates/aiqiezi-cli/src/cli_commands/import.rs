/*
  crates/aiqiezi-cli/src/cli_commands/import.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use aiqiezi_client::aiqiezi_proto::{
    error_codes, ImportAction, Request, Response, PROTOCOL_VERSION,
};
use aiqiezi_client::import::{ImportEntry, ImportProgressEvent, ImportSummary};
use aiqiezi_client::{local, ClientConfig};
use anyhow::Context;
use serde_json::json;

use crate::cli::ImportConflictPolicy;

use super::{local_request, print_response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    Json,
    Human,
    Plain,
}

#[allow(clippy::too_many_arguments)]
pub async fn run(
    config: &ClientConfig,
    path: PathBuf,
    remote_path: Option<String>,
    check: bool,
    on_conflict: ImportConflictPolicy,
    human: bool,
    plain: bool,
    json: bool,
) -> anyhow::Result<()> {
    let absolute = std::fs::canonicalize(&path)
        .with_context(|| format!("resolve local path {}", path.display()))?;
    let absolute = absolute.to_str().context("local path is not valid UTF-8")?;
    let mode = output_mode(json, human, plain);
    let params = json!({
        "path": absolute,
        "remote_path": remote_path,
        "check": check,
        "conflict_policy": conflict_policy_name(on_conflict),
    });

    let stream_request = Request {
        version: PROTOCOL_VERSION,
        request_id: Some(format!("cli-{}-import", std::process::id())),
        command: "import-stream".to_string(),
        params: params.clone(),
    };
    let mut streamed_entries = false;
    let response = local::request_stream(&config.socket_path, &stream_request, |event| {
        if !matches!(mode, OutputMode::Json) {
            if let ImportProgressEvent::EntryFinished { entry, .. } = event {
                print_entry(&entry, check, mode);
                streamed_entries = true;
            }
        }
    })
    .await
    .context("send streaming import request")?;

    if response
        .error
        .as_ref()
        .is_some_and(|error| error.code == error_codes::UNKNOWN_COMMAND)
    {
        // Older daemons do not implement import-stream.
        let response = local_request(config, "import", params).await?;
        return handle_response(response, mode, check, false);
    }

    handle_response(response, mode, check, streamed_entries)
}

fn handle_response(
    response: Response,
    mode: OutputMode,
    check: bool,
    entries_printed: bool,
) -> anyhow::Result<()> {
    if let Some(error) = response.error.clone() {
        if mode == OutputMode::Json {
            print_response(&response)?;
        }
        anyhow::bail!("{}: {}", error.code, error.message);
    }

    let data = response
        .data
        .clone()
        .context("import response has no data")?;
    let summary: ImportSummary = serde_json::from_value(data).context("parse import summary")?;

    match mode {
        OutputMode::Json => print_response(&response)?,
        OutputMode::Human => {
            if !entries_printed {
                for entry in &summary.entries {
                    print_human_entry(entry, check);
                }
            }
            print_human_totals(&summary);
        }
        OutputMode::Plain => {
            if !entries_printed {
                for entry in &summary.entries {
                    print_plain_entry(entry, check);
                }
            }
        }
    }

    if !summary.ok {
        anyhow::bail!("import completed with conflicts or errors");
    }
    Ok(())
}

fn print_entry(entry: &ImportEntry, check: bool, mode: OutputMode) {
    match mode {
        OutputMode::Human => print_human_entry(entry, check),
        OutputMode::Plain => print_plain_entry(entry, check),
        OutputMode::Json => {}
    }
}

fn print_human_entry(entry: &ImportEntry, check: bool) {
    let label = action_label(entry, check);
    let hash = entry.content_hash.as_deref().unwrap_or("-");
    let mut line = format!("{label:<10} {hash} {}", entry.path);
    if let Some(size) = entry.size_bytes {
        line.push_str(&format!("  ({})", format_size(size)));
    }
    if let Some(existing) = &entry.existing_content_hash {
        if entry.action == Some(ImportAction::Conflict) {
            line.push_str(&format!("  existing={existing}"));
        }
    }
    if let Some(original) = &entry.renamed_from {
        line.push_str(&format!("  renamed from {original}"));
    }
    if let Some(message) = &entry.message {
        line.push_str(&format!("  {message}"));
    }
    println!("{line}");
    flush_stdout();
}

fn print_plain_entry(entry: &ImportEntry, check: bool) {
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}",
        plain_action(entry, check),
        tsv_field(entry.content_hash.as_deref().unwrap_or("")),
        tsv_field(entry.existing_content_hash.as_deref().unwrap_or("")),
        tsv_field(entry.renamed_from.as_deref().unwrap_or("")),
        tsv_field(&entry.path),
        entry
            .size_bytes
            .map(|size| size.to_string())
            .unwrap_or_default(),
        tsv_field(entry.message.as_deref().unwrap_or("")),
    );
    flush_stdout();
}

fn flush_stdout() {
    let _ = std::io::stdout().flush();
}

fn print_human_totals(summary: &ImportSummary) {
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

fn output_mode(json: bool, human: bool, plain: bool) -> OutputMode {
    if json {
        return OutputMode::Json;
    }
    if human {
        return OutputMode::Human;
    }
    if plain {
        return OutputMode::Plain;
    }
    if std::io::stdout().is_terminal() {
        OutputMode::Human
    } else {
        OutputMode::Plain
    }
}

fn conflict_policy_name(policy: ImportConflictPolicy) -> &'static str {
    match policy {
        ImportConflictPolicy::Error => "error",
        ImportConflictPolicy::Skip => "skip",
        ImportConflictPolicy::Rename => "rename",
    }
}

fn tsv_field(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], " ")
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

fn plain_action(entry: &ImportEntry, check: bool) -> &'static str {
    match entry.action {
        Some(ImportAction::Queued | ImportAction::Upload) if check => "queue?",
        Some(ImportAction::Queued | ImportAction::Upload) => "queued",
        Some(ImportAction::Register) if check => "register?",
        Some(ImportAction::Register) => "register",
        Some(ImportAction::Skip) => "skip",
        Some(ImportAction::Create) if check => "mkdir?",
        Some(ImportAction::Create) => "mkdir",
        Some(ImportAction::Conflict) => "conflict",
        Some(ImportAction::ParentMissing) => "parent_missing",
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

#[cfg(test)]
mod tests {
    use super::{tsv_field, ImportConflictPolicy};

    #[test]
    fn conflict_policy_names_are_stable() {
        assert_eq!(
            super::conflict_policy_name(ImportConflictPolicy::Error),
            "error"
        );
        assert_eq!(
            super::conflict_policy_name(ImportConflictPolicy::Skip),
            "skip"
        );
        assert_eq!(
            super::conflict_policy_name(ImportConflictPolicy::Rename),
            "rename"
        );
    }

    #[test]
    fn tsv_fields_escape_separators() {
        assert_eq!(tsv_field("a\tb\nc\rd"), "a b c d");
    }
}
