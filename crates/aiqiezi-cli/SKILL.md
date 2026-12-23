---
name: aiqiezi
description: Use the aiqiezi CLI to inspect and manage an aiqiezi-server photo/video archive through a local client daemon.
allowed-tools: Bash(aiqiezi:*) Bash(printf:*) Bash(nohup:*)
---

<!--
  crates/aiqiezi-cli/SKILL.md
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
-->

# aiqiezi CLI

Use this skill when the user asks to inspect or manage an aiqiezi-server archive
from a terminal or agent environment.

Install it by copying this file to your agent's skills directory, for example:

```text
.opencode/skills/aiqiezi/SKILL.md
```

## Prerequisites

- `aiqiezi` is installed and on `PATH`.
- The user has the aiqiezi-server EndpointId.
- The local client daemon is running, or the user asks you to start it.
- Enrollment requires the aiqiezi-server bootstrap password from the user.

The client uses its persistent iroh key as its identity. There is no session
token and no endpoint ticket.

## Safety rules

- Never put passwords in command arguments, environment variables, logs, or
  chat output.
- Read passwords only through `--password-stdin`.
- Do not ask for or print the client secret key.
- Do not edit `config/client.json` or `key_data/secret_key.bin` directly.
- Use `aiqiezi start <server-endpoint-id>` on first start, or
  `aiqiezi set-server` to change the aiqiezi-server EndpointId.
- Do not run `aiqiezi change-password` unless the user explicitly asks.
- Do not run `aiqiezi stop` unless the user asks.
- Do not start the daemon in the foreground from an agent; it blocks.
- Treat the client secret key as a credential. A stolen key keeps that
  EndpointId's access until the aiqiezi-server administrator disables it.
- The aiqiezi-server EndpointId is public; the client key is secret.

## Daemon lifecycle

Check whether the daemon is already running:

```bash
aiqiezi status --json
```

If it is not running, start it in the background. Pass the aiqiezi-server
EndpointId on first start:

```bash
nohup aiqiezi start <server-endpoint-id> \
  >>"${AIQIEZI_DATA_DIR:-./data}/client.log" 2>&1 &
```

If the EndpointId is already saved, omit the argument:

```bash
nohup aiqiezi start >>"${AIQIEZI_DATA_DIR:-./data}/client.log" 2>&1 &
```

Windows PowerShell:

```powershell
Start-Process aiqiezi -ArgumentList "start <server-endpoint-id>" -WindowStyle Hidden
```

Then poll `aiqiezi status --json` until it succeeds. Do not run `aiqiezi start`
without backgrounding it. If no EndpointId is configured, `start` exits and
prints instructions instead of starting.

## Configuration

The aiqiezi-server EndpointId is stored in:

```text
<AIQIEZI_DATA_DIR>/config/client.json
```

Set it on first start:

```bash
aiqiezi start <server-endpoint-id>
```

Or save it without starting:

```bash
aiqiezi set-server <server-endpoint-id> --json
```

Do not edit the file manually. There is no endpoint ticket.

Optional daemon endpoint deployment variables:

```text
AIQIEZI_RELAY_URL      # custom iroh relay URL
AIQIEZI_RELAY_TOKEN    # secret custom relay token; never log it
AIQIEZI_DNS_SERVER     # custom Pkarr/DNS discovery server
AIQIEZI_BIND_ADDR      # local iroh UDP bind address, IP:port
```

Unset values use the default N0 relay and DNS discovery with mDNS enabled. When
the server uses a custom relay or DNS server, configure the client with
compatible values before starting the daemon.

## First enrollment

The first login uses the aiqiezi-server bootstrap password and must be followed
by a password change.

```bash
# One password line on stdin
printf '%s\n' '<bootstrap-password>' | aiqiezi login --password-stdin
```

This is expected to exit nonzero with `password_change_required`; it does not
enroll the client yet.

```bash
# Three lines: old password, new password, confirmation
printf '%s\n%s\n%s\n' \
  '<bootstrap-password>' '<new-password>' '<new-password>' \
  | aiqiezi change-password --password-stdin
```

The password change enrolls the client EndpointId in the aiqiezi-server whitelist.

Later logins:

```bash
printf '%s\n' '<password>' | aiqiezi login --password-stdin
```

## Commands

