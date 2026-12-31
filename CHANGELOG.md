# Changelog

All notable changes to Kordexa are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- **Member approval is Owner-only in the UI and backend:** the Members tab now hides
  Approve/Reject/Revoke and Add Join Request Code controls for non-managers, and
  `accept_join_request_code` enforces Manage Members permission in Rust in addition to
  `approve_or_revoke_member`.
- **Joined devices can receive shared data after approval:** join flows persist invitation Owner
  endpoints as peers; a new **Sync Now (Download Latest)** action authenticates with the device
  token, confirms remote Owner approval (activating a locally pending member), downloads the
  latest verified published version from reachable peers, and applies it. A new **Shared Data**
  tab lets members with Edit Shared permission mark sessions, folders and sync-enabled TACACS
  entries as shared or personal before publishing.
- Session and folder list payloads now include share scope/group metadata; per-group TACACS sync
  filtering no longer leaks shared entries from another group.

## [0.4.1] - 2026-12-25

### Fixed

- **Terminal clipboard paste reliability:** terminal right-click paste,
  `Ctrl+Shift+V`/`Shift+Insert`, and pasting text copied from the Notes panel or another
  application now read the current system clipboard through in-process native `arboard` access
  instead of spawning external Linux helper commands (`wl-paste`/`wl-copy`, `xclip`, `xsel`)
  that may not be installed. Right-click focus and clipboard read/paste work on connected
  terminals without xterm's own context-menu handler overwriting the clipboard with the current
  selection.
- **No stale clipboard fallback:** an empty or non-text system clipboard now produces no paste
  instead of falling back to the last terminal selection. The webview clipboard and last
  terminal auto-copy are only fallback paths when native clipboard access itself fails.
- **Off-main-thread clipboard access:** clipboard commands are asynchronous and lazily initialize
  the native clipboard on a blocking worker thread, avoiding main/WebKitGTK-thread deadlocks
  when reading clipboard content owned by Kordexa's own webview (such as text copied from
  Notes). Clipboard ownership is released cleanly on application exit.

### Changed

- Added direct `arboard` 3.7 dependency with default features disabled and
  `wayland-data-control` enabled for native Linux/X11, Linux/Wayland, Windows and macOS text
  clipboard read/write without bundling the image clipboard dependency stack.
- Existing terminal selection auto-copy, xterm paste pipeline and bracketed-paste behavior,
  Notes persistence/send behavior and all v0.4.0 features are preserved.

### Verification

- `./scripts/verify.sh` passes version consistency, frontend lint/typecheck/production build,
  `cargo fmt --check`, clippy with warnings denied and 91 Rust tests.
- Native `arboard` text clipboard round-trip was exercised locally on Linux under Xvfb/X11;
  Wayland compositor integration, native Windows/macOS runtime, Fedora/RHEL-family runtime and
  end-to-end published updater installation were not runtime-verified in this environment.
- `scripts/render-release-notes.mjs` validation of `docs/release-notes/v0.4.1.md` passes; v0.4.1
  release assets are not published by committing this version bump.

## [0.4.0] - 2026-12-24

### Added

- **Signed in-app updater** via official `tauri-plugin-updater` 2.14.1:
  - Settings shows current version, latest version, last-checked and release-published
    timestamps, automatic 24-hour check toggle, manual **Check for Updates**, conditional
    **Update Now** / **Later** actions, release notes, download progress and actionable errors.
    The UI never hardcodes the version and never reports fake success.
  - Rust `UpdaterManager` serializes checks/installs, validates an HTTPS download URL, a newer
    semantic version and a non-empty signature, caps release notes to 16,000 characters, applies
    25 s check and 600 s download timeouts, emits throttled progress, verifies downloaded bytes
    with `update.verify` before installation, refuses to install while active sessions exist
    without explicit confirmation, shuts down terminals and restarts via Tauri.
  - Plugin config embeds only the public key, uses
    `https://github.com/hmntaphuyal/kordexa/releases/latest/download/update-manifest.json`,
    enables `requireSignedVersion`, disables downgrades and uses passive Windows install mode.
    Dismissed versions stay dismissed until **Later** is chosen again.
  - Release automation requires updater signing secrets for tagged releases, signs `.deb`,
    `.rpm` and Windows NSIS installers, validates `.sig` contents for version `0.4.0`, generates
    and validates `update-manifest.json` with exact per-target URLs/signatures, includes
    signatures and manifest in `SHA256SUMS.txt`, and publishes only after draft asset checks.
    Ordinary CI and local builds remain unsigned without requiring keys; the private key lives
    outside Git and is never committed.
