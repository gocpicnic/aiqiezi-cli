<!--
  AGENTS.md
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
-->

# AGENTS.md

## AI assistant rules

- Always communicate in English.
- Explain code, errors, and design decisions in English.
- Ask clarification questions in English.
- Read this file and the shared client library API before changing behavior.
- Never commit secrets, client keys, media, or runtime data.
- Keep CLI and GUI behavior consistent by sharing `aiqiezi-client`.

## Project context

`aiqiezi-cli` is the command-line client and shared Rust client library for the
aiqiezi-server photo/video archive. See [README.md](README.md) and the
server repository for the system architecture.

Mandatory constraints:

- iroh JSON for metadata/control;
- iroh-blobs for media transfer;
- no HTTP client;
- no direct PostgreSQL access;
- no direct server filesystem access;
- the server never decodes, transcodes, or generates thumbnails; the CLI
  extracts media properties and generates thumbnails locally;
- client identity is a persistent iroh EndpointId;
- initial enrollment uses the aiqiezi-server bootstrap password;
- after the first password change, authorization is the server-side EndpointId
  whitelist;
- no session-token flow;
- the CLI runs a local client daemon controlled over a local socket;
- the client daemon accepts iroh connections only from the configured server
  EndpointId;
- the shared client library must not depend on CLI or GUI frameworks.

## Platform support

Tier 1 platforms are x86_64 Windows, x86_64 macOS, and x86_64 Linux. ARM64
targets are deferred. GitHub Actions builds release binaries for all Tier 1
targets; installers, signing, and notarization are deferred. Building from
source remains supported.

Rules:

- `aiqiezi-client` must not use hardcoded `/` paths, raw Unix-only APIs,
  signals, or shell commands outside the local IPC abstraction.
- Local IPC must use a Unix domain socket on Linux/macOS and a named pipe on
  Windows behind one shared abstraction.
- Use a configurable data directory; the current default is `./data`.
  Platform-native default directories are deferred.
- Abstract secret-key permissions: `0600`/`0700` on Unix and an appropriate
  ACL or user-profile protection on Windows.
- Keep stdout/stderr behavior and JSON schemas identical across platforms.
- Document and test any platform-specific code path before adding it.
- Video extraction and thumbnails use optional system ffmpeg/ffprobe; absence
  must degrade gracefully.

## Repository layout

```text
aiqiezi-cli/
├── Cargo.toml                 # workspace
├── SECURITY.md                # vulnerability disclosure and security scope
├── .github/
│   ├── dependabot.yml         # Cargo and Actions updates
│   └── workflows/             # CI and release automation
├── docs/
│   └── branch-protection.md
├── scripts/
│   └── configure-branch-protection.sh
├── crates/
│   ├── aiqiezi-client/        # shared iroh client library
│   ├── aiqiezi-media/         # planned client-side media processing
│   └── aiqiezi-cli/           # CLI binary
└── AGENTS.md
```

### Command organization

Keep one command per file in both layers:

```text
crates/aiqiezi-cli/src/
├── cli_commands/                  # local CLI commands
│   ├── mod.rs                 # index only
│   ├── dispatch.rs            # command dispatch
│   ├── shared.rs              # response and stdin helpers
│   ├── start.rs
│   ├── stop.rs
│   ├── status.rs
│   ├── reconnect.rs
│   ├── whoami.rs
│   ├── set_server.rs
│   ├── login.rs
│   ├── change_password.rs
│   ├── server_info.rs
│   ├── backend_ping.rs
│   └── import.rs
├── daemon/
│   ├── mod.rs                 # index only
│   ├── runner.rs              # AppState, endpoint lifecycle
│   └── backend.rs             # shared backend_request helper
└── local_control/
    ├── mod.rs                 # index only
    ├── server.rs              # local socket server and framing
    └── commands/              # local daemon handlers
        ├── mod.rs             # index only
        ├── dispatch.rs        # local command dispatch
        ├── status.rs
        ├── set_server.rs
        ├── shutdown.rs
        ├── login.rs
        ├── change_password.rs
        ├── server_info.rs
        ├── backend_ping.rs
        ├── reconnect.rs
        └── import.rs
```

- Each command file owns one public `run` or `handle` entry point.
- `mod.rs` files are indexes only: module declarations and re-exports. Do not
  put implementation or dispatch logic in them.
