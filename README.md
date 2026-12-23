# Kordexa

**Connect. Control. Command.**

Kordexa is a lightweight, open-source, cross-platform terminal emulator and network management
desktop application for network engineers, ISP operators, OLT engineers and infrastructure
administrators. It is built with Tauri 2, Rust, React, TypeScript, Vite, xterm.js and SQLite.

Kordexa is licensed under the [Apache License 2.0](LICENSE).

## Project status

Kordexa is at **v0.3.2 (pre-1.0)**. This maintenance release fixes TACACS import of
double-escaped Send Strings such as `enable\\n<password>\\n`: imported escapes are normalized
to `\n` and both forms play back as separate Enter keypresses. It builds on v0.3.1's TACACS
Send String newline playback and Edit TACACS visibility fixes, plus v0.3.0's native Rust terminal
core, silent Windows clipboard integration, reliable terminal input ordering and Backspace
handling, and stale-version cache fix. The Linux `.deb` and `.rpm` packages are built and
validated locally and in CI; the Windows NSIS installer is built on the native Windows GitHub
Actions runner. The RPM has not yet been installed or runtime-tested on a Fedora/RHEL-family
system, and the Windows installer has not yet been installed or runtime-tested on Windows. See
the platform status below, [docs/RPM_PACKAGING.md](docs/RPM_PACKAGING.md) and
[docs/ROADMAP.md](docs/ROADMAP.md) for the exact verification boundary.

| Platform | Packaging | Verification / publication status |
| --- | --- | --- |
| Linux x64 (Debian/Ubuntu) | `.deb` (Tauri bundle) | **Built locally, package metadata inspected, release binary launched under Xvfb and smoke-tested**; published in the v0.3.2 release; see [docs/LINUX_BUILD.md](docs/LINUX_BUILD.md) |
| Linux x64 (Fedora/RHEL-family) | `.rpm` (Tauri bundle) | **Published in the v0.3.2 release**; built with Tauri's Rust RPM bundler and metadata/payload-validated in CI on Ubuntu 24.04 and locally on Debian; **not runtime-tested on Fedora/RHEL-family**; see [docs/RPM_PACKAGING.md](docs/RPM_PACKAGING.md) |
| Windows x64 | NSIS `Kordexa-Setup-x64.exe` | Built on the native Windows GitHub Actions runner; **not installed or runtime-tested on Windows**. Native Windows install/uninstall/runtime verification remains pending |
| macOS | Source build only (no release package) | Not packaged or tested |

## Features

### Implemented desktop features

- **Native desktop shell**: Tauri 2 application with a single native window, compact
  File/Edit/View/Session/Tools/Help menu bar, toolbar actions, native window decorations,
  persisted window geometry and a restrictive capability allow-list.
- **Real asynchronous Telnet engine** (Tokio + `futures-util`): RFC-style Telnet negotiation
  (IAC, ECHO, SGA, NAWS, terminal type), configurable connect timeout, clean disconnect,
  reconnect, remote-close/idle-timeout detection with TCP keepalive, muted disconnected tabs,
  Enter-to-reconnect in the same tab, tab context menu (close selected / disconnected / all), and
  bounded output delivery over Tauri events.
- **Direct connections**: opening a saved session, submitting Quick Connect or clicking
  **Reconnect** connects immediately. A persistent, non-blocking unencrypted-Telnet warning stays
  visible in the status bar and terminal screen. Credentials and terminal traffic are never
  logged.
- **Temporary Quick Connect**: ephemeral Telnet sessions with optional username/password,
  terminal type and timeout. Temporary tabs are marked `TEMP`, stay out of SQLite and discard
  in-memory credentials when closed.
- **SQLite persistence**: database in the OS application-data directory with WAL mode, foreign
  keys, transactional versioned migrations, constraints and parameterised SQL. No raw SQL is
  exposed over IPC.
- **Data Management and backups**: Settings shows the application data directory, SQLite path,
  database file size, saved session/folder/TACACS counts, database health and last backup. It
  includes **Open Data Folder** and **Copy Database Path**, confirmed bulk cleanup for sessions
  and folders, consistent online-API **Export Backup**, validated **Restore Backup** with an
  automatic pre-restore safety backup, and a separate **Danger Zone** for full application-data
  reset with typed `DELETE` confirmation, a second confirmation, scoped keyring cleanup and
  honest cleanup warnings.
