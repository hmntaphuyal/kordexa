# Kordexa Architecture

This document describes the design of Kordexa, including implemented desktop features and planned modules.

## 1. Overview

Kordexa is a single-window Tauri 2 desktop application:

```text
┌──────────────────────────────────────────────────────────────┐
│ React + TypeScript UI (WebView)                              │
│  MenuBar · SessionManager · Tabs · TerminalView · Search     │
│  StatusBar · SettingsPanel                                   │
└───────────────────────────┬──────────────────────────────────┘
                            │ Tauri IPC (typed invoke commands)
┌───────────────────────────┴──────────────────────────────────┐
│ Rust backend (Tauri runtime)                                 │
│  commands/   services/   database/   credentials/            │
│  data_management/  validation/ models/ error/ state/         │
└───────────────┬──────────────────────────┬───────────────────┘
                │                          │
       ┌────────▼─────────┐       ┌────────▼──────────────────┐
       │ SQLite kordexa.db│       │ OS credential manager      │
       │ (app data dir)   │       │ (keyring, no fallback)     │
       └──────────────────┘       └───────────────────────────┘
```

- The **frontend** owns presentation and xterm.js rendering. It never touches sockets, files or
  databases directly; it calls typed Tauri commands through `src/services/backend.ts`.
- The **Rust backend** owns persistence, validation, credential storage, Telnet networking and
  connection lifecycle, TACACS helpers, the sync core, and all destructive data management
  (bulk cleanup, validated backup/restore and application-data reset).
- Tauri capabilities are explicitly allow-listed. No shell, filesystem or HTTP plugin
  permissions are granted; the only core permission currently granted is
  `core:window:*` geometry/theme permissions, `core:webview:allow-set-webview-zoom` for display
  scaling, and `core:event:*` for Telnet event delivery.

## 2. Implemented modules

### Frontend