- Leaf modules without submodules use a single `name.rs` file. Do not create a
  directory whose only file is `mod.rs`.
- `main.rs` only parses, configures, builds the runtime, and calls dispatch.
- Tests live beside the command they exercise.
- `daemon/backend.rs` is a shared backend transport helper, not a command.
- The local daemon command names are wire protocol names, including
  `backendping`; do not rename them without a protocol change.

## Versioning

- `Cargo.toml` owns the manual semantic version. Bump it deliberately for a
  release.
- The build tooling supplies `BUILD_DATE` as UTC `YYYYMMDDHHMMSS`.
- `--version` displays `<semantic version> (build <build date>)`.
- JSON `version` is the semantic version; `build_date` is a separate field.
- Do not put the build date into `Cargo.toml`.
- Release tags (`vX.Y.Z`) must match the package version.

## Shared client library

`aiqiezi-client` owns:

- iroh endpoint setup and shutdown;
- relay/DNS configuration;
- persistent client secret key and stable EndpointId;
- client config file with the aiqiezi-server EndpointId;
- local socket client and cross-platform IPC abstraction;
- server-only iroh firewall;
- aiqiezi-server JSON request/response framing;
- protocol request/response types;
- iroh-blobs client store and provider;
- import path walking, content hashing, and server preflight;
- iroh-blobs serving and downloading;
- pagination and cursor helpers;
- typed errors shared by CLI and GUI.

The library must not:

- access PostgreSQL;
- read the server filesystem;
- print CLI output;
- read terminal input;
- depend on egui or clap.

Media property extraction and thumbnail generation belong in the planned
`aiqiezi-media` crate, not in `aiqiezi-client` or the server.

## CLI responsibilities

`aiqiezi-cli` owns:

- command parsing;
- local daemon lifecycle and instance lock;
- local socket server and command dispatcher;
- file/directory import orchestration and summary output;
- client-local upload history store and `history` command;
- human-readable formatting;
- machine-readable output;
- exit codes;
- configuration and client-key loading;
- client-side media property extraction and local thumbnail cache;
- agent skill documentation.

## Client-side media processing

- `aiqiezi-media` is shared by the CLI and the future GUI.
- It extracts width, height, duration, and EXIF-derived properties from local
  files before or during import.
- Import sends optional properties to the server. Extraction is best-effort and
  must never fail the import.
- The server stores properties but never parses media.
- Thumbnails are local-only, for example
  `<data_dir>/cache/thumbs/v1/<content-hash>.webp`. They are never uploaded to
  or generated by the server.
- Video property and thumbnail extraction uses system `ffmpeg`/`ffprobe` when
  available. Missing ffmpeg degrades gracefully; it must not fail import.

## Client daemon and local socket

- `aiqiezi start [<server-endpoint-id>]` runs the daemon in the foreground.
- The daemon reads optional relay, DNS, and bind-address endpoint variables at
  startup; see Configuration and `aiqiezi-client::endpoint`.
- The optional EndpointId is saved only after the daemon lock is acquired, so a
  failed start cannot overwrite the configuration of a running daemon.
- `start` without a configured EndpointId exits with instructions and does not
  start the daemon.
- `aiqiezi stop` sends a shutdown command over the local socket.
- The local socket path is `<AIQIEZI_RUNTIME_DIR>/client.sock`.
- Linux/macOS use a Unix socket; Windows uses a named pipe.
- Runtime directory mode is `0700`; Unix socket mode is `0600`.
- Local control uses the shared `aiqiezi-proto::Request` / `Response` envelope
  with JSON Lines, one request per connection.
- The local daemon forwards aiqiezi-server commands through `aiqiezi-client`.
- Process commands such as `start`, `stop`, `status`, `whoami`, and
  `set-server` do not use the aiqiezi-server wire protocol.

## Output contract

- stdout is for data only.
- stderr is for errors, warnings, and progress.
- Socket commands print the JSON response envelope.
- `--json` is a global flag; `whoami --json` prints a JSON object.
- `login --password-stdin` reads one password line.
- `change-password --password-stdin` reads old password, new password, and
  confirmation, one per line.
- Batch commands may use NDJSON/JSON Lines.
- Never mix progress logs into stdout.
- Exit code 0 on success; nonzero on failure.
- Interactive prompts are not allowed in agent mode.
- The first login returning `password_change_required` exits nonzero.