- **Four named themes:** Kordexa Dark, Kordexa Light, Classic Terminal and High Contrast with
  semantic CSS tokens (including semantic highlighting colours), preserved `#00D6A3` brand
  accent, live application to open terminals without reconnecting and automatic migration of
  legacy `dark`/`light` theme identifiers. System theme matching remains available.
- **Terminal font customization:** font family (System Monospace, JetBrains Mono, Fira Code,
  Cascadia Mono, DejaVu Sans Mono, Liberation Mono), weight (300–700), line height (0.9–2.0),
  ligatures toggle and live preview/reset. Settings persist in SQLite with localStorage
  fallback, apply without reconnecting, and refit/cursor alignment updates across tabs and upon
  becoming visible. Fonts are not bundled; availability is an honest best-effort canvas
  heuristic with CSS fallback stacks and documented license/ligature limitations.
- **Semantic highlighting:** viewport-only xterm.js marker/decoration overlay highlights network
  interfaces, MAC/IP addresses, speeds, protocols, state/status words and warnings/errors,
  bounded to 600 decorations per refresh and refreshed on output, scroll, resize, cursor move,
  theme/font changes and toggle. Remote bytes, ANSI streams, copy/selection and input are never
  modified.
- **Bounded terminal core and native search:** per-terminal input uses a bounded 256-command
  queue with `conflict` errors when full; the connection stops draining commands while 2 MiB of
  writes are pending (single input capped at 1 MiB); output is batched
  up to 8 KiB or 20 ms; retained output stays bounded to 1 MiB; `terminal_search` searches the
  bounded native output buffer with result limits and metadata. Resize hints are best-effort and
  coalesced. Search counts remain bounded and do not transfer full history.
- `docs/release-notes/v0.4.0.md`, updater manifest generator/validator scripts and additional
  Rust tests for updater state/validation, bounded output batching, native search and settings.

### Changed

- Rust terminal core now owns ordered input queueing, connection lifecycle, bounded output
  capture, native search, timeout/reconnect cleanup and resource teardown; React/xterm.js remains
  the UI/presentation layer.
- App settings storage/validation expanded with theme IDs, terminal font family, weight, line
  height, ligatures, semantic highlighting and automatic update checks; existing SQLite settings
  rows are preserved and legacy theme values normalize to named palettes.
- Build scripts enable Tauri updater artifact signing only when `TAURI_SIGNING_PRIVATE_KEY` is
  set, so signed tagged releases produce `.sig` files while ordinary CI/local builds stay
  unsigned and do not require secrets.
- README, user guide, architecture, performance, security review, release process and
  build/packaging docs updated for v0.4.0, bounded limits and honest verification boundaries.

### Verification

- `./scripts/verify.sh` passes version consistency, frontend lint/typecheck/production build,
  `cargo fmt --check`, clippy with warnings denied and 87 Rust tests.
- Local signed Linux `.deb` build and staging verified with a generated `.sig` file; RPM build
  and validation are recorded in the release process where performed.
- `scripts/generate-update-manifest.mjs`, `scripts/validate-artifacts.mjs --release` and
  `scripts/checksums.mjs --strict` verified against synthetic signed artifacts, including
  signature trusted-comment/version validation and SHA-256 checks.
- Native Fedora/RHEL-family install/runtime, Windows install/runtime and end-to-end in-app
  installation from a published newer signed release were not runtime-verified in this
  environment.

## [0.3.2] - 2026-12-23

### Fixed

- TACACS import of double-escaped Send Strings: button-bar files that encode newlines as `\\n`
  (for example `enable\\n<password>\\n`) are now accepted and normalized to canonical `\n`
  escapes before keyring storage. Both single- and double-escaped forms also parse into separate
  Enter steps at execution time, so previously imported entries work without re-importing.
- Added parser and import regression tests covering double-escaped newlines, CRLF coalescing,
  double-escaped tab pause/clipboard escapes and canonicalized Edit TACACS retrieval storage.

## [0.3.1] - 2026-12-23

### Fixed