| Path | Responsibility |
| --- | --- |
| `src/App.tsx` | Application shell composition: SQLite-backed session manager state, tab state, workspace, status bar and settings |
| `src/components/layout/MenuBar.tsx` | Compact native-style application menus (File/Edit/View/Session/Tools/Help), toolbar actions and zoom controls |
| `src/components/layout/StatusBar.tsx` | Compact 24px status bar: connection state, active tab/target, protocol/encoding, terminal size, Telnet-unencrypted warning, About button and version |
| `src/components/session-manager/SessionManager.tsx` | Sidebar container: loading/error/retry states, filter, add actions, tree, context menus, dialogs and delete confirmation |
| `src/components/session-manager/SessionTree.tsx`, `FolderItem.tsx`, `SessionItem.tsx` | Hierarchical folder/session rendering, filter states, status indicators and context-menu triggers |
| `src/components/session-manager/SessionFormDialog.tsx` | Validated session add/edit form including username, optional password set/remove, terminal type and timeout; stays open with a saving state and surfaces backend errors |
| `src/components/session-manager/FolderFormDialog.tsx` | Validated folder add/edit dialog with parent selection and cycle prevention |
| `src/components/common/ContextMenu.tsx`, `Modal.tsx`, `ConfirmDialog.tsx`, `icons.tsx` | Accessible portal menus/dialogs and shared inline icons |
| `src/components/settings/SettingsPanel.tsx`, `DataManagementSections.tsx`, `ThemeToggle.tsx` | Settings drawer (four named theme palettes plus System, terminal font family/size/weight/line-height/ligatures with live preview/reset, semantic highlighting toggle, interface display scale, Updates section, storage overview, Data Management cleanup/backup/restore, Danger Zone reset and Telnet security notes) and header theme action |
| `src/components/terminal/TerminalWorkspace.tsx` | Tab bar, toolbar, empty state, hidden-but-mounted panes and active-terminal handle registry |
| `src/components/terminal/TerminalTabBar.tsx`, `TerminalToolbar.tsx` | Saved-session tab bar/toolbar; tabs are never labelled as demo/preview |
| `src/components/terminal/TerminalView.tsx`, `src/terminal/terminalTheme.ts`, `terminalFonts.ts`, `semanticHighlight.ts` | xterm.js lifecycle wrapper (Terminal + Fit + Unicode 11 + Search addons) per tab; CSS-token palette, font stack/weight/line-height/ligature application and bounded viewport-only semantic decorations/markers |
| `src/components/search/TerminalSearch.tsx` | Single universal search input with highlights, count and next/previous navigation |
| `src/components/sync/TacacsDialog.tsx`, `TacacsImportDialog.tsx`, `SyncPanel.tsx` | TACACS credential management, button-bar text import dialog and Global Sync local group/version/export/import/audit workflows |
| `src/components/updater/UpdaterSection.tsx`, `UpdaterNotice.tsx`, `UpdateConfirmDialog.tsx`, `updaterFormat.ts` | Signed updater UI: version/timestamps, auto-check toggle, manual check, conditional Update Now/Later, notes, progress, errors, dismissible notice and active-session restart confirmation |
| `src/components/layout/BottomBar.tsx` | Notes panel and TACACS button bar with Add/Import context menu and Send String execution; Notes text persists locally and Send delivers CRLF-normalized text to the active session |
| `src/hooks/useTheme.ts` | Theme state (`system` plus `kordexa-dark`/`kordexa-light`/`classic-terminal`/`high-contrast` with legacy `dark`/`light` migration), `data-theme` application, SQLite persistence with localStorage fallback, native title-bar sync |
| `src/hooks/useSessionManager.ts` | Async SQLite-backed session/folder state: local updates (no full reload), loading/error states, expansion, duplicate naming and folder delete results |
| `src/hooks/useTerminalTabs.ts` | Open saved-session tabs, session-to-tab reuse, metadata sync on edit and close on delete, neighbour fallback |
| `src/hooks/useTerminalSettings.ts` | Persisted terminal font family, size (11–20 px), weight (300–700), line height (0.9–2.0), ligatures, semantic highlighting and interface display scale (75–175%) in SQLite with localStorage fallback; applies native webview zoom; probes font availability best-effort |
| `src/hooks/useUpdater.ts` | Updater event listener and snapshot state, 24-hour automatic check scheduling, in-flight guard, dismiss-per-version persistence and install orchestration |
| `src/services/backend.ts` | Typed wrappers for every Tauri command and safe error-message extraction; desktop-only guard for persistence |
| `src/services/sessionTree.ts` | Hierarchical tree building, name/host filter, folder options for forms and child counts |
| `src/terminal/terminalTheme.ts` | Reads CSS custom properties into an xterm.js `ITheme`, semantic colour tokens and search-decoration palette |
| `src/styles/theme.css` | Semantic CSS variables for the four named themes (plus legacy aliases), ANSI colours, terminal tokens and search/semantic highlight palettes |
| `src/styles/global.css` | Reset, shared controls, inputs, buttons and search-field primitives |
| `src/styles/app.css`, `sidebar.css`, `workspace.css`, `overlays.css`, `terminal.css` | Layout, sidebar, workspace/tabs/toolbar, menus/modals/settings, terminal styling |
| `src/types/` | Shared strict TypeScript models for app info, sessions/folders, terminal tabs/handles, data management, themes and updater snapshots |

Frontend design decisions:

- **No terminal state in React.** Each `TerminalView` creates its own xterm.js `Terminal`,
  Fit, Unicode 11 and Search addon instances, kept in refs. Output never enters React state and
  terminal buffers stay alive while their tab is inactive (panes are hidden, not unmounted), so
  each tab's scrollback and search results remain independent. Only the active tab's
  `TerminalHandle` is passed to the universal search component.
- **Registry, not re-renders.** `TerminalWorkspace` keeps a `Map<tabId, TerminalHandle>` and
  updates the active handle only when tabs mount, unmount or switch. Hidden panes produce no
  terminal output updates and are refitted when they become visible or font size/display scale changes.
- **Search architecture.** One search input targets the active terminal handle through
  `@xterm/addon-search` (`caseSensitive: false`, `regex: false`), reading highlight colours from
  CSS tokens. The handle-based API is designed to fan out to captured output across sessions
  when cross-session captured search is implemented, without adding text-type-specific logic.
- **Backend-backed session state.** `useSessionManager` loads from SQLite on mount (with loading,
  error/retry and dismiss states). Mutations call typed commands and update only affected
  records locally; failed requests surface backend messages and leave state unchanged. Dialogs
  keep open while saving.
