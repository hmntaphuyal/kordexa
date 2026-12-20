# Kordexa

**Connect. Control. Command.**

Kordexa is a lightweight, modern, open-source, cross-platform terminal emulator and network
management application designed for network engineers, ISP operators, OLT engineers and
infrastructure administrators. It aims to be a fast, focused, free alternative to heavyweight
commercial terminal clients, with first-class support for network engineering workflows.

Kordexa is licensed under the [Apache License 2.0](LICENSE).

> **Project status — core desktop milestones implemented.**
> Kordexa includes SQLite-backed sessions/folders/settings, OS-keyring credentials, a real async
> Telnet engine with negotiation and reconnect, temporary in-memory connections, a dense native-style
> desktop UI with light/dark/system themes and display scaling, TACACS buttons, global sync core,
> and Linux packaging/icon integration. See [docs/ROADMAP.md](docs/ROADMAP.md).

## Current features

- Tauri 2 desktop application with a Rust backend and React + TypeScript + Vite frontend.
- **Real async Telnet engine** (Tokio + `futures-util`) with RFC-style negotiation (IAC, ECHO,
  SGA, NAWS, terminal type), configurable connect timeout, clean disconnect, reconnect and
  remote-close handling, per-tab resources and bounded, efficient output delivery.
- **Mandatory unencrypted Telnet warning** before every saved-session, reconnect or temporary
  connection. No sensitive data is logged.
- **Temporary Telnet connections**: quick-connect dialog (host, port, optional username/password,
  terminal type, timeout) using in-memory-only state and credentials; temporary tabs are clearly
  marked `TEMP`, never touch SQLite, and discard credentials on close.
- **SQLite persistence** in the OS application-data directory with transactional migrations
  (`schema_migrations`), foreign keys and check constraints. Tables: `sessions`, `folders`,
  `settings`, TACACS and sync tables (plus the migration table). No raw SQL is exposed over IPC.
- **Session Manager**: create, edit, duplicate, move (via folder selection), search/filter and
  delete saved Telnet sessions; create, rename and delete nested folders. Session names are
  unique case-insensitively. Deleting a folder promotes its direct child folders and sessions to
  the deleted folder's parent instead of deleting them.
- **Credential management**: optional password storage through the OS credential manager
  (`keyring`: Secret Service on Linux, Credential Manager on Windows, Keychain on macOS).
  SQLite stores only a reference and the frontend only learns whether a credential exists.
  Password changes rotate the reference and delete the old entry; deleting a session removes its
  credential. If secure storage is unavailable, Kordexa reports an error and never falls back to
  plaintext.
- **Per-TACACS credential manager & button bar**: reusable login entries, OS-keyring storage,
  sync inclusion/exclusion control, login autofill and Send String buttons.
- **Global Configuration Sync (core)**: groups, members/roles, signed versions, audit log,
  portable package preview/import/export operations and peer management.
- **Persisted preferences**: theme (`system`, `dark`, `light`), terminal font size (11–20px) and
  interface display scale (75–175%) are written to the SQLite `settings` table, with localStorage
  kept as a browser-preview fallback. Display scale applies to the whole WebView (including
  terminals) via the native zoom API and refits terminal views.
- **Dense native-style desktop UI**: compact app menu bar (File/Edit/View/Session/Tools/Help),
  resizable session sidebar tree, draggable/reorderable terminal tabs, terminal find overlay,
  notes/TACACS bottom panel, compact status bar, accessible context menus/dialogs, native
  window decorations, persisted window geometry, and keyboard shortcuts. Minimum window 900×560.
- **Themes**: system-following by default with explicit dark/light overrides.
- **App icon & Linux identity**: bold high-contrast application icon generated for every Tauri
  target, hicolor PNG/SVG installer, desktop entry with `StartupWMClass`, and Linux bundle config
  including all icon sizes.
- Restrictive Tauri capability set (no shell or filesystem permissions; explicit window/webview
  permissions only).
- Typed Rust Tauri commands for sessions, folders, settings, credentials, Telnet, TACACS, sync
  and application info.

## Planned features

