/*
  crates/aiqiezi-cli/src/history.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

//! Client-local upload history, stored in `aiqiezi-client.sqlite`.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aiqiezi_client::config::create_private_dir;
use anyhow::{bail, Context};
use chrono::{DateTime, Utc};
use rusqlite::{params, params_from_iter, types::Value, Connection};
use serde::Serialize;

pub const HISTORY_DB_FILE: &str = "aiqiezi-client.sqlite";
const SCHEMA_VERSION: i64 = 1;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 500;

const SCHEMA: &str = r#"
create table if not exists imports (
    id integer primary key autoincrement,
    imported_at_ms integer not null,
    server_id text not null,
    client_id text not null,
    local_path text not null,
    remote_path text not null,
    kind text not null,
    content_hash text,
    size_bytes integer,
    action text,
    executed integer not null default 0,
    transferred integer not null default 0,
    check_only integer not null default 0,
    conflict_policy text not null,
    asset_id text,
    vfs_node_id text,
    existing_content_hash text,
    message text,
    source_created_at_ms integer,
    source_modified_at_ms integer
);

create index if not exists imports_imported_at_idx
on imports (imported_at_ms desc, id desc);

create index if not exists imports_hash_idx
on imports (content_hash);

create index if not exists imports_local_path_idx
on imports (local_path);

create index if not exists imports_remote_path_idx
on imports (remote_path);
"#;

pub struct HistoryStore {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct NewHistoryEntry {
    pub server_id: String,
    pub client_id: String,
    pub local_path: String,
    pub remote_path: String,
    pub kind: String,
    pub content_hash: Option<String>,
    pub size_bytes: Option<u64>,
    pub action: Option<String>,
    pub executed: bool,
    pub transferred: bool,
    pub check_only: bool,
    pub conflict_policy: String,
    pub asset_id: Option<String>,
    pub vfs_node_id: Option<String>,
    pub existing_content_hash: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub imported_at: String,
    pub server_id: String,
    pub client_id: String,
    pub local_path: String,
    pub remote_path: String,
    pub kind: String,
    pub content_hash: Option<String>,
    pub size_bytes: Option<u64>,
    pub action: Option<String>,
    pub executed: bool,
    pub transferred: bool,
    pub check_only: bool,
    pub conflict_policy: String,
    pub asset_id: Option<String>,
    pub vfs_node_id: Option<String>,
    pub existing_content_hash: Option<String>,
    pub message: Option<String>,
    pub source_created_at: Option<String>,
    pub source_modified_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HistoryQuery {
    pub limit: usize,
    pub before_id: Option<i64>,
    pub local_path: Option<String>,
    pub remote_path: Option<String>,
    pub content_hash: Option<String>,
    pub action: Option<String>,
    pub include_checks: bool,
    pub since_ms: Option<i64>,
    pub until_ms: Option<i64>,
}

impl Default for HistoryQuery {
    fn default() -> Self {
        Self {
            limit: DEFAULT_LIMIT,
            before_id: None,
            local_path: None,
            remote_path: None,
            content_hash: None,
            action: None,
            include_checks: false,
            since_ms: None,
            until_ms: None,
        }
    }
}

impl HistoryStore {
    pub fn open(data_dir: &Path) -> anyhow::Result<Self> {
        create_private_dir(data_dir)?;
        let path = data_dir.join(HISTORY_DB_FILE);
        let conn = Connection::open(&path)
            .with_context(|| format!("open history database {}", path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
                .with_context(|| format!("set permissions on {}", path.display()))?;
        }

        conn.busy_timeout(Duration::from_secs(5))
            .context("set history database busy timeout")?;
        conn.execute_batch(
            "pragma journal_mode = wal; pragma synchronous = normal; pragma foreign_keys = on;",
        )
        .context("configure history database")?;

        let version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .context("read history database version")?;
        match version {
            0 => {
                conn.execute_batch(SCHEMA)
                    .context("create history database schema")?;
                conn.pragma_update(None, "user_version", SCHEMA_VERSION)
                    .context("set history database version")?;
            }
            SCHEMA_VERSION => {}
            other => bail!("unsupported history database version {other}"),
        }

        Ok(Self { conn })
    }

    pub fn record(&self, entry: &NewHistoryEntry) -> anyhow::Result<()> {
        let imported_at_ms = now_ms();
        let (source_created_at_ms, source_modified_at_ms) = if entry.kind == "file" {
            source_times(&entry.local_path)
        } else {
            (None, None)
        };
        let size_bytes = entry.size_bytes.and_then(|size| i64::try_from(size).ok());
        self.conn
            .execute(
                "insert into imports (
                    imported_at_ms, server_id, client_id,
                    local_path, remote_path, kind,
                    content_hash, size_bytes, action, executed, transferred,
                    check_only, conflict_policy, asset_id, vfs_node_id,
                    existing_content_hash, message,
                    source_created_at_ms, source_modified_at_ms
                 ) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                           ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                params![
                    imported_at_ms,
                    entry.server_id,
                    entry.client_id,
                    entry.local_path,
                    entry.remote_path,
                    entry.kind,
                    entry.content_hash,
                    size_bytes,
                    entry.action,
                    entry.executed as i64,
                    entry.transferred as i64,
                    entry.check_only as i64,
                    entry.conflict_policy,
                    entry.asset_id,
                    entry.vfs_node_id,
                    entry.existing_content_hash,
                    entry.message,
                    source_created_at_ms,
                    source_modified_at_ms,
                ],
            )
            .context("insert upload history entry")?;
        Ok(())
    }

    pub fn list(&self, query: &HistoryQuery) -> anyhow::Result<Vec<HistoryEntry>> {
        let mut sql = String::from(
            "select id, imported_at_ms, server_id, client_id,
                    local_path, remote_path, kind, content_hash, size_bytes,
                    action, executed, transferred, check_only, conflict_policy,
                    asset_id, vfs_node_id, existing_content_hash, message,
                    source_created_at_ms, source_modified_at_ms
             from imports
             where 1 = 1",
        );
        let mut values: Vec<Value> = Vec::new();

        if !query.include_checks {
            sql.push_str(" and check_only = 0");
        }
        if let Some(before_id) = query.before_id {
            sql.push_str(" and id < ?");
            values.push(Value::Integer(before_id));
        }
        if let Some(path) = &query.local_path {
            sql.push_str(" and instr(local_path, ?) > 0");
            values.push(Value::Text(path.clone()));
        }
        if let Some(path) = &query.remote_path {
            sql.push_str(" and instr(remote_path, ?) > 0");
            values.push(Value::Text(path.clone()));
        }
        if let Some(hash) = &query.content_hash {
            sql.push_str(" and content_hash = ?");
            values.push(Value::Text(hash.to_ascii_lowercase()));
        }
        if let Some(action) = &query.action {
            sql.push_str(" and action = ?");
            values.push(Value::Text(action.clone()));
        }
        if let Some(since) = query.since_ms {
            sql.push_str(" and imported_at_ms >= ?");
            values.push(Value::Integer(since));
        }
        if let Some(until) = query.until_ms {
            sql.push_str(" and imported_at_ms <= ?");
            values.push(Value::Integer(until));
        }

        sql.push_str(" order by id desc limit ?");
        values.push(Value::Integer(query.limit.clamp(1, MAX_LIMIT) as i64));

        let mut statement = self
            .conn
            .prepare(&sql)
            .context("prepare upload history query")?;
        let rows = statement
            .query_map(params_from_iter(values), |row| {
                let id: i64 = row.get(0)?;
                let imported_at_ms: i64 = row.get(1)?;
                let source_created_at_ms: Option<i64> = row.get(18)?;
                let source_modified_at_ms: Option<i64> = row.get(19)?;
                let size_bytes: Option<i64> = row.get(8)?;
                Ok(HistoryEntry {
                    id,
                    imported_at: format_ms(imported_at_ms)
                        .unwrap_or_else(|| imported_at_ms.to_string()),
                    server_id: row.get(2)?,
                    client_id: row.get(3)?,
                    local_path: row.get(4)?,
                    remote_path: row.get(5)?,
                    kind: row.get(6)?,
                    content_hash: row.get(7)?,
                    size_bytes: size_bytes.and_then(|size| u64::try_from(size).ok()),
                    action: row.get(9)?,
                    executed: row.get::<_, i64>(10)? != 0,
                    transferred: row.get::<_, i64>(11)? != 0,
                    check_only: row.get::<_, i64>(12)? != 0,
                    conflict_policy: row.get(13)?,
                    asset_id: row.get(14)?,
                    vfs_node_id: row.get(15)?,
                    existing_content_hash: row.get(16)?,
                    message: row.get(17)?,
                    source_created_at: source_created_at_ms.and_then(format_ms),
                    source_modified_at: source_modified_at_ms.and_then(format_ms),
                })
            })
            .context("query upload history")?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.context("read upload history entry")?);
        }
        Ok(entries)
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

fn system_time_ms(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
}

fn source_times(path: &str) -> (Option<i64>, Option<i64>) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return (None, None);
    };
    (
        metadata.created().ok().and_then(system_time_ms),
        metadata.modified().ok().and_then(system_time_ms),
    )
}

fn format_ms(value: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp_millis(value).map(|time| time.to_rfc3339())
}

#[cfg(test)]
mod tests {
    use super::{HistoryQuery, HistoryStore, NewHistoryEntry};

    fn entry(local_path: &str, hash: &str) -> NewHistoryEntry {
        NewHistoryEntry {
            server_id: "server".to_string(),
            client_id: "client".to_string(),
            local_path: local_path.to_string(),
            remote_path: "/photo.jpg".to_string(),
            kind: "file".to_string(),
            content_hash: Some(hash.to_string()),
            size_bytes: Some(123),
            action: Some("queued".to_string()),
            executed: true,
            transferred: false,
            check_only: false,
            conflict_policy: "error".to_string(),
            asset_id: Some("asset".to_string()),
            vfs_node_id: Some("node".to_string()),
            existing_content_hash: None,
            message: None,
        }
    }

    #[test]
    fn records_and_lists_history() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::open(dir.path()).unwrap();
        store.record(&entry("/tmp/a.jpg", "aa")).unwrap();

        let entries = store.list(&HistoryQuery::default()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].local_path, "/tmp/a.jpg");
        assert_eq!(entries[0].content_hash.as_deref(), Some("aa"));
        assert!(entries[0].executed);
        assert!(!entries[0].transferred);

        let filtered = store
            .list(&HistoryQuery {
                local_path: Some("a.jpg".to_string()),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(filtered.len(), 1);

        let missing = store
            .list(&HistoryQuery {
                local_path: Some("b.jpg".to_string()),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert!(missing.is_empty());
    }

    #[test]
    fn check_only_entries_are_hidden_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::open(dir.path()).unwrap();
        let mut check = entry("/tmp/check.jpg", "bb");
        check.check_only = true;
        store.record(&check).unwrap();

        assert!(store.list(&HistoryQuery::default()).unwrap().is_empty());
        assert_eq!(
            store
                .list(&HistoryQuery {
                    include_checks: true,
                    ..HistoryQuery::default()
                })
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn entries_are_newest_first_and_paginate_by_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::open(dir.path()).unwrap();
        for index in 0..3 {
            store
                .record(&entry(&format!("/tmp/{index}.jpg"), "cc"))
                .unwrap();
        }

        let first = store
            .list(&HistoryQuery {
                limit: 2,
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(first.len(), 2);
        let next = store
            .list(&HistoryQuery {
                limit: 2,
                before_id: Some(first[1].id),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(next.len(), 1);
    }
}