## Client enrollment

Get the aiqiezi-server EndpointId first:

```bash
# On the server host
aiqiezi-server whoami
```

Start the local daemon with the aiqiezi-server EndpointId:

```bash
# On the client
aiqiezi start <server-endpoint-id>
```

Alternatively:

```bash
aiqiezi set-server <server-endpoint-id>
aiqiezi start
```

`start` persists the EndpointId after taking the daemon lock. Without a
configured EndpointId it exits nonzero and prints where to get the value.

The first login uses the server's `AIQIEZI_BOOTSTRAP_PASSWORD`:

```bash
# In another terminal
aiqiezi login
aiqiezi change-password
aiqiezi whoami
```

`aiqiezi-server whoami` prints the aiqiezi-server EndpointId; `aiqiezi whoami`
prints the client EndpointId.

aiqiezi-server returns `password_change_required` until the bootstrap password
is changed. The first login exits nonzero in that state. The password change
enrolls the client EndpointId in the aiqiezi-server whitelist. After that, the
bootstrap value is ignored and the whitelist authorizes the EndpointId.

Login and `change-password` must use the client's persistent iroh secret key.
Do not create a temporary endpoint for these commands: aiqiezi-server enrolls
the connection EndpointId.

A disabled or removed EndpointId is rejected at connection time.

Server administrators can also list or manage enrolled clients:

```bash
# On the server host
aiqiezi-server client-list
aiqiezi-server client-disable <endpoint-id>
```

## AI-agent usage

The CLI is a first-class AI-agent interface.

Commands should be:

- idempotent where possible;
- safe by default;
- non-interactive once the client key is configured;
- well documented with JSON schemas;
- explicit about destructive operations.

Destructive commands require an explicit confirmation flag such as `--yes` or
`--force`.

`crates/aiqiezi-cli/SKILL.md` is the agent-facing reference. It documents
commands, JSON output, non-interactive password input, enrollment, examples,
error codes, and safety rules. Keep it in sync with CLI behavior.

## Protocol rules

- Use the shared `aiqiezi-proto` types from the server repository.
- Do not introduce a second wire format.
- Version protocol changes.
- Use cursor pagination for large result sets.
- Keep media bytes on iroh-blobs; keep JSON messages small.
- Never add an HTTP fallback without an explicit architecture decision.
- The client is an iroh-blobs provider for imports. The server downloads the
  blob from all whitelisted clients; the importing client does not push.
- Send one `import` request per file or folder. The client walks directories
  and sends folders before their files.
- Import is asynchronous. The client submits the hash and metadata and returns
  when PostgreSQL accepts the request; it does not wait for the blob transfer.
- Import decisions are `queued`, `register`, `skip` (plus `create` for
  folders), and `conflict`. `queued` means the server will download later.
- File conflicts support `error`, `skip`, and `rename` policies. Rename must
  use the server-returned path and preserve the attempted and existing hashes.
- Keep full `content_hash`, `existing_content_hash`, and `renamed_from` fields
  in import entries, logs, plain output, and JSON. Human output may shorten
  display hashes, but machine output must be complete.
- Protect queued blobs with a persistent `import/<hash>` tag. Remove the tag
  when the server reports `skip` or `register`; keep it while queued.
- Import sends filesystem `source_created_at_ms` / `source_modified_at_ms` and
  may send `captured_at_ms`, `captured_at_source`, and
  `captured_at_offset_minutes`. The server stores canonical asset times;
  VFS paths are path-only. `vfs-stat` reads asset times, not per-path times.
- Do not create client-side VFS or metadata state. The server owns metadata.
  The only exception is the client-local upload history described below; it
  records local operations and is not an authoritative metadata store.
- `media-status` is the client-facing detailed diagnostics command. It calls
  the server `server-check` JSON command and must not expose server-local media
  paths or raw download errors.
- `vfs-ls`, `vfs-tree`, `vfs-stat`, and `vfs-count` are read-only JSON
  commands. Keep JSON as the canonical output and render `--human` locally
  without extra server requests. `vfs-stat` renders the linked asset’s
  canonical times; VFS nodes themselves are path-only.