- **Session Manager**: create, edit, duplicate, search, move and delete saved Telnet sessions;
  create, rename, nest and delete folders. Deleting a folder promotes its direct children rather
  than deleting them. Session names are unique case-insensitively.
- **OS credential manager**: optional saved passwords and TACACS secrets are stored through
  Rust's `keyring` abstraction (Secret Service on Linux, Credential Manager on Windows, Keychain
  on macOS). SQLite stores only non-secret references; if secure storage is unavailable Kordexa
  returns an error and never falls back to plaintext.
- **TACACS credential manager and button bar**: reusable credentials, login autofill, Send
  String buttons (with `\n`/`\r` played back as separate Enter steps), per-entry sync inclusion,
  and transactional button-bar text import with duplicate reporting and secret-free previews.
  Stored Send Strings can be viewed and edited from **Edit TACACS**; secrets are stored only in
  the OS keyring.
- **Terminal UX**: xterm.js with Fit, Search and Unicode 11 addons, one independent terminal per
  tab, active-terminal find with case-insensitive highlighting, draggable tabs, resizable
  sidebar and notes panel, clipboard-friendly selection and keyboard shortcuts.
- **Appearance and accessibility**: system/dark/light themes, terminal font size (11–20 px),
  whole-interface display scale (75–175%), CSS-variable theming, semantic dialogs/menus, focus
  handling and the About dialog in the status bar.
- **Global Configuration Sync local workflows**: create/join groups, role-based approvals,
  member management, explicit version publishing with integrity/signature validation, full and
  incremental JSON package export, preview/apply import, version restore, tombstones, peer
  records and an audit log. Group name, ID, secret and key fingerprint can be copied from the
  Sync panel; **Show Invitation / Copy Secret** retrieves the keyring-backed secret; and
  **Delete / Leave Group** removes pending or mistyped join requests locally without deleting
  personal data. Group signing secrets live in the OS keyring and personal records are not
  modified. See [docs/SYNC_ARCHITECTURE.md](docs/SYNC_ARCHITECTURE.md).
- **Invitation delivery and one-code join**: share a one-code invitation containing group
  details and Owner receiver addresses, or keep using the manual fields. The Owner PC runs a
  background receiver on TCP ports 47120–47139 that accepts signed join requests and adds pending
  devices to the Members tab; a Refresh button and periodic member reload surface them. A
  signed backup join request code can be pasted under Members when LAN delivery is blocked. The
  receiver uses plaintext TCP (HMAC-signed requests), so use the manual code fallback on untrusted
  networks.

### Implemented core with limited user-facing scope

- **Peer transport core**: an async TCP JSON-line peer listener/client and temporary-host test
  flow exist in `src-tauri/src/sync/transport.rs` and are covered by Rust tests. The Owner
  join-request receiver is wired into the app, while automatic package sync (peer discovery,
  starting/stopping a temporary host from the UI and downloading packages) is still not exposed as
  an end-user workflow. The transport is currently plaintext TCP and uses symmetric HMAC-SHA256
  signing; do not expose it to untrusted networks.

### Planned or experimental (not part of the v0.3.2 feature guarantee)

- SSH, serial and additional protocols behind the session abstraction.
- Backend-captured terminal history and cross-session universal search; regex search and
  optional device-specific live search actions.
- Automatic LAN/Internet sync discovery, NAT traversal, relays, TLS 1.3 transport, Ed25519
  per-device signatures and VPN integration.
- Signed Windows/macOS release packaging and automatic updates (updater artifacts are
  intentionally disabled in v0.3.2).
- Native Fedora/RHEL-family runtime validation of the published RPM package (see
  [docs/RPM_PACKAGING.md](docs/RPM_PACKAGING.md)).

## Screenshots

Screenshots are not yet committed to the repository. The dedicated location for curated release
screenshots is [docs/screenshots/](docs/screenshots/). Screenshots must not show real credentials,
customer names, private addresses or confidential device information.

