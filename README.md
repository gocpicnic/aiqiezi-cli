<!--
  README.md
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
-->

# aiqiezi-cli

[![CI](https://github.com/gocpicnic/aiqiezi-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/gocpicnic/aiqiezi-cli/actions/workflows/ci.yml)

Agent-ready command-line client and shared Rust client library for
[aiqiezi-server](https://github.com/gocpicnic/aiqiezi-server), the self-hosted
photo/video archive backend.

## Why iroh

The target server is a self-hosted machine behind NAT without a static public
IP, public domain, port forwarding, or TLS certificate.

The CLI therefore uses:

- iroh JSON for metadata and control;
- iroh-blobs for media transfer;
- the aiqiezi-server EndpointId for connection setup.

No HTTP endpoint is required.

## Status

First CLI milestone implemented:

- local client daemon;
- cross-platform local socket;
- persistent client key and EndpointId;
- aiqiezi-server EndpointId stored in a config file;
- custom relay, DNS discovery, and bind-address endpoint configuration;
- server-only iroh firewall;
- `start`, `stop`, `status`, `whoami`, `set-server`, `login`,
  `change-password`, `server-info`, `backendping`, `import`, `history`,
  `media-status`, `vfs-ls`, `vfs-tree`, `vfs-stat`, and `vfs-count`;
- streaming import progress, conflict policies, hash-aware output, and daily
  rolling logs;
- client-local upload history in `aiqiezi-client.sqlite`.

The GUI is still deferred.

## Built for agents

The CLI is designed to be driven by scripts and AI agents:

- command-first local daemon;
- shared `Request` / `Response` JSON envelope;
- `--json` output;
- `--password-stdin` for non-interactive login and password changes;
- local socket JSON control channel;
- `SKILL.md` for agent usage.

An MCP bridge to the local socket is future work. The daemon currently starts
in the foreground; [SKILL.md](crates/aiqiezi-cli/SKILL.md) documents
platform-specific background startup.

## Architecture

```text
aiqiezi CLI
    |
    | local socket: JSON Lines
    v
aiqiezi client daemon
    |
    | persistent client key + iroh endpoint
    | firewall: configured aiqiezi-server EndpointId only
    v
aiqiezi-server
```

The local daemon runs in the foreground. Run `aiqiezi start` in one terminal and
the other commands in another terminal. On first use, pass the aiqiezi-server
EndpointId to `start`.

## Platform support

Tier 1 targets are x86_64 Windows, x86_64 macOS, and x86_64 Linux. GitHub
Actions builds release binaries for all three; installers, signing, and
notarization are deferred. Building from source remains supported.

ARM64 targets, including Apple Silicon, are not yet supported. Source builds
may work on those hosts, but they are untested and outside the support matrix.

Local IPC uses:

- Unix domain socket on Linux and macOS;
- named pipe on Windows.

## Client enrollment

Get the aiqiezi-server EndpointId first:

```bash
# On the server host
aiqiezi-server whoami
```

Start the local daemon with the aiqiezi-server EndpointId:

```bash
aiqiezi start <server-endpoint-id>
```

`start` validates and saves the EndpointId immediately after acquiring the
client daemon lock. Later runs can use plain `aiqiezi start`.

Alternatively, save it first:

```bash
aiqiezi set-server <server-endpoint-id>
aiqiezi start
```

If no EndpointId is configured, `start` exits with instructions instead of
starting an unusable daemon.

In another terminal, perform the first login:

```bash
aiqiezi login
aiqiezi change-password
aiqiezi server-info
```

The first login returns `password_change_required` and exits nonzero. Run
`aiqiezi change-password` to continue. Changing it enrolls the client's
persistent iroh EndpointId in the server whitelist. After that, the bootstrap
password is ignored and the whitelist authorizes the EndpointId.

`aiqiezi-server whoami` prints the **aiqiezi-server** EndpointId.
`aiqiezi whoami` prints the **client** EndpointId.

Login and `change-password` must use the persistent client key. The server
enrolls the EndpointId of the connection, not a temporary key.

Stop the daemon with:

```bash
aiqiezi stop
```

The client never stores the server password. It stores only its own iroh secret
key.

After a laptop sleep, network switch, or temporary network outage, notify the
running daemon about the network change:

```bash
aiqiezi reconnect
```

Read-only backend requests also retry once after refreshing iroh network state
if their first attempt times out.

## Commands

```bash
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

`import` accepts a local file or directory. It hashes each file with
`ImportMode::TryReference`, asks the server whether the content and VFS path
already exist, and transfers bytes only when needed. The request carries the
remote path, content hash, size, MIME type, source timestamps, and the optional
captured time. The server stores canonical asset times; VFS paths do not carry
their own file times.

Default remote paths:

```text
file:      /<filename>
directory: /<directory-name>/...
```

`--remote-path` overrides the destination. `--check` reports the decision
without queueing content or writing metadata. `--json` prints the import
summary envelope. `--human` prints an entry table; `--plain` prints tab-separated
entries for shell pipelines. Without either flag, import uses human output on a
terminal and plain output when stdout is piped.

In human and plain modes, each entry is printed as soon as the client daemon
finishes it; you do not have to wait for the whole directory. This uses the
local `import-stream` command and falls back to the older `import` command when
the daemon does not support it. JSON mode prints only the final envelope.

`--on-conflict` controls a path whose content differs:

```text
error    keep the existing path and report conflict (default)
skip     keep the existing path and report skip
rename   keep the existing path and import the new content as a free sibling
         such as /Pictures/a (1).jpg
```

Import is asynchronous. The client hashes the file locally, protects it with a
persistent `import/<hash>` tag, sends the hash and metadata to the server, and
returns as soon as PostgreSQL accepts the request. A server-side background
download manager pulls the bytes from whitelisted clients, including this one.
Keep the client daemon running and the source file unchanged until the server
finishes the download.

Import actions:

```text
queued     content was queued for background download
register   content already existed; only the path was added
skip       the path already exists with the same content
conflict   the path exists with different content
```

Import entries include the full BLAKE3 content hash. Conflicts also include the
existing hash, and renamed entries include the original path. JSON entries carry
`content_hash`, `existing_content_hash`, and `renamed_from` fields.

Directories are walked in pre-order; folders are created before their files
are queued. Re-running the same import is safe and produces mostly `skip`
results once the server has downloaded the content.

The client records each import entry in a local upload history. The history
stores the full local source path, which stays on the client and is never sent
to the server. It is written by the daemon as entries finish, including
check-only entries; check-only entries are hidden by default.

`aiqiezi history` reads the history newest first. JSON is the default; add
`--human` for a table or `--plain` for tab-separated rows. Filters include
`--local-path`, `--remote-path`, `--hash`, `--action`, `--since`, `--until`,
and `--include-check`. `--limit` controls the page size and `--before` takes
the last entry ID from the previous page (`next_before` in JSON).

`media-status` shows the server's database, media store, download queue, and
consistency health. JSON is the default. `--deep` scans every tagged/stored
blob and cross-checks completed assets; `--human` prints a detailed operator
report; `--strict` exits nonzero when the server reports a problem or a deep
scan finds an inconsistency. The detailed `media-list` command remains
server-local.

`vfs-ls`, `vfs-tree`, `vfs-stat`, and `vfs-count` read the PostgreSQL-backed
VFS. JSON is the default. Add `--human` for p2p-style listings and Linux
`tree`-style output; `vfs-tree --human --ascii` uses ASCII tree characters.
`vfs-ls` supports name-cursor pagination, and `vfs-tree` is bounded by
`--depth` and `--max-nodes`.

VFS nodes are path-only. `vfs-stat` shows the linked asset’s canonical
`captured_at`, `source_created_at`, `source_modified_at`, `search_time`, and
`time_source`; it does not read per-path file times.

`--json` is a global flag. `whoami --json` prints a JSON object; socket
commands already print the JSON response envelope.

`backendping` measures the client daemon → server connection and ping round
trip. It requires a configured server and a running client daemon. A finite
`--count` exits nonzero when every attempt fails; `--count 0` pings until
interrupted. Agents should use `--count 1 --json`.

For AI agents, `login --password-stdin` reads one password line and
`change-password --password-stdin` reads old password, new password, and
confirmation, one per line. See [SKILL.md](crates/aiqiezi-cli/SKILL.md).

## Media processing

The server never decodes, transcodes, or generates thumbnails. The planned
`aiqiezi-media` crate will extract EXIF, dimensions, duration, camera, and
orientation locally and send them with import; the current import carries
filesystem timestamps and an optional captured time. Thumbnails are generated
by the client and cached locally, for example at
`data/cache/thumbs/v1/<content-hash>.webp`; they are not uploaded to the server.

The planned `aiqiezi-media` crate is shared by the CLI and the future GUI. Photo
properties and thumbnails use a pure-Rust image/EXIF path. Video properties and
thumbnails use system `ffmpeg`/`ffprobe` when available and are skipped when it
is missing; extraction failure must not fail import.

Future commands will add folder writes, search, downloads, metadata reads, and
local thumbnail generation.

## Configuration

Environment variables:

```text
AIQIEZI_DATA_DIR       # default: ./data
AIQIEZI_RUNTIME_DIR    # default: <AIQIEZI_DATA_DIR>/run
AIQIEZI_LOG_LEVEL      # default: aiqiezi_cli=info,aiqiezi_client=info,iroh=warn
AIQIEZI_LOG_MAX_FILES  # default: 10 daily files
AIQIEZI_MEDIA_SHARD_DEPTH  # client blob store depth; default: 2
AIQIEZI_RELAY_URL      # optional custom iroh relay URL
AIQIEZI_RELAY_TOKEN    # optional custom relay authentication token
AIQIEZI_DNS_SERVER     # optional custom Pkarr/DNS discovery server
AIQIEZI_BIND_ADDR      # optional local iroh UDP bind address, IP:port
```

The endpoint variables are read when the client daemon starts. Unset values use
the N0 default relay and Pkarr/DNS discovery, plus mDNS. A custom
`AIQIEZI_DNS_SERVER` replaces the N0 Pkarr/DNS services while keeping mDNS;
`AIQIEZI_BIND_ADDR` accepts `IP:port`, and port `0` lets the OS choose an
ephemeral port. When the aiqiezi-server uses a custom relay or DNS server,
configure the client with compatible values. Invalid relay or DNS values log a
warning and fall back to the default; an invalid bind address fails startup.
`AIQIEZI_RELAY_TOKEN` is secret and is redacted from debug output, errors, and
status responses; it is not stored in `config/client.json`.

The client writes daily rolling logs to:

```text
<AIQIEZI_DATA_DIR>/logs/aiqiezi-client.YYYY-MM-DD.log
```

Logs include import starts, file hashing, per-entry actions, conflicts, errors,
and final summaries. Follow the current log with:

```bash
tail -f "$AIQIEZI_DATA_DIR/logs/aiqiezi-client.$(date +%F).log"
```

The aiqiezi-server EndpointId is stored in:

```text
<AIQIEZI_DATA_DIR>/config/client.json
```

Example:

```json
{
  "server_id": "<server-endpoint-id>"
}
```

The config file is mode `0600`. The client secret key lives under:

```text
<AIQIEZI_DATA_DIR>/key_data/secret_key.bin
```

Back up this key. Losing it changes the client EndpointId, and the new
EndpointId must be enrolled on the server.

Client-local upload history lives in:

```text
<AIQIEZI_DATA_DIR>/aiqiezi-client.sqlite
```

It is SQLite in WAL mode, file mode `0600`, and schema version 1. The client
daemon writes it as import entries finish; `aiqiezi history` reads it. It is
client state, not authoritative server metadata, and the full local source path
is never sent to the server. Back it up together with the client key if the
local history matters.

The client blob store lives under:

```text
<AIQIEZI_DATA_DIR>/blobs
```

It uses the pinned aiqiezi iroh-blobs fork and defaults to sharded paths:

```text
<AIQIEZI_DATA_DIR>/blobs/data/ab/cd/<hash>.obao4
```

Set `AIQIEZI_MEDIA_SHARD_DEPTH=0` for the flat layout. The value must match the
on-disk store. Test stores can be removed and recreated; production stores
should be backed up before changing the depth.

Imports use `ImportMode::TryReference`, so original media files stay at their
source paths. The client store holds outboards, sizes, bitfields, tags, and
inline small blobs. Its layout is local and independent of the server's
`AIQIEZI_MEDIA_SHARD_DEPTH`; the wire protocol is unchanged.

The local socket lives under:

```text
<AIQIEZI_RUNTIME_DIR>/client.sock
```

The runtime directory is mode `0700`; the Unix socket is mode `0600`.

There is no endpoint ticket in the client configuration.

## Security

- The client daemon accepts iroh connections only from the configured server
  EndpointId.
- Outbound connections are checked against the same EndpointId.
- There is no local-IP bypass.
- The local socket is the only local control channel.
- Passwords are prompted without echo and are never stored.
- Agent mode reads passwords from stdin; never pass them in argv or the
  environment.
- The client stores only its own iroh secret key and the aiqiezi-server EndpointId.

See [SECURITY.md](SECURITY.md) for vulnerability reporting and the security
scope.

## Machine-readable output

Socket commands print the JSON response envelope on stdout. `whoami` prints
only the client EndpointId, or a JSON object with `--json`. `--json` is a global
flag.

`login --password-stdin` reads one line. `change-password --password-stdin`
reads three lines: old password, new password, and confirmation.

`import --json` returns the local command response envelope. Its `data` field
contains `root`, `check`, `ok`, `entries`, and `counts`. Each entry has `path`,
`local_path`, `kind`, `action`, `executed`, `transferred`, optional IDs,
`content_hash`, `existing_content_hash`, `renamed_from`, size, and message. The
command exits nonzero when any entry is a conflict or error.

`aiqiezi history --json` returns `entries` and `next_before`. Each entry has
`id`, `imported_at`, `server_id`, `client_id`, `local_path`, `remote_path`,
`kind`, `content_hash`, `size_bytes`, `action`, `executed`, `transferred`,
`check_only`, `conflict_policy`, optional `asset_id`, `vfs_node_id`, and
`existing_content_hash`, `message`, `source_created_at`, and
`source_modified_at`.

`import --plain` writes one tab-separated row per entry:

```text
action  content_hash  existing_content_hash  renamed_from  path  size_bytes  message
```

Human and plain imports print each entry as soon as it finishes. JSON imports
print only the final envelope.

Rules:

- stdout contains data only;
- stderr contains errors, warnings, and progress;
- exit code is nonzero on failure, including `password_change_required`;
- future batch commands may use NDJSON.

## Development

```bash
cargo check --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p aiqiezi-cli -- --help
cargo run -p aiqiezi-cli -- start
```

Or use the Makefile:

```bash
make build
make run ARGS="start"
make test
make clippy
make ci
make version
```

`make build` copies the release binary to `dist/aiqiezi`
(`dist/aiqiezi.exe` on Windows).

## Versioning

- `Cargo.toml` contains the manually controlled semantic version.
- Every build receives a UTC build timestamp such as `20261203024116`.
- `--version` prints both:

```text
aiqiezi 0.11.0 (build 20261209090108)
```

- The JSON `version` field is the semantic version, and `build_date` is a
  separate field.
- Release tags must match the Cargo version.

Optional target builds:

```bash
make build TARGET=x86_64-unknown-linux-musl
```

Target builds are copied under `dist/<target>/aiqiezi`.

Cross-build the Windows MSVC executable on Linux:

```bash
make build-windows
```

Output:

```text
dist/x86_64-pc-windows-msvc/aiqiezi.exe
```

This requires `cargo-xwin`, the `x86_64-pc-windows-msvc` Rust target,
`llvm-tools`, `clang-cl`, and `lld-link`. The executable is built with the
static CRT so Windows does not need the VC++ runtime installed.

`aiqiezi-proto` comes from `aiqiezi-server` through a pinned Git dependency:

```toml
aiqiezi-proto = { git = "https://github.com/gocpicnic/aiqiezi-server", rev = "4640cdda083f8ddc12010763050a461b3360c093" }
```

Update the revision when the wire protocol changes. Do not copy the protocol
types into this repository.

## CI and releases

GitHub Actions runs:

- `fmt` and `clippy` on Linux;
- workspace tests on Linux, Windows, and macOS.

Pushing a `v*` tag builds and publishes:

```text
aiqiezi-<version>-x86_64-unknown-linux-musl.tar.gz
aiqiezi-<version>-x86_64-apple-darwin.tar.gz
aiqiezi-<version>-x86_64-pc-windows-msvc.zip
```

The Windows binary uses the static CRT. Release archives include the binary,
`LICENSE`, and checksums. No installers or platform signing are provided.

Dependabot checks Cargo and GitHub Actions dependencies weekly. Follow
[docs/branch-protection.md](docs/branch-protection.md) when configuring `main`
protection.

## Documentation

- [AGENTS.md](AGENTS.md): implementation rules for AI coding agents
- [SECURITY.md](SECURITY.md): vulnerability reporting and security scope
- [docs/branch-protection.md](docs/branch-protection.md): required `main`
  protection and CI checks
- [crates/aiqiezi-cli/SKILL.md](crates/aiqiezi-cli/SKILL.md): agent-facing
  command and safety reference
- [aiqiezi-server](https://github.com/gocpicnic/aiqiezi-server): system
  architecture and aiqiezi-server setup