- **Theme tokens only.** Components use semantic CSS variables from `theme.css`. xterm reads the
  same variables after the theme attribute is applied (via `useLayoutEffect`) so the canvas,
  search highlights and terminal palette always match. The only literal hex values outside
  `theme.css` are defensive fallbacks in `src/terminal/terminalTheme.ts`.
- **Settings persistence.** Theme, font size and display scale are written to SQLite via `update_app_settings`
  and loaded via `get_app_settings` at startup. `localStorage` remains as a fallback for the
  browser-only Vite preview (where Tauri IPC is absent).
- **Data Management UX.** The Settings panel shows live overview metadata, confirms every
  destructive action in an accessible modal, prevents duplicate submissions while a command is
  running, refreshes overview/session/TACACS state only after backend success, and displays all
  warnings (including keyring cleanup limitations) before the reset reload action. Reset clears
  Kordexa-prefixed `localStorage` keys and reloads the webview after the user acknowledges the
  result; restore closes all terminal tabs and reloads session/TACACS state.
- **Terminal clipboard.** Selection auto-copy writes to the native OS clipboard through the
  typed `clipboard_write_text` command. Right-click (`contextmenu` capture phase), `Ctrl+Shift+V`
  and `Shift+Insert` focus the terminal and read `clipboard_read_text`, then pass the text through
  xterm's paste pipeline so bracketed-paste mode and newline normalization apply. Right-click is
  handled before xterm's own context-menu handler so the selection cannot overwrite the current
  clipboard before paste. If native access fails, the webview clipboard and finally the last
  terminal auto-copy are fallback paths; an empty or non-text clipboard pastes nothing.
- **Cleanup.** On unmount the `ResizeObserver` is disconnected, pending animation frames are
  cancelled, the handle is unregistered and the terminal with all addons is disposed, preventing
  leaks across tab open/close cycles.
- **Security baseline.** `index.html` contains no inline scripts. A strict CSP is configured for
  production and a dev-only CSP additionally allows Vite HMR on localhost.
- **Brand assets.** Branding SVGs live under `public/assets/branding/`. Tauri icons under
  `src-tauri/icons/` are generated from the high-contrast `kordexa-icon.svg` with
  `npx tauri icon`.

### Backend

| Path | Responsibility |
| --- | --- |
| `src-tauri/src/main.rs` | Native entry point |
| `src-tauri/src/lib.rs` | Tauri builder, SQLite/credential state setup, command registration, fatal startup error reporting |
| `src-tauri/src/commands/` | Thin typed Tauri commands grouped by `sessions`, `folders`, `settings`, `credentials`, `clipboard`, `data_management`, `telnet` (compatibility facade for the terminal core), `updater`, `tacacs`, `sync` and `app_info` |
| `src-tauri/src/services/mod.rs` | `KordexaService`: validation, database/credential orchestration, credential rotation/rollback and RAII maintenance guard serializing destructive data-management operations |
| `src-tauri/src/data_management/` | Overview queries, transactional bulk deletes, tombstone/credential cleanup, SQLite online backup export/validation/restore, safety backup/rollback, scoped reset and owned-keyring cleanup reporting |
| `src-tauri/src/database/` | `Database` connection wrapper, migration runner, typed repositories (`sessions`, `folders`, `settings`) |
| `src-tauri/src/database/migrations/001_initial_schema.sql` | Version 1 schema |
| `src-tauri/src/credentials/` | `CredentialStore` trait (including positively owned bulk cleanup), `OsCredentialStore` via `keyring`/`keyring-core`, tests-only `MemoryCredentialStore` |
| `src-tauri/src/validation.rs` | Input normalization and validation rules shared by all commands |
| `src-tauri/src/models.rs` | IPC request/response types with redacted `Debug` implementations for secrets |
| `src-tauri/src/error.rs` | Typed `AppError` serialized as `{ code, message }` |
| `src-tauri/src/terminal/` | Native terminal core: centralized `TerminalManager` lifecycle/input routing/bounded output buffering/state events, secret-free `TerminalSession` metadata plus transient credentials, typed state/error/events and input/output modules |
| `src-tauri/src/terminal/protocol/` | Protocol abstraction (`traits.rs`) and Telnet implementation (`telnet/mod.rs`: incremental parser/negotiator, NAWS/TTYPE, NVT input encoding) |
| `src-tauri/src/tacacs/` | TACACS Send String parser, button-bar text import parser/transactional importer and command execution helpers |
| `src-tauri/src/sync/` | Global configuration sync core |
| `src-tauri/src/updater.rs` | `UpdaterManager` state machine, HTTPS/semver/signature metadata validation, progress events, verified download/install and restart flow |
| `src-tauri/src/commands/clipboard.rs` | Managed `ClipboardManager` using in-process `arboard` text clipboard access (`wayland-data-control` on Linux) with async commands on a blocking worker thread and clean exit handoff |
| `src-tauri/src/state.rs` | Managed `AppState` holding the service, credential store, native `TerminalManager` and updater initialization; `ClipboardManager` is managed alongside it |
| `src-tauri/src/tests.rs`, `src-tauri/src/data_management/tests.rs` | Rust tests for migrations, CRUD, credentials, persistence, rollback, bulk deletion semantics, sync tombstones, backup/restore validation and reset reporting |
| `src-tauri/capabilities/default.json` | Capability scoped to the `main` window with minimal permissions |

