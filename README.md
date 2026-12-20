# Kordexa

**Connect. Control. Command.**

Kordexa is a lightweight, modern, open-source, cross-platform terminal emulator and network
management application designed for network engineers, ISP operators, OLT engineers and
infrastructure administrators. It aims to be a fast, focused, free alternative to heavyweight
commercial terminal clients, with first-class support for network engineering workflows.

Kordexa is licensed under the [Apache License 2.0](LICENSE).

> **Project status — Milestone 3 (SQLite Session Persistence) complete.**
> Kordexa now saves sessions, nested folders and application settings in a local SQLite database
> using versioned migrations. Passwords are stored only in the operating system credential
> manager; SQLite keeps a non-sensitive credential reference. The title bar connection is not
> implemented yet — tabs open saved sessions and clearly show “Not connected” until the Telnet
> engine arrives in Milestone 4. See [docs/ROADMAP.md](docs/ROADMAP.md).

## Current features

- Tauri 2 desktop application with a Rust backend and React + TypeScript + Vite frontend.
- **SQLite persistence** in the OS application-data directory with transactional migrations
  (`schema_migrations`), foreign keys and check constraints. Tables: `sessions`, `folders`,
  `settings` (plus the migration table). No raw SQL is exposed over IPC.
- **Session Manager**: create, edit, duplicate, move (via folder selection), search/filter and
  delete saved Telnet sessions; create, rename and delete nested folders. Session names are
  unique case-insensitively. Deleting a folder promotes its direct child folders and sessions to
  the deleted folder's parent instead of deleting them. Loading, error, retry and save-in-progress
  states are handled in the UI.
- **Credential management**: optional password storage through the OS credential manager
  (`keyring`: Secret Service on Linux, Credential Manager on Windows, Keychain on macOS).
  SQLite stores only a reference and the frontend only learns whether a credential exists.
  Password changes rotate the reference and delete the old entry; deleting a session removes its
  credential. If secure storage is unavailable, Kordexa reports an error and never falls back to
  plaintext.
- **Persisted preferences**: theme (dark/light) and terminal font size (11–20px) are written to
  the SQLite `settings` table, with localStorage kept as a browser-preview fallback.
- Dark (default) and light themes driven by CSS variables, with automatic logo selection for the
  active theme (dark-bg / light-bg brand assets).
- Compact application header with sidebar toggle, new session action, theme toggle and settings
  panel (theme, terminal font size, storage information and Telnet security notes).
- Collapsible Session Manager sidebar with filter input, expandable hierarchical folders,
  disconnected status indicators and session/folder context menus.
- Multi-tab terminal workspace with independent xterm.js instances (Fit, Search and Unicode 11
  addons), active-tab highlighting, ANSI palette, responsive sizing and an empty workspace state.
  Tabs represent saved sessions; each shows an honest local “Not connected” screen until the
  Telnet engine is implemented.
- One universal search input (`Search terminal output...`) for arbitrary text in the active tab,
  with case-insensitive matching, highlighted results, match count, next/previous navigation
  (buttons, Enter / Shift+Enter), clear (button or Escape) and empty-result handling.
- Status bar showing connection state (`Not connected`), active session, protocol/Telnet notice,
  Telnet-unencrypted warning, theme and application version.
- Application icons generated from `public/assets/branding/kordexa-icon.svg` for Linux, Windows
  and macOS packaging.
- Restrictive Tauri capability set (no shell, filesystem or HTTP permissions).
- Typed Rust Tauri commands for sessions, folders, settings, credentials and application info.

## Planned features

- Multiple simultaneous Telnet sessions in tabs with independent buffers, a real async Telnet
  engine, negotiation (IAC, NAWS) and connection/reconnect controls.
- Capture of full terminal output in the backend for universal search across sessions.
- Linux AppImage and Debian packages, followed by Windows and macOS builds.
- Future protocol support (SSH, serial) behind a protocol-agnostic session layer.

## Security note

**Telnet is unencrypted.** Credentials, commands and terminal output sent over a Telnet session
can be read or modified by anyone on the network path. Kordexa will warn clearly for Telnet
sessions and never implies that Telnet traffic is protected. Saved passwords are never written to
SQLite, localStorage, sessionStorage, debug output or application logs. See
[SECURITY.md](SECURITY.md).

## Technology stack

| Layer               | Technology                                             |
| ------------------- | ------------------------------------------------------ |
| Desktop framework   | Tauri 2                                                |
| Backend             | Rust, SQLite via `rusqlite` (bundled), `keyring`       |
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
  src/services/            Validation + database/credential orchestration
docs/                      Architecture, development guide, roadmap, dependency licences
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Development guide](docs/DEVELOPMENT.md)
- [Roadmap](docs/ROADMAP.md)
- [Dependencies and licences](docs/DEPENDENCIES.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security policy](SECURITY.md)

## Licence

Apache License 2.0 — see [LICENSE](LICENSE). Kordexa is an independent implementation and is not
affiliated with or derived from SecureCRT or any other proprietary terminal product.