## Downloads and installation

The v0.3.2 GitHub Release contains the Debian package, Fedora/RHEL-family RPM, Windows NSIS
installer and SHA-256 checksums. Use the version-independent [latest release page](https://github.com/hmntaphuyal/kordexa/releases/latest)
to find the current release.

| Platform | Download | Notes |
| --- | --- | --- |
| Linux x64 — Debian/Ubuntu | [`Kordexa_0.3.2_amd64.deb`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.3.2/Kordexa_0.3.2_amd64.deb) | Published v0.3.2 asset; `sudo apt install ./Kordexa_0.3.2_amd64.deb` |
| Linux x64 — Fedora/RHEL-family | [`Kordexa-0.3.2-1.x86_64.rpm`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.3.2/Kordexa-0.3.2-1.x86_64.rpm) | Published v0.3.2 asset; `sudo dnf install ./Kordexa-0.3.2-1.x86_64.rpm`; built and metadata/payload-validated, not yet runtime-tested on Fedora/RHEL-family |
| Windows x64 | [`Kordexa-Setup-x64.exe`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.3.2/Kordexa-Setup-x64.exe) | Published v0.3.2 NSIS per-user installer built on native Windows CI; not runtime-tested on Windows |
| Checksums | [`SHA256SUMS.txt`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.3.2/SHA256SUMS.txt) | Covers the actual v0.3.2 release assets only |
| All releases | [Latest GitHub Release](https://github.com/hmntaphuyal/kordexa/releases/latest) | Version-independent release page |

### Linux (Debian/Ubuntu x64)

Download `Kordexa_0.3.2_amd64.deb` and `SHA256SUMS.txt` from the v0.3.2 release:

```bash
sha256sum -c --ignore-missing SHA256SUMS.txt
sudo apt install ./Kordexa_0.3.2_amd64.deb
kordexa
```

Uninstall with `sudo apt remove kordexa` (or `sudo apt purge kordexa`). Local application data
in the platform app-data directory (on Linux typically `~/.local/share/org.kordexa.desktop/`) is
intentionally left behind so user data is never deleted silently by an uninstaller. Before
uninstalling, use **Settings → Danger Zone → Reset Application Data** to delete Kordexa data and
Kordexa-owned credential-manager entries, or remove the app-data directory manually. See
[docs/LINUX_BUILD.md](docs/LINUX_BUILD.md).

### Windows (x64)

Run `Kordexa-Setup-x64.exe` from the release assets. The NSIS installer defaults to a per-user
install (no administrator prompt required) and creates Start Menu shortcuts. If Microsoft Edge
WebView2 is missing, the installer downloads the official bootstrapper and requires an internet
connection. Uninstall from **Settings → Apps → Kordexa** or **Apps & Features**.

Native Windows builds are produced by the Windows GitHub Actions workflow and the published
`Kordexa-Setup-x64.exe` in the v0.3.2 release is built on that runner. The installer has not
been installed or executed on Windows; run native Windows install/uninstall/runtime checks before
treating Windows as fully verified. See [docs/WINDOWS_BUILD.md](docs/WINDOWS_BUILD.md) for build
and verification details.

### Linux RPM (Fedora/RHEL-family x64)

The v0.3.2 release publishes `Kordexa-0.3.2-1.x86_64.rpm`, built with Tauri's Rust RPM bundler in
CI on Ubuntu 24.04 without requiring `rpmbuild` or Fedora/RHEL tooling. Its metadata, payload,
dependencies, file modes and digests have been validated in CI and on Debian, but native
Fedora/RHEL-family runtime testing (install, launch, upgrade and removal) is still pending. The
RPM targets Fedora releases that provide `webkit2gtk4.1`/`javascriptcoregtk4.1` (for example
Fedora 44/45) and RHEL/Rocky/AlmaLinux 10 with EPEL 10 enabled.

```bash
sha256sum -c --ignore-missing SHA256SUMS.txt
sudo dnf install ./Kordexa-0.3.2-1.x86_64.rpm
kordexa
```

Uninstall with `sudo dnf remove kordexa`. See [docs/RPM_PACKAGING.md](docs/RPM_PACKAGING.md) for
metadata, dependencies, validation and pending runtime checks.

### Unsigned builds and SHA-256 verification

All current Kordexa installers are **unsigned**: there is no Windows Authenticode signature, GPG
package signature or Linux repository signing configured. Windows SmartScreen or package tools may
warn that the publisher is unknown. `SHA256SUMS.txt` contains SHA-256 checksums for the actual
release installers only. On Linux, download the release files into one directory and run
`sha256sum -c SHA256SUMS.txt` (or `sha256sum -c --ignore-missing SHA256SUMS.txt` for a single
downloaded file). On Windows PowerShell, compare
`(Get-FileHash .\Kordexa-Setup-x64.exe -Algorithm SHA256).Hash.ToLower()` with the matching line in
`SHA256SUMS.txt`.

A SHA-256 checksum verifies file integrity and that the bytes match the published checksum file;
it is **not** a digital signature and does not prove who built or signed the artifact. Always
download release assets from the official GitHub Release page.

## Building from source

Prerequisites: Node.js 20+, npm, Rust 1.94+ and the Tauri 2 platform dependencies.

```bash
npm ci
npm run tauri dev                 # development
npm run tauri build -- --bundles deb       # Linux .deb
npm run tauri build -- --bundles rpm       # Linux RPM (Tauri Rust RPM bundler; no rpmbuild needed)
npm run tauri build -- --bundles nsis      # Windows NSIS (on Windows)
```

Convenience scripts:

```bash
./scripts/verify.sh                  # lint, typecheck, build, fmt, clippy, Rust tests
./scripts/build-linux.sh             # build and stage the .deb into artifacts/ (default)
./scripts/build-linux.sh rpm         # build and stage the .rpm into artifacts/
./scripts/build-linux.sh all         # build and stage both Linux packages
bash scripts/validate-rpm.sh         # validate the staged RPM metadata/payload/digests
pwsh ./scripts/build-windows.ps1     # build and stage Kordexa-Setup-x64.exe on Windows
```

Detailed guides:

- [Building overview](docs/BUILDING.md)
- [Linux build and packaging](docs/LINUX_BUILD.md)
- [RPM packaging (Fedora/RHEL-family)](docs/RPM_PACKAGING.md)
- [Linux packaging and desktop icons](docs/LINUX_PACKAGING.md)
- [Windows build and NSIS installer](docs/WINDOWS_BUILD.md)
- [Release process](docs/RELEASE_PROCESS.md)
- [Development guide](docs/DEVELOPMENT.md)

## Security and privacy

**Telnet is unencrypted.** Credentials, commands and output can be read or modified on the
network path. Kordexa keeps this warning visible but does not encrypt Telnet sessions.

- Saved passwords and TACACS send strings are written only to the OS credential manager, never
  to SQLite, `localStorage`, `sessionStorage`, logs or error messages.
- Exported backups are full SQLite copies of Kordexa configuration and may contain sensitive
  session, folder, TACACS metadata, sync configuration and credential references. They never
  contain passwords or secrets; secrets remain in the OS credential manager on each device.
  Store backups securely and restore only backups you trust.
- Temporary connection passwords exist only in memory and are discarded when the tab closes.
- The Tauri capability set grants only the window, webview-zoom and event permissions used by
  the frontend; there are no shell, filesystem or HTTP plugin permissions. Native save/open
  dialogs and the data-folder reveal action are invoked from the Rust backend through official
  Tauri plugins, not exposed directly to frontend JavaScript.
- The production Content Security Policy restricts scripts, styles, fonts, images and
  connections to the app bundle and Tauri IPC.
- Dependency vulnerabilities and licensing are reviewed in
  [docs/SECURITY_REVIEW.md](docs/SECURITY_REVIEW.md),
  [docs/DEPENDENCY_LICENSE_REVIEW.md](docs/DEPENDENCY_LICENSE_REVIEW.md) and
  [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Data location

Kordexa resolves its storage paths from Tauri's application-data APIs rather than hard-coded
directories. Open **Settings → Data Management** to see the exact active paths for your install.

| Platform | Application data directory (typical) |
| --- | --- |
| Linux | `~/.local/share/org.kordexa.desktop/` (for example `kordexa.db`) |
| Windows | `%APPDATA%\org.kordexa.desktop\` (or the local application-data directory chosen by Tauri) |
| macOS | `~/Library/Application Support/org.kordexa.desktop/` |

The directory can contain the SQLite database (`kordexa.db`) and its WAL/shared-memory sidecars
(`kordexa.db-wal`, `kordexa.db-shm`), webview local storage/cache files and app-owned backups
created by restore (`backups/`). Credentials are stored separately by the OS credential manager
under the Kordexa service name `org.kordexa.desktop`, never in SQLite.

- **Export Backup** uses the SQLite online backup API, offers a timestamped
  `Kordexa-Backup-YYYYMMDD-HHMMSS.db` native save dialog, refuses to overwrite an existing file
  and verifies SQLite integrity and Kordexa schema compatibility before reporting success.
- **Restore Backup** validates the selected file first (SQLite integrity, required Kordexa tables
  and columns, complete known migration history, no broken references, and no newer schema), then
  writes and validates a safety backup under `backups/` before replacing the live database. Active
  terminal connections are stopped first; failure attempts automatic rollback from the safety
  backup. Restore never changes OS credential-manager entries.
- **Danger Zone → Reset Application Data** requires typing `DELETE` plus a second explicit
  confirmation. It closes terminal connections, clears sessions, folders, TACACS entries, sync
  data and settings in a transaction, compacts the SQLite/WAL state, removes app-owned backups,
  clears webview browsing data/local storage, reinitializes defaults and removes only positively
  identified Kordexa-owned credential-manager entries. Keyring cleanup failures or unverifiable
  stores are reported honestly so you can remove remaining entries manually. Unrelated OS
  credential entries and exported backups outside the app-data directory are left untouched.

## Technology stack

| Layer | Technology |
| --- | --- |
| Desktop framework | Tauri 2 |
| Backend | Rust, Tokio, SQLite via bundled `rusqlite`, `keyring` |
| Frontend | React, TypeScript (strict), Vite, xterm.js |
| Linting | Oxlint |
| Persistence | SQLite in the OS app-data directory + OS keyring |
| Packaging | Debian `.deb`, Fedora/RHEL-family `.rpm` (implemented for next release), Windows NSIS installer, GitHub Actions release automation |

## Project structure

```text
.github/                    CI, build, release workflows and issue/PR templates
docs/                       Architecture, build, packaging, security, release and user docs
packaging/linux/            Desktop entry, template and hicolor icon installer
public/assets/branding/     Original Kordexa SVG branding assets
scripts/                    Version check, verification, build and artifact staging scripts
src/                        React + TypeScript frontend
src-tauri/                  Rust backend, SQLite migrations, capabilities and icons
CHANGELOG.md                Release history
THIRD_PARTY_NOTICES.md      Third-party dependency notices
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [User guide](docs/USER_GUIDE.md)
- [Building overview](docs/BUILDING.md)
- [Linux build and packaging](docs/LINUX_BUILD.md)
- [Linux packaging and desktop icons](docs/LINUX_PACKAGING.md)
- [Windows build and NSIS packaging](docs/WINDOWS_BUILD.md)
- [RPM packaging (Fedora/RHEL-family)](docs/RPM_PACKAGING.md)
- [Release process](docs/RELEASE_PROCESS.md)
- [Development guide](docs/DEVELOPMENT.md)
- [Security review](docs/SECURITY_REVIEW.md)
- [Performance notes](docs/PERFORMANCE.md)
- [Dependencies and licences](docs/DEPENDENCIES.md)
- [Dependency licence review](docs/DEPENDENCY_LICENSE_REVIEW.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)
- [Global Sync architecture](docs/SYNC_ARCHITECTURE.md)
- [Roadmap](docs/ROADMAP.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## Licence

Apache License 2.0 — see [LICENSE](LICENSE). Kordexa is an independent implementation and is not
affiliated with or derived from any proprietary terminal product.
