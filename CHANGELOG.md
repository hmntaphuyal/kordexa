# Changelog

All notable changes to Kordexa are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) for releases once versioned.

## [Unreleased]

### Added — Milestone 3: SQLite Session Persistence

- SQLite database created in the OS application-data directory (`kordexa.db`) with WAL mode,
  foreign keys, busy timeout and a transactional, versioned migration runner backed by
  `schema_migrations`.
- Schema for `folders`, `sessions` and `settings`, including constraints, foreign keys
  (`ON DELETE RESTRICT`), case-insensitive unique session names and folder/session indexes.
- Typed Tauri commands and Rust service layer for session CRUD, duplicate naming inputs, folder
  CRUD, nested folder cycle prevention, moving sessions, folder deletion promotion, and app
  settings get/update. Input validation returns typed `{ code, message }` errors.
- Folder deletion policy: direct child folders and sessions are promoted to the deleted folder's
  parent (or root) inside one transaction; descendants keep their own relationships. No silent
  data loss.
- OS credential manager integration via `keyring` (Secret Service, Windows Credential Manager,
  macOS Keychain). SQLite stores only a credential reference; password changes rotate the
  reference and clean up the old entry; deleting a session removes its credential. Missing
  credential-store availability is reported as an error with no plaintext fallback.
- Rust test suite covering migrations (fresh, idempotent, upgrade, rollback, newer schema),
  session/folder CRUD, nested folders, move and invalid references, folder promotion, transaction
  rollback, settings validation, restart persistence, credential lifecycle/cleanup/failure,
  secret redaction and no-secret-at-rest checks.
- Frontend session manager now calls the real backend with loading, error/retry, busy and
  success states while updating only affected records; add/edit session dialogs support username,
  optional password storage/removal, terminal type and timeout fields. Session list search/filter,
  context menus and dialogs remain available.
- Theme and terminal font-size preferences persist to SQLite through typed settings commands,
  retaining a localStorage fallback for browser-only preview.
- Saved-session tabs now open from the Session Manager and show a real local “Not connected”
  session screen; tab metadata follows session edits and closes when sessions are deleted.

### Changed

- Replaced the in-memory session manager and sample session data with SQLite-backed persistence.
- Replaced preview terminal tabs and fake terminal output with honest saved-session tabs that do
  not claim a connection.
- Updated header, empty workspace state, tab bar and context menus to create/open saved sessions.
- Updated README, architecture, roadmap, development and dependency documentation for Milestone 3.

### Removed

- In-memory sample folders/sessions, placeholder preview content, connection-preview labels and
  preview-only styling/copy.

### Added — Milestone 2: Main UI

- Compact application shell with header actions (sidebar toggle, new session, theme toggle,
  settings), collapsible Session Manager, multi-tab terminal workspace and detailed status bar
  (connection state, active session, protocol notice, Telnet warning, theme, version).
- Session Manager sidebar with filter input, expandable nested folders, session status
  indicators, session/folder context menus, add/edit/duplicate/delete actions with validation
  and confirmations.
- Independent xterm.js terminal instances per tab (Fit, Search, Unicode 11 addons), hidden-pane
  persistence, active-tab highlighting, empty workspace state and responsive refitting.
- Universal active-terminal search input (`Search terminal output...`) for arbitrary text with
  case-insensitive highlighting, result count, next/previous navigation (buttons, Enter,
  Shift+Enter), clear (button/Escape) and empty-result handling.
- Settings panel with dark/light theme selection and persisted terminal font-size control
  (11–20px).
- Theme tokens for overlays, inputs, menus, search highlights and light/dark palettes;
  portal-based context menus and modal dialogs.

### Added

- Repository documentation, community and security policies.
- CI workflow for frontend and Rust checks.

## [0.1.0] - 2026-12-19

### Added — Milestone 1: Foundation

- Tauri 2 desktop application scaffold with Rust backend (`kordexa_lib`) and React + TypeScript
  (strict) + Vite frontend.
- Official Kordexa branding assets moved to `public/assets/branding/` without visual changes;
  Tauri application icons generated from `kordexa-icon.svg` for Linux, Windows and macOS.
- Dark and light themes using semantic CSS variables, with persisted selection and automatic
  dark-background/light-background logo selection.
- xterm.js terminal surface with Fit and Unicode 11 addons, theme-aware ANSI palette and
  cleanup on unmount.
- Branded application shell: header, empty Session Manager sidebar, Welcome tab, status bar with
  Telnet unencrypted notice.
- Least-privilege Tauri capability configuration (only `core:window:allow-set-theme`), strict CSP
  and typed `app_info` command.
- Initial Rust unit test and architecture/development/roadmap documentation.

[Unreleased]: https://github.com/hmntaphuyal/kordexa/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/hmntaphuyal/kordexa/releases/tag/v0.1.0
