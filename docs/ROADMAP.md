# Kordexa Roadmap

Kordexa is delivered in small, verified milestones. Statuses are updated as work completes.

| Milestone | Scope | Status |
| --- | --- | --- |
| 1. Foundation | Repository/assets, Tauri 2 + Rust + React + TypeScript + Vite + xterm.js, icons, themes, launch verification | **Complete** |
| 2. Main UI | Full application shell, header/toolbar, Session Manager UI, workspace, tabs, active-terminal universal search, status bar, settings, themes | **Complete** |
| 3. Session Manager Persistence | SQLite migrations and persistence, session/folder CRUD, hierarchy, move/delete semantics, OS credential storage, persisted settings | **Complete** |
| 4. Telnet | Async Telnet engine, negotiation, multiple independent sessions, reconnect, resize/NAWS, disconnect handling, security warning | **Implemented** |
| 5. Temporary Telnet Connection | Lightning-bolt action, in-memory-only credentials, `TEMP` tab badge, no SQLite persistence | **Implemented** |
| 6. SecureCRT XML Import | Safe parser, preview/conflicts, transactional import, unsupported protocol preservation, credential omission | **Implemented** (real export test ignored until file attached) |
| 7. Linux Identity & Icon | Hicolor icon installer, `.desktop` entry, packaging docs | **Configured** (fresh `.deb`/AppImage install test pending) |
| 8. Global Configuration Sync | Serverless-first P2P sync, groups, RBAC, versioning, tombstones, portable package export/import, temporary hosting, audit log | **Core Implemented** (Ed25519 + TLS 1.3 + VPN pending) |
| 9. Per-TACACS Credential Sync Control | Reusable TACACS manager, OS keyring storage, `Sync` checkbox (default on), backend sync/export exclusion, autofill | **Implemented** |

## Milestone notes

- **Milestone 2** delivered the complete desktop interface: header, collapsible Session Manager,
  multi-tab workspace, status bar, settings drawer and active-terminal xterm.js search. Search
  covers the active terminal buffer; captured backend output and cross-session search remain in
  Milestone 5.
- **Milestone 3** replaced the in-memory UI data with a real SQLite database in the OS
  application-data directory. Sessions, nested folders and app settings persist across restarts;
  passwords live only in the OS credential manager. Folders delete without data loss by promoting
  their direct children to the deleted folder's parent. Tabs represent saved sessions and display
  an honest “Not connected” screen because no network engine exists yet.
- **Milestone 4** will add the real async Telnet engine and connect saved sessions to tabs,
  including negotiation, timeouts, reconnect and clean disconnect handling.
- **Milestone 5** builds on the existing search UI and handle-based search architecture rather
  than adding a separate search surface.

## Future enhancements

- Search across all connected sessions and saved terminal history.
- Regex search, search filters and optional OLT-specific live search commands (only when explicitly
  triggered by the user; never automatically on search).
- SSH, serial and additional protocols behind the existing session abstraction.
- Windows and macOS release packaging and signing.
- Import/export of session configurations (without plaintext credentials).