#### Native terminal core

- `src-tauri/src/terminal/` owns terminal connection lifecycle, protocol/I/O routing, session
  state, bounded buffering, search, timeout/reconnect handling and cleanup. `TerminalManager`
  validates unique terminal IDs (also sent as the legacy `connectionId` field), supports multiple
  independent sessions, queues ordered FIFO input on a bounded 256-command channel with
  `try_send` backpressure (`AppError::Conflict` when full), caps pending writes at 2 MiB, coalesces
  best-effort resize hints, tracks cancellation handles, removes registrations when tasks end
  (including drop/panic guards), and tears down all sessions on disconnect, restore, reset or
  updater install. One terminal ending does not affect unrelated terminals.
- Output is batched before emission (flush at 8 KiB or 20 ms, whichever comes first) and retained
  output stays bounded at 1 MiB per session. `terminal_search` searches the bounded native output
  history with byte-oriented matching, a 256-character query limit and a bounded result count
  without transferring full history or mutating renderer bytes. `TerminalSession` stores the
  unique terminal ID, optional saved-session ID, protocol ID, target metadata
  (`session`/`temporary`, host, port), connection state, timestamps, configuration and bounded
  output. Credentials are carried separately in a transient `TerminalCredentials` value consumed
  by the connection task and always redacted from `Debug` output; they are never fields on
  session or snapshot structures and never enter events, logs or storage.
- `terminal/protocol/traits.rs` defines `TerminalProtocol` (`feed`, `encode_input`,
  `update_window_size`, `protocol_id`). The Telnet parser/negotiator lives under
  `terminal/protocol/telnet/` behind that trait so future protocols and renderer changes do not
  require rewriting lifecycle, buffering or event code. `events.rs` retains the existing
  `telnet:event` channel (base64 output plus state events) while React/xterm.js remains the
  presentation layer; `terminal_list` and `terminal_read_output` expose secret-free session
  snapshots and bounded native output snapshots for later frontend/search migration.

#### Storage and migrations

- On startup, `lib.rs` resolves `app.path().app_data_dir()`, creates the directory if needed and
  opens `kordexa.db`. If the directory cannot be created, migrations fail or the schema is
  incompatible, startup logs a clear error and exits rather than running against an unknown
  database. The database is never placed in the installation directory.
- Connections enable `PRAGMA foreign_keys = ON`, `PRAGMA busy_timeout = 5000` and (for on-disk
  databases) `PRAGMA journal_mode = WAL`.
- `database/migrations.rs` maintains `schema_migrations(version, name, applied_at)`. Each pending
  migration runs inside a single transaction with its insert, so a failure rolls back completely.
  Re-running is idempotent. A database whose highest applied version is newer than the binary
  supports is rejected, as is an incomplete migration history (missing version below the
  highest applied version).
