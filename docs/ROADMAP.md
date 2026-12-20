# Kordexa Roadmap

Kordexa is delivered in small, verified milestones. Statuses are updated as work completes.

| Milestone | Scope | Status |
| --- | --- | --- |
| 1. Foundation | Repository/assets, Tauri 2 + Rust + React + TypeScript + Vite + xterm.js, icons, themes, launch verification | **Complete** |
| 2. Main UI | Full application shell, header/toolbar, Session Manager UI, workspace, tabs, active-terminal universal search, status bar, settings, themes | **Complete** |
| 3. Session Manager Persistence | SQLite migrations and persistence, session/folder CRUD, hierarchy, move/delete semantics, OS credential storage, persisted settings | **Complete** |
| 4. Telnet | Async Telnet engine, negotiation, multiple independent sessions, reconnect, resize/NAWS, disconnect handling, actionable errors, security warning | **Complete** |
| 5. Temporary Telnet Connection | Lightning-bolt action, in-memory-only credentials, `TEMP` tab badge, no SQLite persistence | **Complete** |
| 6. SecureCRT XML Import | Removed from the application UI and backend at user request; existing database migrations remain compatible | **Removed** |
| 7. Linux Identity & Icon | High-contrast app icon, full Tauri icon set, hicolor icon installer, `.desktop` entry, packaging docs | **Implemented** (clean-session install check recommended per distro) |
| 8. Global Configuration Sync | Serverless-first P2P sync, groups, RBAC, versioning, tombstones, portable package export/import, temporary hosting, audit log | **Core Implemented** (Ed25519 + TLS 1.3 + VPN pending) |
| 9. Per-TACACS Credential Sync Control | Reusable TACACS manager, OS keyring storage, `Sync` checkbox (default on), backend sync/export exclusion, autofill | **Implemented** |
| 10. Production Hardening & Desktop Polish | Dense native-style UI, display scale, theme overrides, keyboard shortcuts, error mapping, cleanup, packaging checks | **Complete** |

## Milestone notes

- **Milestone 2** delivered the complete desktop interface: header, collapsible Session Manager,
  multi-tab workspace, status bar, settings drawer and active-terminal xterm.js search. Search
  covers the active terminal buffer; captured backend output and cross-session search remain in
  Milestone 5.
- **Milestone 4** delivered the real async Telnet engine with negotiation, timeout, reconnect and
  remote-close handling, and actionable connection errors.
- **Milestone 5** added temporary in-memory-only Telnet connections.
- **Milestone 7** ships a bold app icon across all Tauri targets, hicolor icon installation and a
  matching `.desktop` entry with `StartupWMClass`.
- **Milestone 10** consolidated the compact desktop UI, added persisted display zoom (75–175%),
  larger icons/typography, theme overrides, keyboard shortcuts and final hardening.

## Future enhancements

- Search across all connected sessions and saved terminal history.
- Regex search, search filters and optional OLT-specific live search commands (only when explicitly
  triggered by the user; never automatically on search).
- SSH, serial and additional protocols behind the existing session abstraction.
- Windows and macOS release packaging and signing.
