# Security Review — Kordexa v0.4.1

Review date: 2026-12-25 (v0.4.1 clipboard fix review refresh). Scope: source tree, dependency
locks, Tauri configuration/capabilities, SQLite and credential handling, native clipboard
access, Telnet/TACACS/sync code, logging, error handling, filesystem and network boundaries,
and build/release scripts. Findings are reported honestly; this is a pre-1.0 review, not a
penetration test or formal certification.

## Summary

No high-severity vulnerability was identified in the application code. Dependency vulnerability
scans completed with **0 known vulnerabilities** in npm production dependencies and **0
vulnerabilities** reported by `cargo audit` for 527 locked crates (three unmaintained-crate
warnings are noted below). No `unsafe` Rust is present in Kordexa's own code. The main residual
risks are inherent to Telnet (plaintext protocol) and the experimental/unfinished sync transport
(plaintext TCP with symmetric HMAC signing).

## Dependency vulnerabilities

| Check | Command | Result |
| --- | --- | --- |
| npm production audit | `npm audit --omit=dev --audit-level=high` | 0 vulnerabilities |
| npm full audit | `npm audit` | 0 vulnerabilities |
| Rust advisory scan | `cargo audit --file src-tauri/Cargo.lock` (v0.4.1, 527 locked crates) | 0 vulnerabilities; 3 allowed warnings (`zbus_names`, `zvariant`, `zvariant_derive` flagged unmaintained, RUSTSEC-2026-0370/0371/0372, no fixed upgrade available; Linux keyring/D-Bus transitive crates) |

Mitigation for unmaintained warnings: these crates are transitive through the platform keyring
backend, not called directly by Kordexa. Track upstream keyring/zbus releases and update the
`keyring` dependency when a maintained replacement is available. Their functionality is local
D-Bus serialization; no known exploit advisory is attached.

## Unsafe Rust and memory safety

- `grep` across `src-tauri/src` finds no `unsafe` blocks/functions/impls; the only match is a test
  name containing the word "unsafe".
- The application relies on safe Rust and bundled SQLite (`rusqlite`). `rusqlite` parameter
  binding is used throughout; no raw SQL is exposed over IPC and migrations are fixed SQL files.
- Secret-bearing types implement redacted `Debug`; unit tests assert secrets are absent from
  debug/JSON/error output and from SQLite files.
- Third-party crates may contain internal `unsafe` (e.g., Windows/GUI platform bindings); they are
  pinned in `Cargo.lock` and updated via normal dependency review.

## Tauri configuration, capabilities and CSP

- Capability `src-tauri/capabilities/default.json` is scoped to the `main` window and grants only:
  window theme/size/position/maximize/inner-size/outer-position, webview zoom, and event
  listen/unlisten. **No** shell, process, filesystem, HTTP, dialog or arbitrary opener permissions
  are granted to the frontend.
- Production CSP in `src-tauri/tauri.conf.json`:
  `default-src 'self'; img-src 'self' asset: http://asset.localhost data:; style-src 'self'
  'unsafe-inline'; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`.
  Scripts are restricted to the bundled app; there are no inline scripts in `index.html` and no
  `eval`/`new Function`/`innerHTML`/`dangerouslySetInnerHTML` usage. `style-src 'unsafe-inline'` is
  retained for React inline style attributes; it does not permit inline script execution.
- The dev CSP adds only localhost Vite HMR (`ws://localhost:1420`, `http://localhost:1420`) and is
  used only in development.
- `tauri-plugin-updater` 2.14.1 is configured in `src-tauri/tauri.conf.json` with only the
  updater public key embedded (the private key is generated and kept outside Git, for example
  `~/.config/kordexa/updater-signing.key` with restrictive permissions, and supplied to tagged
  workflows only via GitHub Actions secrets). The endpoint is the HTTPS GitHub Releases static
  manifest `https://github.com/hmntaphuyal/kordexa/releases/latest/download/update-manifest.json`;
  `requireSignedVersion` is enabled, downgrades are disabled and Windows install mode is passive.
  Ordinary CI/local builds keep `createUpdaterArtifacts: false` and require no signing secrets;
  tagged release builds enable signing only when the secret is present and fail fast in the
  release verification job when `TAURI_SIGNING_PRIVATE_KEY` is missing.