- Migration `001_initial_schema` creates:
  - `folders(id, name, parent_id, created_at, updated_at)` with a self-referencing
    `parent_id -> folders(id) ON DELETE RESTRICT`, a check preventing self-parenting and a name
    length check; index on `parent_id`.
  - `sessions(id, name, host, port, protocol, username, credential_reference, terminal_type,
    timeout_seconds, folder_id, created_at, updated_at)` with `folder_id -> folders(id)
    ON DELETE RESTRICT`, check constraints for name/host/port/terminal type/timeout, a unique
    case-insensitive index on `name` (`COLLATE NOCASE`) and an index on `folder_id`. `protocol`
    is constrained to `telnet` for now.
  - `settings(key, value, updated_at)` for persisted application preferences.
- No SQL is exposed over IPC. Repositories use parameter binding only.
- Folder deletion uses a transaction that first promotes the deleted folder's direct child
  folders and sessions to the deleted folder's parent (or root), then deletes the folder. The
  command returns `FolderDeleteResult` with moved folder/session IDs and the new parent so the
  frontend can update locally; descendants keep their relationships. Cycle checks prevent a
  folder from being moved into its own subtree.
- Session names are globally unique case-insensitively; duplicates are rejected with a typed
  `conflict` error. The duplicate action in the UI proposes `Name (copy)`, `Name (copy 2)`, etc.

#### Data management, backup and reset

