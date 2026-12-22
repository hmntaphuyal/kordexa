# Changelog

All notable changes to Kordexa are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Fedora/RHEL-family RPM packaging for x86_64, implemented after the v0.1.0 release for the next
  tagged release (not part of the published v0.1.0 assets):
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
    without installing the package, plus optional `rpmlint` when available.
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
    current v0.1.0 release assets, and the distinction between implemented RPM packaging and
    pending native Fedora/RHEL-family runtime validation/publication.
  - Local verification: RPM `Kordexa-0.1.0-1.x86_64.rpm` built on Debian 13 and validated with
    `rpm -qip`/`rpm -qpl`/`rpm -qpR`/`rpm -qp --dump`/`rpm -Kv`, `desktop-file-validate` and
    `sha256sum -c artifacts/SHA256SUMS.txt`; `rpmlint` was not available locally. Native
    Fedora/RHEL-family install/launch/upgrade/remove testing remains pending, and the RPM is not
    published on the v0.1.0 GitHub Release.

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
  notes, checksums and published `.deb`/`.exe` assets (RPM intentionally excluded).
- Linux `.deb` includes desktop entry, hicolor icons, `/usr/bin/kordexa`, Apache-2.0 copyright and
  third-party notices. Windows NSIS installer configured for per-user install, WebView2
  bootstrapper, LZMA compression and Start Menu folder.

### Known limitations in 0.1.0

- Telnet is unencrypted by protocol; SSH and serial protocols are not implemented.
- Global Sync automatic cross-device networking, TLS 1.3, Ed25519 signatures and VPN integration
  are future work; the TCP transport core is plaintext and not exposed as finished UI.
- Backend-captured terminal history and cross-session search are planned.
- RPM packaging is documentation-only; no RPM is built or published.
- Builds are unsigned; Windows/macOS release signing and automatic updates are not configured.
- Linux `.deb` was built and smoke-tested locally; the Windows installer was cross-built and
  structurally inspected locally but is not installed or runtime-tested on Windows.

[0.1.0]: https://github.com/hmntaphuyal/kordexa/releases/tag/v0.1.0