- The app has no frontend HTTP/updater permissions; update network operations and installs run
  in Rust commands. Release workflow uploads `.sig` files and `update-manifest.json`, validates
  versions/signatures/checksums before publication and never bypasses TLS or signature checks.
- Capability schema files under `src-tauri/gen/schemas/` are generated and ignored.

## Frontend security

- Native save/open dialogs and folder reveal are invoked through official Tauri dialog/opener
  plugins from Rust commands, not granted as broad frontend filesystem/shell capabilities. Full
  reset requires typed `DELETE` plus explicit second confirmation validated in Rust; backup
  restore requires explicit confirmation validated in Rust and refuses the active database path
  as a source.
- Typed IPC wrappers in `src/services/backend.ts`; inputs are validated again in Rust. Error
  messages are mapped to typed strings without exposing stack traces or SQL.
- Browser storage (`localStorage`) is used only for non-secret UI preferences: theme preference,
  terminal font family/size/weight/line-height/ligatures, semantic highlighting, update-check
  preference and dismissed-version marker, display scale, window geometry, sidebar/notes layout
  and session notes text. Passwords and TACACS send strings are never written to `localStorage`
  or `sessionStorage`.
- No frontend network requests (`fetch`, `WebSocket`, `XMLHttpRequest`) exist; networking is only
  in Rust commands.
- Notes text and user labels are rendered through React escaping; no raw HTML injection path was
  found. Frontend has no shell/fs access.
- Clipboard reads/writes go through the typed `clipboard_read_text` / `clipboard_write_text`
  IPCs. Terminal selection auto-copy, right-click/`Ctrl+Shift+V`/`Shift+Insert` paste and
  text copied from Notes or other apps use the same path; pasted text flows through xterm's
  paste pipeline rather than raw terminal writes. Clipboard contents are not logged or stored
  by Kordexa.

## Filesystem, temp files and process execution

- The application writes only its SQLite database (and SQLite WAL/SHM files) under Tauri's
  `app.path().app_data_dir()` (`kordexa.db`), creating the directory on startup. Database path is
  not supplied by the frontend. During an explicit updater install, Tauri's updater plugin
  downloads the signed package to platform-managed temporary storage, verifies it against the
  embedded public key and invokes the OS package/installer path; Kordexa does not expose a
  generic temp-file or shell command over IPC.
- No arbitrary file open/read/write command is exposed. TACACS import content is passed as text
  over IPC (bounded to 5 MiB / 5000 entries in Rust); no import path is read directly by Rust.
- Temporary files are used only in Rust tests via `tempfile::tempdir()`; production code creates
  no temp files.
- No shell command execution or child-process spawning exists in application code. Native
  clipboard access uses `arboard` in-process (native X11/Wayland/Win32/macOS APIs, without
  invoking `wl-paste`, `wl-copy`, `xclip`, `xsel` or PowerShell). Clipboard commands are
  asynchronous and lazily initialize the native clipboard on a blocking worker thread, keeping
  reads off the UI/WebKitGTK main thread so the webview can answer selection requests without
  deadlock; clipboard ownership is released on application exit. The only `std::process::exit(1)`
  is for fatal startup failure after printing a clear error.
- Logging is minimal: no application logging framework and no request/credential/terminal-output
  logging. Startup failure writes one `eprintln!` message with the error. Console warnings in the
  frontend only report metadata read failure text. Secrets are never logged.

## Network handling

- **Telnet** (`src-tauri/src/terminal/`, protocol under `src-tauri/src/terminal/protocol/telnet/`):
  direct TCP connections only to user-supplied host/port from typed commands; terminal IDs
  validated; ordered bounded 256-command input queue with conflict backpressure and 2 MiB pending
  write cap; batched bounded output (8 KiB / 20 ms flush, 1 MiB retained per session) and bounded
  native search without exposing full history; secret-free session metadata (transient
  credentials are redacted from debug output); clean shutdown on disconnect/window exit, restore,
  reset or updater install. Telnet is plaintext by protocol. The UI keeps a non-blocking warning
  in the status bar and terminal notice; sessions do not silently claim encryption.