- `data_management` discovers the directory and database path from `Database` (populated from
  Tauri's `app.path().app_data_dir()`); no platform path is hard-coded. Overview reports file
  and WAL sizes, row counts, `PRAGMA quick_check(1)`, journal mode, schema version and last
  successful backup metadata stored in `settings` (`last_backup_at`, `last_backup_path`).
- All destructive operations are implemented and validated in Rust. A `KordexaService`
  `AtomicBool` maintenance guard (RAII `MaintenanceGuard`) returns `AppError::Conflict` for
  overlapping maintenance operations and is held for the full command; the database connection
  mutex serializes SQLite access.
- Bulk operations run in SQLite transactions with foreign keys enabled and parameterized SQL.
  Deleting sessions/folders records shared sync tombstones when permitted (failure becomes a
  non-fatal warning and preserves sync records); deleting sessions/shared sessions cleans session
  credential references only when no remaining session or TACACS row references the same opaque
  key. Folder deletes break parent links leaf-first or before bulk deletion to respect RESTRICT
  constraints; deleting all folders moves sessions to `folder_id = NULL` without touching
  session rows or secrets.
- Export uses `rusqlite`'s SQLite online backup API (`Connection::backup`) to capture active WAL
  pages, reserves a new destination with `create_new` (refusing overwrite with a conflict
  error), converts the standalone file to `DELETE` journal mode, validates integrity/schema and
  records metadata. Native save/open dialogs and folder reveal run in async Rust commands using
  `tauri-plugin-dialog` and `tauri-plugin-opener`; frontend capabilities are unchanged.
- Restore validates the selected file read-only first: SQLite integrity, required Kordexa tables
  and columns by migration version, complete known migration prefixes, exact migration names,
  rejection of newer schemas, and `PRAGMA foreign_key_check`. Only after validation does it create
  and validate a pre-restore safety backup under `<app_data_dir>/backups/`, shut down active
  Telnet connections, then use the SQLite backup API with a read-only source to replace the live
  database, rerun compatible migrations and re-check integrity/foreign keys. Any failure attempts
  rollback from the safety backup and reports both errors if rollback also fails. OS keyring
  entries are untouched; backups include metadata/references only.
- Reset requires typed `DELETE` and `second_confirmed` in the backend request. The command
  validates this input, shuts down all Telnet connections, clears sync child tables/groups,
  sessions, folders, TACACS rows and settings in one transaction, then runs `VACUUM`, a truncating
  WAL checkpoint and integrity/emptiness checks; failures after commit are reported as warnings
  rather than silent success. It removes only `<app_data_dir>/backups/` app-owned files, asks the
  frontend to clear Kordexa `localStorage` keys, calls `WebviewWindow::clear_all_browsing_data`
  and reports whether webview cleanup succeeded. Keyring cleanup enumerates entries owned by
  service `org.kordexa.desktop` (Linux/macOS) or matching the owned service suffix on Windows,
  verifies ownership, deletes only those entries, and returns deleted/failed counts; when safe
  enumeration is unavailable it falls back to known database/keyring references and reports
  `manual_cleanup_required` with a manual-cleanup message. Unrelated OS credentials and exported
  files outside the app-data directory are never touched.
- Data Management tests cover bulk deletion preservation semantics, nested empty folders,
  credential reference reuse, sync tombstones, WAL-consistent exports, no-overwrite
  protection, corrupt/foreign/newer/broken-reference backup rejection, older-schema upgrade,
  restore confirmation/safety backup, transaction rollback, reset scope, keyring failure
  reporting, maintenance conflicts and overview refresh. Logs are metadata-only and never include
  secrets.

#### Credential handling

- Passwords are never persisted in SQLite, localStorage, sessionStorage, logs or error messages.
  `sessions.credential_reference` contains only a non-sensitive UUID-based lookup key
  (`session:<sessionId>:<uuid>`); `credential_reference` is skipped during serialization and the
  frontend receives only `hasCredential: boolean`.
- `OsCredentialStore` stores secrets through the `keyring` crate (service name
  `org.kordexa.desktop`): Secret Service on Linux, Windows Credential Manager and macOS Keychain.
  `CredentialStore` abstracts it so tests use an in-memory implementation.
- Create/update flows in `KordexaService` write the new secret to the OS store before updating
  SQLite. If the database write fails, the newly written secret is deleted. On successful
  rotation or removal, the old secret is deleted. Deleting a session removes its secret after
  the row is deleted.
- Missing credential-store availability is reported as a typed `credential` error with a clear
  message (“Kordexa will not store passwords in plain text”). There is deliberately no plaintext
  fallback file or column. Sessions without passwords work when no keyring is available.
- `set_session_credential` and `delete_session_credential` are also exposed as explicit typed
  commands, alongside optional `password` / `clearCredential` fields on session create/update.
- TACACS button-bar text imports parse `Z:"Section"` headers and `SEND,` CSV entries in Rust.
  Double-escaped Send String sequences from imported files (such as `\\n` for newline/Enter) are
  normalized to canonical single escapes before storage, and the Send String parser also accepts
  both forms for previously imported entries. Preview responses contain only labels, button bars,
  colours and `hasSecret`; send strings are written to the OS keyring before a transactional
  SQLite insert, cleaned up on failure, and skipped with non-secret warnings when a label already
  exists. The explicit
  `get_tacacs_send_string` command loads a stored Send String only when the Edit TACACS dialog is
  opened; list, preview, sync and export responses never contain Send String values.

#### Tauri commands

| Command | Input | Output |
| --- | --- | --- |
| `app_info` | none | `{ name, version, tagline }` |
| `clipboard_read_text` / `clipboard_write_text` | none / `text` | current OS clipboard plain text (empty when absent/non-text) / `()`; runs on a blocking worker thread |
| `list_sessions` | none | `Session[]` |
| `create_session` | `input: SessionInput` | `Session` |
| `update_session` | `id`, `input: SessionInput` | `Session` |
| `delete_session` | `id` | `()` |
| `move_session` | `id`, `folderId: string \| null` | `Session` |
| `list_folders` | none | `Folder[]` |
| `create_folder` | `input: FolderInput` | `Folder` |
| `update_folder` | `id`, `input: FolderInput` | `Folder` |
| `delete_folder` | `folderId` | `{ deletedFolderId, movedFolderIds, movedSessionIds, newParentId }` |
| `get_app_settings` | none | theme, terminal font family/size/weight/line-height/ligatures, semantic highlighting, UI scale and automatic update-check preference |
| `update_app_settings` | `patch: AppSettingsPatch` | normalized persisted settings (legacy `dark`/`light` themes migrate to named palettes) |
| `telnet_connect` / `telnet_send_input` / `telnet_resize` / `telnet_disconnect` | target/config and connection id | event/state acknowledgement; bounded input queue and best-effort resize/backpressure behavior |
| `terminal_search` | terminal id, query, case sensitivity, result limit | bounded native captured-output search result (matches/lines/columns) |
| `updater_status` / `updater_check` / `updater_download_and_install` | none / `force` confirmation | current version, state, available signed update metadata, progress, errors; install verifies signature and restarts |
| `set_session_credential` | `input: { sessionId, secret }` | `Session` |
| `delete_session_credential` | `sessionId` | `()` |
| `list_tacacs` / `create_tacacs` / `update_tacacs` / `delete_tacacs` | entry input / id | `TacacsCredential` / `()` |
| `get_tacacs_send_string` | entry id | stored Send String for the Edit TACACS dialog (or `null`) |
| `preview_tacacs_import` | `content`, optional `defaultButtonBar` | non-secret `TacacsImportPreview` |
| `import_tacacs` | `content`, optional `defaultButtonBar` | `TacacsImportResult` |
| `execute_tacacs_button` / `autofill_tacacs_login` | connection/entry identifiers | acknowledgement |
| `data_management_overview` | none | path/size/count/status/backup metadata |
| `data_management_open_data_folder` | none | reveals app-data directory in the OS file manager |
| `data_management_export_backup` | native save dialog | `BackupResult` or `null` if canceled |
| `data_management_pick_backup_file` | native open dialog | selected path or `null` |
| `data_management_restore_backup` | `{ path, confirmed }` | `RestoreResult` (validated backup, safety path, counts, warnings) |
| `data_management_delete_all_sessions` / `_delete_empty_folders` / `_delete_all_folders` / `_clear_sessions_and_folders` | none | `BulkOperationResult` |
| `data_management_reset_application_data` | `{ confirmation, secondConfirmed }` | `ResetResult` with credential/webview cleanup status and warnings |
| `sync_*` commands | typed group/member/version/import/peer requests | groups, members, versions, packages, previews, audit/peer records |

All commands return `Result<T, AppError>` serialized as `{ code, message }`. Inputs are validated
in Rust (names/host trimming and control-character checks, port 1–65535, timeout 1–3600, font
family/weight/line-height/ligatures, semantic highlighting, font size 11–20, display scale
75–175%, named themes with legacy `dark`/`light` normalization, password non-empty and ≤1024
chars, folder references and cycles, updater HTTPS/semver/signature rules).
Secrets are redacted from `Debug` output and never included in error messages.

## 3. Planned modules (not yet implemented)

- SSH and serial protocols behind the existing session/protocol abstraction.
- Cross-session universal search across bounded captured output; per-terminal native search and
  bounded retention are implemented.
- Further sync networking (Ed25519 + TLS 1.3 + VPN) and multi-device frontend flows.
- OS-level code signing (Authenticode/GPG/repository) and macOS packaging; Tauri updater package
  signatures are implemented.

## 4. Security boundaries

- The WebView cannot execute shell commands or access arbitrary files. Native save/open dialogs
  and file-manager reveal are invoked from Rust commands via official Tauri plugins; no extra
  frontend fs/dialog/opener/shell capabilities are granted.
- Command inputs are validated in Rust before use; typed errors never expose secrets or raw SQL.
  Backup inputs are validated read-only before any restore or overwrite occurs, and destructive
  operations reject overlapping maintenance with a conflict error.
- Passwords are written only to the OS credential manager and never to SQLite, logs, error
  messages or frontend persistence. There is no plaintext fallback.
- Telnet is inherently unencrypted; saved sessions, Quick Connect and Reconnect start directly
  while a visible warning remains in the status bar and terminal screen. Output and credentials
  are never logged.
- Release builds use the strict production CSP. `connect-src` is limited to the app and Tauri
  IPC; network access for update checks/downloads happens in Rust over HTTPS and verifies the
  embedded updater public key before install, with no frontend HTTP capability granted.
- Semantic highlighting and terminal themes/fonts are presentation-only overlays/CSS; they never
  modify terminal byte streams, ANSI sequences, stored credentials or session data.

## 5. Cross-platform considerations

- Persistence and validation use Rust + SQLite and avoid Linux-specific assumptions. App-data
  paths come from Tauri APIs; native dialogs/folder reveal and keyring ownership checks use
  platform abstractions (Linux Secret Service service matching, Windows Credential Manager
  target-name suffix matching, macOS Keychain service matching).
- Browser/WebView differences are handled by Vite build targets and standard web APIs. The
  browser-only preview lacks SQLite persistence; persistence commands return a clear error.
- Tauri icons include Windows `.ico`, macOS `.icns` and PNG sets for Linux.
- Platform-specific integrations (credential store, packaging) sit behind Rust abstractions.