```text
aiqiezi start [<server-endpoint-id>]
aiqiezi stop
aiqiezi status
aiqiezi reconnect
aiqiezi whoami
aiqiezi set-server <endpoint-id>
aiqiezi login [--password-stdin]
aiqiezi change-password [--password-stdin]
aiqiezi server-info
aiqiezi backendping [--timeout 10] [--count 0] [--interval 1]
aiqiezi import <path> [--remote-path <vfs-path>] [--check]
             [--on-conflict error|skip|rename] [--human|--plain] [--json]
aiqiezi history [--limit 50] [--before ID] [--local-path TEXT]
                [--remote-path TEXT] [--hash HASH] [--action ACTION]
                [--include-check] [--since RFC3339] [--until RFC3339]
                [--human|--plain] [--json]
aiqiezi media-status [--deep] [--human] [--strict]
aiqiezi vfs-ls [path] [--limit 200] [--cursor NAME] [--human]
aiqiezi vfs-tree [path] [--depth 3] [--dirs-only] [--max-nodes 5000] [--human] [--ascii]
aiqiezi vfs-stat <path> [--human]
aiqiezi vfs-count [path] [--human]
```

`--json` is a global flag accepted by every command. Socket commands already
print the JSON response envelope.

`import` accepts a file or directory. It hashes files locally, asks the server
to queue the content and path, and returns without waiting for the transfer.
The server downloads queued content in the background from the whitelisted
clients. Keep the client daemon running and the source file unchanged until
the server finishes. `--check` previews the decision without queueing content
or writing metadata.

Default remote paths are `/<filename>` for a file and `/<directory>/...` for a
directory. `--remote-path` overrides the destination. Re-running an import is
idempotent.

`--on-conflict rename` keeps the existing path and imports different content at
a free sibling name such as `/Pictures/a (1).jpg`. The default policy is
`error`; `skip` keeps the existing path and skips the new content.

Human and plain modes print one entry as soon as it finishes, so a large
directory import shows progress continuously. JSON mode prints only the final
envelope.

Import entries include the full BLAKE3 `content_hash`. Conflicts include
`existing_content_hash`; renamed entries include `renamed_from`. Use `--plain`
for tab-separated rows and `--json` for the response envelope.

The daemon also records every import entry in a client-local SQLite history at
`<AIQIEZI_DATA_DIR>/aiqiezi-client.sqlite`. The full local source path is
stored only there and is never sent to the server. Check-only entries are
recorded but hidden by default.

