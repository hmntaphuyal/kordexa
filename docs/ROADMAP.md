# Kordexa Roadmap

Kordexa is delivered in small, verified milestones. A milestone marked complete means the
feature exists in the source tree and is covered by the verification described in the release
notes; it does not imply every operating system or desktop distribution has been runtime-tested.

| Milestone | Scope | Status |
| --- | --- | --- |
| 1. Foundation | Repository/assets, Tauri 2 + Rust + React + TypeScript + Vite + xterm.js, icons, themes, launch verification | **Complete** |
| 2. Main UI | Application shell, menu/toolbar, Session Manager UI, workspace, tabs, active-terminal search, status bar, settings, themes | **Complete** |
| 3. Session Manager Persistence | SQLite migrations and persistence, session/folder CRUD, hierarchy, move/delete semantics, OS credential storage, persisted settings | **Complete** |
| 4. Telnet | Async Telnet engine, negotiation, multiple independent sessions, direct reconnect, resize/NAWS, disconnect handling, actionable errors, visible non-blocking security warning | **Complete** |
| 5. Temporary Telnet Connection | Lightning-bolt action, in-memory-only credentials, `TEMP` tab badge, no SQLite persistence | **Complete** |
| 6. Legacy XML Import | Vendor-specific XML import was removed from the UI and backend; existing database migrations remain compatible | **Removed** |
| 7. Linux Identity & Icon | High-contrast app icon, full Tauri icon set, hicolor icon installer, `.desktop` entry, packaging documentation | **Complete** (distribution-level install check recommended per distro) |
| 8. Global Configuration Sync | Local/offline groups, RBAC, signed versions, tombstones, portable package export/import, restore, peer records, audit log; TCP peer transport core with tests | **Local workflows complete; remote transport hardening pending** (Ed25519, TLS 1.3, automatic discovery and VPN are future work) |
| 9. Per-TACACS Credential Sync Control | Reusable TACACS manager, OS keyring storage, `Sync` checkbox (default on), backend export/sync exclusion, login autofill, Send String | **Complete** |
| 10. Production Hardening & Desktop Polish | Dense native-style UI, display scale, theme overrides, keyboard shortcuts, error mapping, cleanup, packaging checks | **Complete** |
| 11. TACACS Import & Connection Polish | Right-click TACACS bar Add/Import context menu, TACACS button-bar text import with keyring storage and preview, About in status bar, automatic saved/temporary connections, toolbar Reconnect | **Complete** |
| 12. Public Release Readiness | CI/build/release workflows, version/checksum/artifact scripts, Apache-2.0 notices, dependency/security/performance reviews, Linux `.deb` and Windows NSIS packaging, plus RPM packaging implemented after v0.1.0 for the next tagged release | **Complete for v0.1.0** (see release verification notes for built/installed/tested boundaries); RPM packaging is built/metadata-validated locally, pending native Fedora/RHEL-family runtime testing and publication in a future release |

## Milestone notes

- **Milestone 2** delivered the desktop interface: menu bar, collapsible Session Manager,
  multi-tab workspace, status bar, settings and active-terminal xterm.js search. Search covers the
  active terminal buffer; captured backend output and cross-session search remain future work.
- **Milestone 4** delivered the real async Telnet engine with negotiation, timeout, reconnect and
  remote-close handling, and actionable connection errors.
- **Milestone 5** added temporary in-memory-only Telnet connections.
- **Milestone 7** ships the app icon across Tauri targets, hicolor icon installation and a
  matching `.desktop` entry with `StartupWMClass`.
- **Milestone 8** implemented local sync-group/version/import/export/audit workflows and a tested
  TCP JSON-line transport core. The transport is currently plaintext TCP with symmetric
  HMAC-SHA256 signing and is not exposed as an automated cross-device sync UI. Do not expose it to
  untrusted networks.
- **Milestone 10** consolidated the compact desktop UI, added persisted display zoom (75–175%),
  larger icons/typography, theme overrides and keyboard shortcuts.
- **Milestone 11** added TACACS button-bar text import, relocated About to the status bar, removed
  blocking Telnet confirmation dialogs in favour of direct connection with a persistent warning,
  and added a direct toolbar Reconnect action.
- **Milestone 12** added reproducible build/verification scripts, GitHub Actions CI/build/release
  workflows, Apache-2.0/third-party notices, security/licence/performance reviews and Linux/Windows
  installer packaging. RPM packaging for Fedora/RHEL-family was added after the v0.1.0 release
  (configuration, build/validation scripts, CI/release wiring, docs) for the next tagged release;
  it is not published in v0.1.0 and awaits native runtime validation.

## Future enhancements

- SSH, serial and additional protocols behind the existing session abstraction.
- Backend-captured terminal history and cross-session universal search; regex/filtered search and
  optional device-specific live search commands triggered only by explicit user action.
- Automatic LAN/Internet sync discovery, NAT traversal, relays, TLS 1.3 transport, Ed25519
  per-device signatures and VPN integration.
- Native Fedora/RHEL-family runtime validation (install, launch, upgrade and removal on Fedora
  and EPEL 10-family systems) and publication of the RPM package implemented after v0.1.0 (see
  [RPM_PACKAGING.md](RPM_PACKAGING.md)).
- Signed Windows/macOS release packaging, notarization and automatic updates (updater artifacts
  are intentionally disabled in v0.1.0).
- Native Windows/macOS runtime verification and installer validation on clean machines.