- Import progress uses the local-only `import-stream` command. Keep the old
  `import` command for compatibility and fall back when a daemon does not
  support streaming.
- Do not add a remote `media-list`; detailed blob hash lists stay server-local.

## Logging rules

- Initialize logging only after loading `ClientConfig` so the log directory is
  under `<AIQIEZI_DATA_DIR>/logs`.
- Write daily rolling files named `aiqiezi-client.YYYY-MM-DD.log`.
- Keep stderr logging for foreground commands.
- Retain 10 daily files by default; allow `AIQIEZI_LOG_MAX_FILES` to override.
- Log import starts, hashing boundaries, per-entry actions, conflicts/errors,
  and the final summary. Do not log passwords or secret keys.
- Never require a writable log directory for the CLI to function; fall back to
  stderr and report the logging failure.

## Data rules

- The CLI never writes directly to PostgreSQL.
- The CLI never writes server files directly.
- Uploads and downloads are hash-verified.
- Large media must stream; do not load entire files into memory.
- Temporary files must be cleaned up on failure.
- The client blob store lives under the client data directory and uses
  `ImportMode::TryReference` for imports. Keep the source file unchanged and
  the daemon running until the server finishes the queued download.
- Use the pinned aiqiezi `iroh-blobs` fork. The client store defaults to
  `AIQIEZI_MEDIA_SHARD_DEPTH=2`, which stores owned files under
  `blobs/data/ab/cd/<hash>.obao4`. Set `0` for the flat layout. The value must
  match the on-disk store; test stores may be deleted and recreated.
- The client store layout is local and independent of the server's media-store
  depth. The wire protocol and BAO format are unchanged.
- Import paths must be canonicalized before being sent to the daemon.
- Reject non-UTF-8 path components instead of silently lossy-converting them.
- The client-local upload history is SQLite at
  `<AIQIEZI_DATA_DIR>/aiqiezi-client.sqlite`, schema version 1, WAL mode.
  `aiqiezi-cli` owns the database; `aiqiezi-client` only supplies the local
  source path and entry kind. The full local source path is stored only in this
  database and in local logs/output; never send it to the server.
- The history database is client state, not authoritative server metadata. The
  server remains the source of truth for assets, VFS paths, and upload status.
  `history` is a record of local import operations and may differ from the
  server after external changes.
- The history database file is mode `0600`; its data directory is `0700`.
  Back it up with the client key if local history matters.
- Upload-history failures must not fail an import or discard the import
  summary. Log the failure and continue.

## Network recovery

- Call `Endpoint::network_change()` after a detected or reported network change.
- The local `reconnect` command must notify the running daemon without restarting
  it.
- Read-only backend requests may refresh network state and retry once after a
  timeout.
- Never automatically retry non-idempotent operations such as
  `change-password`.

## Security rules

- Never commit client keys, relay tokens, or runtime credentials.
- Store the client secret key with restrictive permissions.
- Prompt for passwords without echo; never put them in argv, environment, or
  logs.
- Agent mode accepts passwords only through `--password-stdin`.
- Never store the server password; store only the client secret key.
- Redact secrets in errors and logs.
- Treat the client EndpointId as identity and the client secret key as the
  credential.
- The client daemon accepts iroh connections only from the configured server
  EndpointId; do not add a local-IP bypass.
- Restrict the local socket to the current user.
- Do not bypass the aiqiezi-server whitelist for local development.
- A stolen client key grants that client's access until its EndpointId is
  disabled or removed on the server.

## Repository security

- Keep `SECURITY.md` and private vulnerability reporting enabled.
- Keep Dependabot enabled for Cargo and GitHub Actions.
- Keep `main` protected with the required `fmt`, `clippy`, and test matrix
  checks documented in `docs/branch-protection.md`.
- Do not use `pull_request_target` for untrusted pull requests.
- Review dependency changes before merging.
- Never put credentials or client keys in workflow files or repository data.

## Configuration

Environment variables:

```text
AIQIEZI_DATA_DIR       # default: ./data
AIQIEZI_RUNTIME_DIR    # default: <AIQIEZI_DATA_DIR>/run
AIQIEZI_LOG_LEVEL
AIQIEZI_RELAY_URL      # optional custom iroh relay URL
AIQIEZI_RELAY_TOKEN    # optional custom relay authentication token
AIQIEZI_DNS_SERVER     # optional custom Pkarr/DNS discovery server
AIQIEZI_BIND_ADDR      # optional local iroh UDP bind address, IP:port
```