- TACACS Send String newline playback: escaped `\n` (and `\r`) now split the Send String into
  separate input steps, so `admin\nadmin` sends `admin`, presses Enter, then sends `admin`
  instead of delivering one unbroken input. CRLF sequences are coalesced into a single Enter and
  literal line breaks in edited Send Strings are handled the same way.
- Imported TACACS Send String visibility: opening **Edit TACACS** now loads the stored Send
  String from the OS keyring so imported and saved values are visible and editable. Retrieval is
  an explicit edit-only backend command; ordinary list, preview, export and sync responses remain
  secret-free.
- Rust regression tests cover Send String newline/CRLF splitting and explicit imported Send
  String edit retrieval without exposing secrets in list serialization.

## [0.3.0] - 2026-12-23

### Added

- Gradual migration to a native Rust terminal core (`src-tauri/src/terminal/`):
  - `TerminalManager` owns terminal lifecycle with unique validated terminal IDs, per-session
    cancellation, ordered FIFO input routing, duplicate-ID protection, cleanup/leak guards and
    shutdown for all terminals. `TerminalSession` tracks saved-session IDs, protocol ID, target
    metadata, state, timestamps and a bounded 1 MiB output buffer while keeping credentials out
    of session/snapshot structures.
  - Protocol logic is isolated behind a `TerminalProtocol` trait with the existing Telnet
    parser/negotiator under `terminal/protocol/telnet/`, keeping future protocol and renderer
    changes independent of connection lifecycle. Existing `telnet_*` commands and the
    `telnet:event` channel remain compatible; `terminal_list` and `terminal_read_output` expose
    secret-free session metadata and bounded output snapshots.
- Fedora/RHEL-family RPM packaging for x86_64, implemented after the v0.1.0 tag and published in
  the refreshed v0.1.0 release assets on 2026-12-22 (the `v0.1.0` tag is unchanged):
  - Tauri 2 `rpm` bundle target configured in `src-tauri/tauri.conf.json` with Epoch 0, Release 1,
    the shared desktop entry template, Apache-2.0 license and third-party notices, and validated
    runtime package dependencies (`webkit2gtk4.1`, `javascriptcoregtk4.1`, `gtk3`, `libsoup3`,
    `glib2`, `gdk-pixbuf2`, `cairo`, `dbus-libs`, `libgcc`, `glibc`).
  - `scripts/build-linux.sh` supports `deb` (default), `rpm` and `all` targets; builds the RPM on
    Debian/Ubuntu with Tauri's Rust RPM bundler (no `rpmbuild` required) and normalizes packaged
    input modes with `umask 022` so the RPM uses `0755` executables/directories and `0644` data
    files. `.deb` builds do not require RPM tooling.
  - `scripts/validate-rpm.sh` validates RPM metadata, exact payload, runtime dependencies,
    `root:root` ownership/modes, desktop entry, license/notices contents and internal digests
    without installing the package, plus optional `rpmlint` when available. Payload extraction
    prefers `rpm2archive -n` + `tar` and falls back to `rpm2cpio` + `cpio`, judging success by
    the extracted payload so Ubuntu 24.04's `rpm2cpio` exit-status quirk no longer fails CI.
  - Shared expected-artifact checksum logic (`scripts/lib/release-artifacts.mjs`) and
    `scripts/checksums.mjs` now hash only the actual expected installers (`.deb`, `.rpm`, `.exe`),
    sort deterministically, fail on missing expected artifacts, and verify the generated
    `SHA256SUMS.txt`. `scripts/validate-artifacts.mjs` rejects unexpected/missing/misnamed release
    files, and `scripts/stage-artifacts.mjs` supports `deb|linux|rpm|windows|exe` with exact
    filename validation.
  - Linux CI has separate `.deb` and `.rpm` build/validation/upload jobs. The tagged release
    workflow downloads all three installers, validates exact filenames and strict checksums,
    insists on all expected artifacts, refuses duplicate/incomplete releases, verifies draft
    assets before publishing, and keeps `contents: write` limited to the publish job.
  - Release-notes template (`docs/release-notes/TEMPLATE.md`) and renderer require What's New,
    a Downloads table with actual release links, Debian/Ubuntu and RPM-family install commands,
    Windows installer guidance, unsigned-build transparency, and an explanation that SHA-256
    checksums are not digital signatures. Documentation updated for platform/download status,
    refreshed v0.1.0 release assets, and the distinction between built/validated RPM packaging
    and pending native Fedora/RHEL-family runtime validation.
  - Verification: RPM `Kordexa-0.1.0-1.x86_64.rpm` built locally on Debian 13 and in CI on
    Ubuntu 24.04, validated with `rpm -qip`/`rpm -qpl`/`rpm -qpR`/`rpm -qp --dump`/`rpm -Kv`,
    `desktop-file-validate` and `sha256sum -c artifacts/SHA256SUMS.txt`; `rpmlint` was not
    available locally. Native Fedora/RHEL-family install/launch/upgrade/remove testing remains
    pending.

