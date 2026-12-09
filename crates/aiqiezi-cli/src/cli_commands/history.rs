/*
  crates/aiqiezi-cli/src/cli_commands/history.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

use std::io::Write;

use aiqiezi_client::ClientConfig;
use anyhow::bail;
use chrono::DateTime;

use crate::cli::HistoryArgs;
use crate::history::{HistoryEntry, HistoryQuery, HistoryStore};

const MAX_LIMIT: usize = 500;

pub async fn run(config: &ClientConfig, args: HistoryArgs, json: bool) -> anyhow::Result<()> {
    let limit = args.limit.clamp(1, MAX_LIMIT);
    let query = HistoryQuery {
        limit,
        before_id: args.before,
        local_path: args.local_path,
        remote_path: args.remote_path,
        content_hash: args.hash,
        action: args.action,
        include_checks: args.include_check,
        since_ms: args.since.as_deref().map(parse_time).transpose()?,
        until_ms: args.until.as_deref().map(parse_time).transpose()?,
    };
    let store = HistoryStore::open(&config.data_dir)?;
    let entries = store.list(&query)?;
    let next_before = if entries.len() >= limit {
        entries.last().map(|entry| entry.id)
    } else {
        None
    };

    if json {
        let value = serde_json::json!({
            "entries": entries,
            "next_before": next_before,
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else if args.plain {
        let stdout = std::io::stdout();
        let mut output = stdout.lock();
        for entry in &entries {
            writeln!(
                output,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                entry.imported_at,
                entry.action.as_deref().unwrap_or("error"),
                entry.kind,
                entry.size_bytes.unwrap_or(0),
                entry.local_path,
                entry.remote_path,
                entry.content_hash.as_deref().unwrap_or("-"),
                entry.check_only
            )?;
        }
    } else if !args.human {
        let value = serde_json::json!({
            "entries": entries,
            "next_before": next_before,
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else if entries.is_empty() {
        println!("no upload history");
    } else {
        print_human(&entries)?;
    }

    Ok(())
}

fn print_human(entries: &[HistoryEntry]) -> anyhow::Result<()> {
    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    writeln!(
        output,
        "{:<24} {:<18} {:>10}  {:<48}  remote path",
        "imported", "action", "size", "local path"
    )?;
    for entry in entries {
        let action = entry.action.as_deref().unwrap_or("error");
        let action = if entry.check_only {
            format!("{action} (check)")
        } else {
            action.to_string()
        };
        writeln!(
            output,
            "{:<24} {:<18} {:>10}  {:<48}  {}",
            entry.imported_at,
            action,
            format_size(entry.size_bytes.unwrap_or(0)),
            shorten(&entry.local_path, 48),
            entry.remote_path
        )?;
        if let Some(hash) = &entry.content_hash {
            writeln!(output, "  hash {hash}")?;
        }
        if let Some(source_modified) = &entry.source_modified_at {
            writeln!(output, "  source modified {source_modified}")?;
        }
        if let Some(message) = &entry.message {
            writeln!(output, "  {message}")?;
        }
    }
    Ok(())
}

fn parse_time(value: &str) -> anyhow::Result<i64> {
    match DateTime::parse_from_rfc3339(value) {
        Ok(time) => Ok(time.timestamp_millis()),
        Err(_) => {
            bail!("invalid time {value:?}; expected RFC 3339, for example 2026-12-09T15:00:00Z")
        }
    }
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn shorten(value: &str, width: usize) -> String {
    let characters = value.chars().count();
    if characters <= width {
        return value.to_string();
    }
    let prefix: String = value.chars().take(width.saturating_sub(3)).collect();
    format!("{prefix}...")
}

#[cfg(test)]
mod tests {
    use super::{format_size, parse_time, shorten};

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1.0 KiB");
        assert_eq!(format_size(1024 * 1024), "1.0 MiB");
    }

    #[test]
    fn parses_rfc3339_times() {
        assert_eq!(
            parse_time("2026-12-09T00:00:00Z").unwrap(),
            1_796_774_400_000
        );
        assert!(parse_time("2026-12-09").is_err());
    }

    #[test]
    fn shortens_long_paths() {
        assert_eq!(shorten("/tmp/a.jpg", 48), "/tmp/a.jpg");
        let value = shorten("/tmp/this/is/a/very/long/path/that/does/not/fit.jpg", 20);
        assert!(value.ends_with("..."));
        assert_eq!(value.chars().count(), 20);
    }
}
