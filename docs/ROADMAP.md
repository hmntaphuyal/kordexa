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
| 8. Global Configuration Sync | Local/offline groups, RBAC, signed versions, tombstones, portable package export/import, restore, peer records, audit log; one-code invitations, signed join-request delivery receiver, refresh/polling UI; TCP peer transport core with tests | **Local workflows and invite delivery complete; remote package transport hardening pending** (Ed25519, TLS 1.3, automatic discovery and VPN are future work) |
| 9. Per-TACACS Credential Sync Control | Reusable TACACS manager, OS keyring storage, `Sync` checkbox (default on), backend export/sync exclusion, login autofill, Send String | **Complete** |
| 10. Production Hardening & Desktop Polish | Dense native-style UI, display scale, theme overrides, keyboard shortcuts, error mapping, cleanup, packaging checks | **Complete** |
| 11. TACACS Import & Connection Polish | Right-click TACACS bar Add/Import context menu, TACACS button-bar text import with keyring storage and preview, About in status bar, automatic saved/temporary connections, toolbar Reconnect | **Complete** |
| 12. Public Release Readiness | CI/build/release workflows, version/checksum/artifact scripts, Apache-2.0 notices, dependency/security/performance reviews, Linux `.deb`, Linux `.rpm` and Windows NSIS packaging | **Complete** (see release verification notes for built/installed/tested boundaries); native Fedora/RHEL-family runtime testing still pending |
| 13. Bounded Terminal Core, Themes, Fonts & Signed Updater | Bounded input/output queues and batched output, retained native search, semantic highlighting, four named themes, terminal font customization, signed `tauri-plugin-updater` integration with manifest/signature release automation | **Implemented and covered by Rust/script/UI checks in v0.4.0**; native Fedora/RHEL/Windows runtime and end-to-end published-update installation remain environment-dependent verification items |
| 14. Native Clipboard Paste Reliability | In-process `arboard` OS clipboard access on a blocking worker thread, right-click capture-phase paste, Notes-to-terminal paste, safe fallback behavior | **Implemented and covered by Rust/UI checks in v0.4.1**; native Windows/macOS and Wayland compositor runtime verification remain environment-dependent |

## Milestone notes

- **Milestone 2** delivered the desktop interface: menu bar, collapsible Session Manager,
  multi-tab workspace, status bar, settings and active-terminal xterm.js search. Search covers the
  active terminal buffer; captured backend output and cross-session search remain future work.
- **Milestone 4** delivered the real async Telnet engine with negotiation, timeout, reconnect and
  remote-close handling, and actionable connection errors.
- **Milestone 5** added temporary in-memory-only Telnet connections.
- **Milestone 7** ships the app icon across Tauri targets, hicolor icon installation and a
  matching `.desktop` entry with `StartupWMClass`.
- **Milestone 8** implemented local sync-group/version/import/export/audit workflows, one-code
  invitations, a signed join-request delivery receiver (TCP 47120–47139), a manual join-request
  code fallback, refresh/polling UI, and a tested TCP JSON-line transport core. Automatic package
  sync is still not exposed as an end-user workflow. The transport is plaintext TCP with symmetric
  HMAC-SHA256 signing; do not expose it to untrusted networks.
- **Milestone 10** consolidated the compact desktop UI, added persisted display zoom (75–175%),
  larger icons/typography, theme overrides and keyboard shortcuts.
- **Milestone 11** added TACACS button-bar text import, relocated About to the status bar, removed
  blocking Telnet confirmation dialogs in favour of direct connection with a persistent warning,
  and added a direct toolbar Reconnect action.
- **Milestone 12** added reproducible build/verification scripts, GitHub Actions CI/build/release
  workflows, Apache-2.0/third-party notices, security/licence/performance reviews and Linux/Windows
  installer packaging. RPM packaging for Fedora/RHEL-family has CI/local metadata and payload
  validation; native Fedora/RHEL-family runtime validation remains pending.
- **Milestone 13 (v0.4.0)** moved terminal I/O and lifecycle further into Rust with bounded queues,
  batched output and native search, added non-destructive semantic highlighting, four named themes,
  terminal font family/weight/line-height/ligature settings with live preview, and signed in-app
  updater support with verified release `.sig` files and `update-manifest.json` generation.

## Future enhancements

- SSH, serial and additional protocols behind the existing session abstraction.
- Cross-session universal search across bounded backend-captured output; regex/filtered search and
  optional device-specific live search commands triggered only by explicit user action. Per-session
  bounded native search is implemented in v0.4.0.
- Automatic LAN/Internet sync discovery, NAT traversal, relays, TLS 1.3 transport, Ed25519
  per-device signatures and VPN integration.
- Native Fedora/RHEL-family runtime validation (install, launch, upgrade and removal on Fedora
  and EPEL 10-family systems) of the published RPM package (see
  [RPM_PACKAGING.md](RPM_PACKAGING.md)).
- OS-level code signing for Windows/macOS (Authenticode, notarization) and Apple packaging; Tauri
  updater signing, `.sig` artifacts, `update-manifest.json` and in-app updates are implemented in
  v0.4.0. End-to-end update installation from a published signed release still needs target-OS
  verification once a newer signed release exists.
- Native Windows/macOS runtime verification and installer validation on clean machines.