### Fixed

- Stale application version after installing a new package: the frontend no longer falls back to a
  hardcoded `0.1.0`. Vite injects the `package.json` version at build time for UI fallbacks while
  the Rust `app_info` command (`CARGO_PKG_VERSION`) remains authoritative. On Linux and Windows,
  webview cache and local storage are stored under a version-specific `webview/<version>`
  directory, so upgrading from an older `.deb` or installer cannot serve a stale cached frontend
  bundle; SQLite data, backups and keyring credentials remain in the stable app-data directory.
- Release staging now removes stale installers from older versions in `artifacts/`, and
  `scripts/build-linux.sh` clears old Linux staging outputs before building while preserving
  current-version artifacts, preventing old packages or checksums from surviving into a new
  release.
- Windows terminal clipboard copy/paste no longer flashes a PowerShell/cmd console window.
  `clipboard_read_text` and `clipboard_write_text` now use the native Win32 clipboard APIs on
  Windows instead of spawning `powershell.exe`; selection copy, right-click paste, `Ctrl+Shift+V`
  and `Shift+Insert` stay in-process and silent.
- Terminal input ordering and Backspace reliability: `telnet_send_input` is now a synchronous Rust
  command feeding an unbounded FIFO input queue, preventing concurrent async invocations from
  reordering fast typing or letting Backspace overtake the character it should erase. Pasted text
  goes through xterm's paste pipeline, and Backspace (DEL `0x7F`) is translated to Telnet BS
  (`0x08`) so OLTs/routers erase mistyped characters; long input is preserved and written in full
  chunks.
- Global Sync invitation delivery and visibility: the Owner PC now runs a background receiver on
  TCP ports 47120–47139 that accepts HMAC-signed join requests and adds invited devices as pending
  members for approval. The Sync panel adds a visible **Refresh** action and periodic member
  polling so arriving requests appear without restarting the app, and the Members tab includes
  **Reject** for pending devices. Existing manual invitation fields remain supported.
- Added one-code Sync invitations (`KDX-SYNC-1.…`) carrying group ID, name, secret, key version,
  fingerprint and reachable Owner endpoints, plus a signed backup join request code
  (`KDX-JOIN-1.…`) that can be pasted under **Members → Add Join Request Code** when LAN delivery
  is blocked. Validation rejects malformed codes, tampered signatures/fingerprints, invalid
  endpoints and revoked-device rejoin attempts; duplicate requests are idempotent.
- RPM CI validation on Ubuntu 24.04: the validator now extracts payloads with `rpm2archive -n` +
  `tar` (falling back to `rpm2cpio` + `cpio` only when the extracted payload is complete), fixing
  the false `could not extract RPM payload` failure caused by `rpm2cpio` writing a valid payload
  and exiting with status 1.
- Global Sync UI copying and group cleanup: added copy actions for Group Name, Group ID, Group
  Secret and Key Fingerprint; added **Show Invitation / Copy Secret** backed by the keyring-aware
  `sync_group_invitation` command; and made **Delete / Leave Group** a local removal action
  available to pending, revoked and non-owner members so a mistyped group name saved in a join
  request can be deleted. Shared sessions/folders are converted back to personal records and the
  group secret is removed from the OS keyring.
- Sync panel group reload now selects the next available group (or clears the selection) after
  the active group is removed instead of keeping a stale group ID.

### Changed

- Refreshed the existing `v0.1.0` GitHub Release assets on 2026-12-22 with rebuilt
  `Kordexa_0.1.0_amd64.deb`, `Kordexa-0.1.0-1.x86_64.rpm`, `Kordexa-Setup-x64.exe` and
  `SHA256SUMS.txt`; the `v0.1.0` tag itself was not moved or replaced.