`aiqiezi history` reads that history newest first. JSON is the default; add
`--human` or `--plain` for text. Filter with `--local-path`, `--remote-path`,
`--hash`, `--action`, `--since`, `--until`, and `--include-check`. Use
`--limit` and `--before` (the previous page's `next_before`) to paginate.

`backendping` tests the client daemon → server connection. Use
`--count 1 --json` for a single machine-readable result; the JSON envelope's
`data` contains `server_id`, `connect_ms`, `latency_ms`, and `transport`.
Without `--count`, it pings forever.

`media-status` reports database, media-store, queue, and consistency health.
JSON is the default. `--deep` performs the blob/asset consistency scan;
`--human` prints the detailed operator report; `--strict` exits nonzero when
the server reports a problem or the deep scan finds an inconsistency.

`vfs-ls`, `vfs-tree`, `vfs-stat`, and `vfs-count` read the VFS. JSON is the
default; add `--human` for p2p-style listings and Linux `tree` output.
`vfs-tree --human --ascii` uses ASCII tree characters. `vfs-ls` supports
`--limit` and `--cursor`; `vfs-tree` supports `--depth`, `--dirs-only`, and
`--max-nodes`.

## JSON output

Most commands print the shared response envelope:

```json
{
  "version": 2,
  "request_id": "cli-123",
  "ok": true,
  "data": {}
}
```

Errors use:

```json
{
  "version": 2,
  "request_id": "cli-123",
  "ok": false,
  "error": {
    "code": "invalid_credentials",
    "message": "invalid password"
  }
}
```

`aiqiezi whoami --json` prints:

```json
{"endpoint_id":"<client-endpoint-id>"}
```

`aiqiezi status --json` returns data containing:

```text
client_id      client EndpointId
server_id      configured aiqiezi-server EndpointId, or null
uptime_secs    daemon uptime
version        CLI version and build date
socket         local socket path
```

`aiqiezi import --json` returns data containing:

```text
root           remote VFS root that was imported
check          true when --check was used
ok             false when any entry is a conflict or error
entries        per-entry path, local_path, kind, action, executed,
               transferred, IDs, hashes, renamed_from, size, message
counts         queued, registered, skipped, folders_created,
               conflicts, errors
```

`aiqiezi history --json` returns `entries` and `next_before`. Each entry has
`id`, `imported_at`, `server_id`, `client_id`, `local_path`, `remote_path`,
`kind`, `content_hash`, `size_bytes`, `action`, `executed`, `transferred`,
`check_only`, `conflict_policy`, optional `asset_id`, `vfs_node_id`,
`existing_content_hash`, `message`, `source_created_at`, and
`source_modified_at`.

`aiqiezi media-status` returns server `version`, `build_date`, `ok`, `deep`,
`checks`, `database`, `media`, `assets`, `queue`, `store`, and `consistency`.
`consistency` is null unless `--deep` is used.

`aiqiezi vfs-ls` returns `path`, `entries`, `next_cursor`, and `truncated`.
`vfs-tree` returns `path`, `max_depth`, `dirs_only`, `entries`, and
`truncated`. `vfs-stat` returns one VFS entry. `vfs-count` returns `path`,
`folders`, `files`, and `total_bytes`.

## Error codes

```text
password_change_required   bootstrap password must be changed
invalid_credentials        wrong password
weak_password              new password does not meet policy
password_unchanged         new password equals old password
rate_limited               too many failed attempts; retry later
auth_unavailable           aiqiezi-server EndpointId is not configured
invalid_request            missing or malformed parameters
unknown_command            unsupported local command
internal                   backend or local operation failed
```

Exit code `0` means the command completed successfully. Exit code `1` means the
command failed, including `password_change_required` on first login.

## Common tasks

Show client identity:

```bash
aiqiezi whoami
aiqiezi whoami --json
```

Show aiqiezi-server configuration and daemon state:

```bash
aiqiezi status --json
```

Request backend information after enrollment:

```bash
aiqiezi server-info --json
```

Check backend connectivity once:

```bash
aiqiezi backendping --count 1 --json
```

Change the aiqiezi-server EndpointId:

```bash
aiqiezi set-server <server-endpoint-id> --json
```

Import a file:

```bash
aiqiezi import ~/Pictures/IMG_0001.jpg
aiqiezi import ~/Pictures/IMG_0001.jpg --check
aiqiezi import ~/Pictures/IMG_0001.jpg --json
```

Import a directory:

```bash
aiqiezi import ~/Pictures/2024
aiqiezi import ~/Pictures/2024 --remote-path /photos/2024
aiqiezi import ~/Pictures/2024 --on-conflict rename --human
aiqiezi import ~/Pictures/2024 --plain
```

Inspect local upload history:

```bash
aiqiezi history --human
aiqiezi history --limit 20 --json
aiqiezi history --local-path 2024 --human
aiqiezi history --hash <content-hash> --include-check --json
```

Check server media health:

```bash
aiqiezi media-status --deep
aiqiezi media-status --deep --human
aiqiezi media-status --deep --strict
```

Inspect the VFS:

```bash
aiqiezi vfs-ls /
aiqiezi vfs-ls /2024 --limit 50
aiqiezi vfs-ls /2024 --human
aiqiezi vfs-tree / --human --depth 3
aiqiezi vfs-tree / --human --ascii
aiqiezi vfs-stat /2024/photo.jpg --human
aiqiezi vfs-count /
```

The import summary counts queued, registered, skipped, folder-created,
conflict, and error entries. Exit code is nonzero when any entry is a conflict
or error. `queued` means the server accepted the metadata and will download
the content later; it does not mean the server has the file yet.

## Troubleshooting

- `client daemon is not running`: start the daemon in the background and poll
  `aiqiezi status`.
- `client key not found`: start the daemon once to create the persistent key.
- `auth_unavailable`: confirm the saved aiqiezi-server EndpointId, or change it
  with `aiqiezi set-server <server-endpoint-id>`.
- `aiqiezi-server EndpointId is not configured`: restart the daemon with
  `aiqiezi start <server-endpoint-id>` or run `aiqiezi set-server` first.
- `password_change_required`: run `aiqiezi change-password --password-stdin`.
- `rate_limited`: wait for the reported retry period.
- `invalid_credentials`: verify the password with the user; do not print it.
- aiqiezi-server connection failures: confirm the aiqiezi-server EndpointId
  and that the client is whitelisted on aiqiezi-server. When a custom relay or
  DNS server is configured, confirm the client and server use compatible
  `AIQIEZI_RELAY_URL`, `AIQIEZI_RELAY_TOKEN`, and `AIQIEZI_DNS_SERVER` values;
  check the daemon log for invalid URL warnings.
- timeouts after sleep or a network change: run `aiqiezi reconnect`; read-only
  requests also retry once after refreshing iroh network state.
- import progress or errors: read
  `<AIQIEZI_DATA_DIR>/logs/aiqiezi-client.YYYY-MM-DD.log`. The log records each
  import entry, hashing start/end, conflicts, and the final summary.
- Need more log detail: set `AIQIEZI_LOG_LEVEL` before starting the daemon.
  Retention defaults to 10 daily files; override with
  `AIQIEZI_LOG_MAX_FILES`.

## Current limitations

Only these commands exist today. VFS writes, search, downloads, and metadata
editing are future work; do not invent them. The detailed `media-list` command
is server-local only and is not available through the client.

The daemon currently starts in the foreground; use the background examples
above for agent use.

The import command submits entries sequentially, but human and plain modes now
print each entry as it finishes. A large directory continues showing progress
while the server downloads queued files in the background. There is no `--wait`
yet; run `aiqiezi import --check` later to see whether the path is complete.