Client endpoint construction belongs in `aiqiezi-client::endpoint`, shared by
the CLI daemon and the future GUI.

- Read the four endpoint variables when the client daemon starts, not in
  short-lived CLI commands.
- Match server semantics: unset values use the N0 default relay and
  Pkarr/DNS discovery plus mDNS; a custom DNS server replaces N0 Pkarr/DNS
  while keeping mDNS; invalid relay or DNS values warn and fall back to default.
- `AIQIEZI_BIND_ADDR` accepts `SocketAddr` (`IP:port`); port `0` is valid and
  selects an ephemeral port. Reject invalid values at daemon startup.
- Never log, print, or return `AIQIEZI_RELAY_TOKEN`; redact it from debug
  output. Do not store it in `config/client.json`.
- When the server uses a custom relay or DNS server, document and configure
  compatible client values.

The aiqiezi-server EndpointId is stored in:

```text
<AIQIEZI_DATA_DIR>/config/client.json
```

```json
{
  "server_id": "<server-endpoint-id>"
}
```

There is no endpoint ticket. There is no `AIQIEZI_TOKEN`; authorization is by
EndpointId.

## Commands

```bash
cargo check --workspace
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p aiqiezi-cli -- --help
cargo run -p aiqiezi-cli -- start
cargo run -p aiqiezi-cli -- start <server-endpoint-id>
```

Makefile shortcuts:

```bash
make build
make run ARGS="start"
make test
make clippy
make ci
make version
```

`make build` copies the release binary to `dist/aiqiezi`
(`dist/aiqiezi.exe` on Windows). Target builds are copied under
`dist/<target>/aiqiezi`.

Cross-target builds use `TARGET`, for example:

```bash
make build TARGET=x86_64-unknown-linux-musl
```

Windows MSVC cross-builds use cargo-xwin:

```bash
make build-windows
```

Output:

```text
dist/x86_64-pc-windows-msvc/aiqiezi.exe
```

`make build TARGET=x86_64-pc-windows-msvc` also uses cargo-xwin. The Windows
build requires `cargo-xwin`, the MSVC Rust target, `llvm-tools`, `clang-cl`,
and `lld-link`, and uses the static CRT.

## CI and release rules

- CI runs formatting and clippy on Linux plus workspace tests on Linux,
  Windows, and macOS.
- Pushing a `v*` tag builds the Linux musl, macOS x86_64, and Windows MSVC
  x86_64 binaries and publishes them as GitHub Release assets.
- Windows release builds use the static CRT.
- Release artifacts include `LICENSE` and checksums.
- No installers, signing, or notarization are part of the normal workflow.
- Pin third-party Actions to immutable commit SHAs.
- Keep workflow `permissions` minimal; only the release job gets
  `contents: write`.

## Source file rules

Every new `.rs`, `.sql`, or `.md` source file must start with the project
license header, using the file path relative to the repository root:

```rust
/*
  relative/path.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/
```

For Markdown use an HTML comment with the same content.

## Testing rules

- Unit-test JSON framing and protocol encoding.
- Test pagination and cursor handling.
- Test client-key and config redaction.
- Test local socket framing and permissions.
- Test the server-only iroh firewall.
- Test password stdin parsing and redaction.
- Test password redaction and authentication error mapping.
- Test error-to-exit-code mapping.
- Test machine-readable output schemas.
- Test import path derivation, file/directory walking, and queued/register/
  skip/conflict output.
- Test that queued blobs keep their persistent `import/<hash>` tag and that
  completed imports release it.
- Test that re-importing the same tree is idempotent.
- Test media-status and VFS command parsing, JSON passthrough, and human
  renderers, including `--strict` and ASCII/Unicode trees.
- Test import conflict policies, hash fields, TSV plain output, TTY mode
  selection, and renamed paths.
- Keep `SKILL.md` examples aligned with tests.
- Integration tests must not require production data or secrets.

## Agent workflow

1. Read this file and the relevant protocol types.
2. Keep CLI and GUI behavior aligned through `aiqiezi-client`.
3. Make output contracts explicit before implementation.
4. Run formatting, tests, and checks.
5. Document compatibility or migration impact.