## [0.1.0] - 2026-12-20

First public pre-1.0 release, consolidating Milestones 1–12.

### Added — Milestones 1–3: Foundation, Main UI and Persistence

- Tauri 2 desktop application with a Rust backend (`kordexa_lib`), React + TypeScript (strict) +
  Vite frontend and xterm.js terminal surface (Fit, Search and Unicode 11 addons).
- Application shell with compact menu/toolbar, collapsible Session Manager, multi-tab workspace,
  status bar, settings drawer, context menus and modal dialogs.
- SQLite persistence in the OS application-data directory (`kordexa.db`) with WAL mode, foreign
  keys, busy timeout, transactional versioned migrations and `schema_migrations` tracking.
- Session/folder CRUD, nested folders, cycle prevention, move/duplicate semantics and safe folder
  deletion by promoting child folders/sessions in a transaction.
- Typed Tauri commands with Rust validation and `{ code, message }` errors; parameterised SQL only.
- OS credential manager integration via `keyring` (Secret Service, Windows Credential Manager,
  macOS Keychain). SQLite stores only opaque references; unavailable storage returns an error with
  no plaintext fallback. Rotation and deletion clean up credentials.
- Dark/light/system themes, terminal font size (11–20px), persisted settings and brand icons
  generated from the original Kordexa SVG source.
- Rust test suite covering migrations, CRUD, validation, rollback, persistence, credential
  lifecycle/failure, secret redaction and absence of secrets in SQLite files (57 tests total in
  this release).

### Added — Milestones 4–5: Telnet and Temporary Connections

- Asynchronous Tokio Telnet engine with IAC negotiation, ECHO/SGA/NAWS/terminal-type handling,
  configurable timeout, clean disconnect, resize and remote-close handling.
- Multiple independent terminal tabs, direct connect/reconnect and a persistent non-blocking
  unencrypted-Telnet warning in the status bar and terminal notice.
- Quick Connect temporary Telnet sessions with in-memory-only credentials, `TEMP` tab badge and no
  SQLite persistence; credentials are discarded when the tab closes.

### Added — Milestones 7–9: Linux Identity, Global Sync and TACACS

- Full Tauri icon set, hicolor icon installer, desktop entry with `StartupWMClass=kordexa` and
  Linux `.deb` packaging assets.
- Global Configuration Sync local/offline workflows: groups, join requests, role-based permissions,
  member management, explicit version publishing with integrity/signature validation, full and
  incremental JSON package export, preview/apply import, version restore, tombstones, peer records
  and audit log. Sync signing secrets live in the OS keyring and personal records are untouched.
- TACACS credential manager with login autofill, Send String buttons and per-entry `Sync` toggle
  (default on) enforced in backend sync/export paths.
- Right-click TACACS button-bar context menu (**Add TACACS** / **Import TACACS**) and Rust-parsed,
  transactional button-bar text import with drag-and-drop/paste, secret-free previews, duplicate
  skip reporting and keyring-only send strings.
- Tested TCP JSON-line peer transport core (remains plaintext TCP with symmetric HMAC-SHA256
  signing and is not exposed as an automatic end-user sync workflow).

### Added — Data Management

- Settings **Data Management** overview with application data directory, SQLite database path,
  database/WAL size, saved session/folder/TACACS counts, database health, schema/journal details,
  last successful backup metadata, **Open Data Folder** and **Copy Database Path**.
- Confirmed bulk cleanup in Rust transactions: **Delete All Sessions** (preserve folders,
  settings, TACACS entries and sync data; close affected tabs/connections; clean only unreferenced
  credentials; record shared tombstones), **Delete Empty Folders** (leaf-first nested handling),
  **Delete All Folders** (preserve sessions and move them to Unfiled) and **Clear All Sessions and
  Folders** (preserve settings/TACACS/sync records and clean unreferenced credentials).
- Safe **Export Backup** via the SQLite online backup API with native save dialog, timestamped
  `Kordexa-Backup-YYYYMMDD-HHMMSS.db` filename, no silent overwrite, integrity/schema validation
  and last-backup metadata. **Restore Backup** validates SQLite integrity, Kordexa schema/migration
  compatibility and foreign keys; rejects invalid, foreign or newer-schema files; blocks
  overlapping maintenance operations; shuts down active connections; creates and validates a
  pre-restore safety backup; rolls back on failure; and reinitializes UI state.