- SSH, serial and additional protocols behind the protocol-agnostic session layer.
- Backend capture of full terminal output for universal search across sessions.
- Windows and macOS release packaging and signing.
- Further Global Sync networking (Ed25519 + TLS 1.3 + VPN) and cross-device frontend flows.

## Security note

**Telnet is unencrypted.** Credentials, commands and terminal output sent over a Telnet session
can be read or modified by anyone on the network path. Kordexa warns clearly before every Telnet
connection and never implies that Telnet traffic is protected. Saved passwords are never written
to SQLite, localStorage, sessionStorage, debug output or application logs; temporary passwords
live only in memory until the tab closes. See [SECURITY.md](SECURITY.md).

## Technology stack

| Layer               | Technology                                             |
| ------------------- | ------------------------------------------------------ |
| Desktop framework   | Tauri 2                                                |
| Backend             | Rust, Tokio, SQLite via `rusqlite` (bundled), `keyring` |
| Frontend            | React, TypeScript (strict), Vite                       |
| Terminal emulator   | xterm.js + Fit, Search and Unicode 11 addons           |
| Styling             | Modern CSS with semantic CSS variables                 |
| Persistence         | SQLite in the OS app-data directory + OS keyring       |

## Getting started

### Prerequisites

- Node.js 20 or newer and npm
- Rust 1.89 or newer (installed through [rustup](https://rustup.rs))
- Platform build dependencies for Tauri 2
- A running OS credential service for password storage (e.g. Secret Service / gnome-keyring on
  Linux). Sessions without stored passwords work without it.

On Debian/Ubuntu:

```bash
sudo apt update
sudo apt install -y \
  build-essential curl wget file libssl-dev libxdo-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

Full setup details, including Windows and macOS notes, are in
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

### Run in development

```bash
npm install
npm run tauri dev
```

### Build

```bash
npm run tauri build            # application + platform bundles
npm run tauri build -- --no-bundle  # executable only
```

### Checks

```bash
npm run typecheck
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

### Data location

Kordexa creates `kordexa.db` inside the platform application-data directory returned by Tauri
(`app.path().app_data_dir()`). On Linux with the default configuration this is typically
`~/.local/share/org.kordexa.desktop/kordexa.db` (respecting `XDG_DATA_HOME`). Credentials are
stored separately by the OS credential manager, never in this database.

## Project structure

```text
public/assets/branding/    Official Kordexa SVG logos and icon source assets
src/
  components/              React UI (layout, session manager, terminal, search, settings, branding)
  hooks/                   Theme, terminal tabs/settings and SQLite-backed session manager hooks
  services/                Typed Tauri command wrappers and session tree/filter utilities
  styles/                  CSS variables, reset and layout/sidebar/workspace/overlay/terminal styles
  terminal/                xterm.js palette, search-decoration tokens and not-connected session screen
  types/                   Shared TypeScript types
src-tauri/
  capabilities/            Least-privilege Tauri capabilities
  icons/                   Generated application icons from the supplied SVG
  src/commands/            Typed Rust commands exposed over Tauri IPC
  src/database/            SQLite connection, migrations and repositories
  src/credentials/         CredentialStore abstraction and OS keyring implementation
  src/services/            Validation + database/credential/Telnet orchestration
  src/telnet/              Async Telnet protocol parser, negotiation and connection manager
  src/tacacs/              TACACS Send String parser and command execution helpers
  src/sync/                Global configuration sync core
packaging/linux/           Desktop entry and hicolor icon installer
docs/                      Architecture, user guide, Linux packaging, development, roadmap, licences
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Development guide](docs/DEVELOPMENT.md)
- [User guide](docs/USER_GUIDE.md)
- [Linux packaging & desktop icons](docs/LINUX_PACKAGING.md)
- [Roadmap](docs/ROADMAP.md)
- [Dependencies and licences](docs/DEPENDENCIES.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## Licence

Apache License 2.0 — see [LICENSE](LICENSE). Kordexa is an independent implementation and is not
affiliated with or derived from SecureCRT or any other proprietary terminal product.