- **In-app updater** (`src-tauri/src/updater.rs`): requires an HTTPS manifest URL, a strictly
  newer semantic version and a non-empty minisign signature; plugin `requireSignedVersion`
  checks the signed trusted-comment version, downgrades are rejected and downloaded bytes are
  verified again with `update.verify` immediately before install. Checks are serialized with an
  in-flight guard, bounded by a 25 s check timeout and 600 s download timeout, and progress emits
  are throttled. Release notes are capped at 16,000 characters. Installing requires explicit
  confirmation when terminal sessions are active, warns that sessions will disconnect, shuts down
  terminals and restarts; failure/verification errors are surfaced instead of faking success.
  Signed `.sig` metadata is used only by the updater and embedded public key; the private key is
  never shipped or committed.
- **Global Sync transport** (`src-tauri/src/sync/transport.rs`): async TCP JSON-line listener/client
  with 10 s timeout and 32 MiB frame cap, HMAC-bound device auth token, and a background Owner
  join-request receiver bound to all interfaces on the first free port in `47120..=47139`. The
  receiver accepts only `joinRequest` messages carrying signed `KDX-JOIN-1.` request codes; codes
  are signature-verified against the group secret, bounded to 8 KiB, deduplicated by device ID and
  require explicit Owner approval before membership becomes active. Invitation codes
  (`KDX-SYNC-1.`) include the group secret and must be shared securely. Automatic package
  discovery/download is still not exposed as an end-user workflow. The transport is plaintext TCP
  and uses symmetric HMAC-SHA256 signing derived via HKDF-SHA256; a firewall-blocked or untrusted
  network can use the manual join-request code fallback instead. Do not expose it to untrusted
  networks. TLS 1.3, asymmetric Ed25519 signatures, NAT traversal and VPN integration are
  explicitly future work documented in `docs/SYNC_ARCHITECTURE.md`.
- Frontend cannot initiate sockets directly.

## Credential storage

- `OsCredentialStore` uses `keyring` 4.2 with platform-native stores (`windows-native-keyring-store`
  1.1.0 for Windows Credential Manager, Apple Keychain, Secret Service on Linux). It sits behind
  the `CredentialStore` trait; tests use an in-memory store.
- There is **no plaintext fallback**: if the OS store is unavailable, operations return a typed
  `credential` error and store nothing.
- SQLite stores only opaque credential references (`session:<id>:<uuid>` / TACACS entry refs) and
  booleans such as `hasCredential`; references are skipped during serialization. TACACS import
  previews contain only label/button bar/colour/hasSecret and never send-string content.
  Double-escaped Send String imports are normalized in Rust before keyring storage; normalization
  still operates on secret values before they reach keyring only.
  `get_tacacs_send_string` returns a stored Send String only from the OS keyring for the explicit
  Edit TACACS dialog request; list, export and sync payloads remain secret-free.
- Credential rotation writes the new secret, updates SQLite and deletes the old secret; failures
  attempt cleanup. Deleting a session removes its keyring entry after the row. Removing/leaving a
  Sync group deletes its keyring group secret and converts shared records back to personal;
  `sync_group_invitation` returns the secret only from the OS keyring for display/clipboard copy
  and never writes it to SQLite.
- **Settings → Danger Zone → Reset Application Data** clears Kordexa-owned data and enumerates
  credential entries owned by service `org.kordexa.desktop` (verifying service/ownership) before
  deleting only those entries; cleanup failures or stores that cannot be safely enumerated are
  reported with manual-cleanup guidance rather than silent success. Uninstall intentionally
  leaves OS keyring entries and application data; before uninstalling, use Reset Application Data
  or remove entries through the OS credential manager and delete the app-data directory.
- Limitation: keyring storage is only as strong as the logged-in OS credential service; Kordexa
  does not add a separate master password. A compromised OS account can use saved credentials.

## SQLite and data integrity

- WAL mode, `foreign_keys = ON` and a 5 s busy timeout are enabled for on-disk databases.
- Versioned transactional migrations with rollback on failure; a newer schema than the binary
  supports is rejected and incomplete histories are rejected. Startup fails clearly rather than
  running against an unknown schema.
- Parameterised queries only; uniqueness (case-insensitive session names), foreign keys and check
  constraints enforced in schema plus Rust validation. Folder deletion promotes children in a
  transaction instead of cascading deletes. Destructive data-management operations use
  transactions, parameterized statements and an RAII maintenance guard that rejects overlapping
  operations; failures roll back rather than reporting partial success.