- Separate **Danger Zone → Reset Application Data** with two-step confirmation including typed
  `DELETE`, exact deleted/retained scope, transaction-cleared sessions/folders/TACACS/sync
  state/settings, SQLite compaction/WAL checkpoint, app-owned backup removal, webview/local
  storage clearing, positively identified Kordexa keyring cleanup, honest manual-cleanup warnings
  and frontend state reload.
- Official Tauri dialog/opener plugins invoked from Rust (no expanded frontend filesystem/shell
  capabilities), `rusqlite` backup feature, direct `keyring-core` ownership enumeration, and 17
  new Rust tests covering deletion semantics, credential reference uniqueness, sync tombstones,
  WAL-consistent export, backup validation/rejection, restore safety/rollback guarantees, reset
  scope, honest keyring failure reporting, concurrency conflicts, transaction rollback and UI
  overview refresh.
- Minimum Rust version updated to 1.94 (required by current Tauri 2/plugin dependencies).

### Changed — Milestones 10–11: Desktop Polish and Connection Flow

- Relocated **About** to the status bar info button and simplified the workspace/status layout.
- Saved sessions and Quick Connect submissions now connect automatically; removed the blocking
  Telnet confirmation dialog in favour of the persistent warning.
- Added direct toolbar **Reconnect**, enabled alongside **Connect** when applicable.
- Terminal banner now shows only the session identity fields and updates its **Status** in place
  (persistent DOM header) instead of writing status separators into the terminal stream, so device
  login prompts and output are never interleaved or corrupted.
- Terminal tabs now have a right-click menu with **Close selected tab**, **Close all disconnected
  tabs** and **Close all tabs**.
- Detect remote/idle session drops (including TCP keepalive for silent link loss), render
  disconnected/errored tabs muted, and reconnect in the same tab when **Enter** is pressed on a
  disconnected tab.
- Buffer terminal output that arrives before the terminal view mounts so initial login banners and
  prompts are not dropped on fast connections.
- Added whole-interface display scale (75–175%), keyboard shortcuts, theme overrides, improved
  focus/accessibility and consolidated CSS-variable theming.
- Replaced sample/preview session data with real SQLite-backed sessions and removed fake output.

### Added — Milestone 12: Release Readiness

- Apache License 2.0, `THIRD_PARTY_NOTICES.md`, dependency licence review, security review,
  performance notes and expanded build/packaging/release/user documentation.
- `oxlint` frontend linting with a warning-free `npm run lint` script; version consistency checker
  across npm/Cargo/Tauri manifests and release tags.
- Build, verification, artifact staging and SHA-256 checksum scripts; `.gitignore` excludes build
  output, artifacts, databases and logs.
- GitHub Actions CI (Linux and Windows Rust jobs, frontend checks, metadata versions) and reusable
  Linux `.deb` / Windows NSIS build workflows.
- Tagged GitHub Release workflow with version verification, native Linux/Windows builds, release
  notes, checksums and published `.deb`/`.exe` assets (RPM was initially excluded; the existing
  v0.1.0 release assets were refreshed on 2026-12-22 to add the `.rpm`).
- Linux `.deb` includes desktop entry, hicolor icons, `/usr/bin/kordexa`, Apache-2.0 copyright and
  third-party notices. Windows NSIS installer configured for per-user install, WebView2
  bootstrapper, LZMA compression and Start Menu folder.

### Known limitations in 0.1.0

- Telnet is unencrypted by protocol; SSH and serial protocols are not implemented.
- Global Sync automatic cross-device networking, TLS 1.3, Ed25519 signatures and VPN integration
  are future work; the TCP transport core is plaintext and not exposed as finished UI.
- Backend-captured terminal history and cross-session search are planned.
- RPM packaging was not part of the original v0.1.0 tag; the refreshed v0.1.0 release assets
  include an RPM built and metadata/payload-validated in CI and locally, but native
  Fedora/RHEL-family runtime verification is still pending.
- Builds are unsigned; Windows/macOS release signing and automatic updates are not configured.
- Linux `.deb` was built and smoke-tested locally; the refreshed Windows installer is built on
  native Windows CI but is not installed or runtime-tested on Windows.

[0.1.0]: https://github.com/hmntaphuyal/kordexa/releases/tag/v0.1.0