- Backup export uses the SQLite online backup API (consistent with active WAL), reserves a new
  path without overwriting and validates the result. Restore stays read-only during validation
  (SQLite integrity, required Kordexa tables/columns, complete known migration prefixes, no newer
  schema, foreign-key references), creates and validates a pre-restore safety backup, then uses
  the online backup API with a read-only source and attempts rollback from the safety copy on
  failure. Backups contain configuration metadata and credential references only, never
  passwords/secrets; they can still be sensitive and must be stored securely. Restore does not
  modify OS credential entries. Full reset compacts SQLite/WAL, clears Kordexa webview data and
  only removes app-owned files under the resolved app-data directory.
- App data directory may inherit user-profile filesystem permissions; the SQLite file contains
  non-secret configuration/session metadata (no passwords or send strings). Ensure OS file
  permissions on shared machines are appropriate.

## Input validation and error handling

- Rust validates names/hosts/control characters, port 1–65535, timeouts 1–3600 s, terminal types,
  font family/weight/line-height/ligatures, semantic highlighting and automatic-update settings,
  font size 11–20, UI scale 75–175%, named theme values (legacy `dark`/`light` normalized),
  folder existence/cycles, secret lengths and sync roles/permissions. Search queries are bounded
  to 256 characters and result counts to the requested limit (server cap 200).
- Typed `AppError` variants serialize `{ code, message }`; error messages avoid raw SQL and
  secrets. `unwrap`/`expect` are avoided on production paths (reviewed; test code uses them).
- Sync package import validates format/schema/group ID/duplicate IDs/non-syncable entries/integrity
  hash/signature before applying, with preview and explicit user confirmation.

## Build, release and supply chain

- Dependencies locked by `package-lock.json` and `src-tauri/Cargo.lock`; CI uses `npm ci`.
- GitHub Actions workflows pin major versions of official actions and use minimal permissions
  (`contents: read` for CI/build, `contents: write` only on the release publish job). The publish
  job verifies exact expected assets and checksums before publishing a draft release, and refuses
  duplicate or incomplete releases.
- Release tags are verified against all five version sources before building. Tagged releases
  require updater signing secrets, build signed installers plus `.sig` files, generate and
  validate `update-manifest.json` against the exact release tag/URLs/targets and signed version,
  and publish only after draft asset verification. `SHA256SUMS.txt` is generated deterministically
  from only the actual expected release installers, `.sig` files and manifest, fails when an
  expected artifact is missing, and is re-hashed for verification; release notes explain that
  SHA-256 checksums are integrity checks, not digital signatures, and distinguish Tauri updater
  signatures from OS code signing.
- RPM packaging was built and metadata/payload-validated on Debian and in CI on Ubuntu 24.04 with
  normalized `0755`/`0644` root-owned file modes, and the RPM build job runs with read-only
  permissions. The RPM can be built and validated with the same tooling. The validator prefers
  `rpm2archive -n` + `tar` and falls back to `rpm2cpio` + `cpio`
  only when the extracted payload is complete, avoiding Ubuntu 24.04's `rpm2cpio` status quirk.
  Native Fedora/RHEL-family runtime testing remains pending. Release build jobs run with read-only
  permissions and limit `contents: write` to the verification/upload job.
- Tagged release builds include Tauri updater signatures (`update-manifest.json` + `.sig`) but
  OS code signing is still not configured: Windows Authenticode and Linux package/repository
  (GPG) signing are absent, so SmartScreen/package tools may warn. Ordinary local/CI builds
  without signing secrets remain unsigned and produce no updater `.sig` files. Users should
  verify SHA-256 checksums from the official GitHub Release page before running installers and
  rely on the embedded updater key only for in-app signature verification.
- The repository is checked for secrets, local machine paths, build outputs and databases before
  release. No credentials were found in the tracked tree.

## Recommended follow-ups before/after 1.0

1. Replace symmetric sync package signing with per-device Ed25519 keys and put TLS 1.3 in front of
   any peer transport before exposing remote sync.
2. Add OS code signing/notarization (Windows Authenticode, GPG package signing, macOS) and
   finish native Windows/Fedora runtime verification of the signed updater flow.
3. Add fuzzing/property tests for Telnet negotiation, TACACS parsers and sync package
   deserialization, and a dependency-review bot/CI job.
4. Revisit `style-src 'unsafe-inline'` if the UI can eliminate inline style props.
5. Track the unmaintained `zbus_names`/`zvariant` advisory warnings through keyring updates.
