# Development Guide

## Prerequisites

- **Node.js 20+** and npm 10+ (CI uses Node 22; the repository has been developed with Node 26 / npm 11)
- **Rust 1.94 or newer** via [rustup](https://rustup.rs) (`src-tauri/Cargo.toml` sets `rust-version = "1.94"`, edition 2021)
- **Tauri 2 system dependencies** for your platform
- A working OS credential service for saving passwords (Secret Service / `gnome-keyring` on Linux, Windows Credential Manager, macOS Keychain). Sessions without stored passwords work without it; attempting to save a password when the service is unavailable returns an error and stores nothing.

### Linux (Debian/Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y \
  build-essential curl wget file libssl-dev libxdo-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

Other distributions need equivalent WebKitGTK 4.1 / GTK 3 development packages; see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

### Windows

- Microsoft C++ Build Tools (Desktop development with C++, MSVC v143 and Windows SDK)
- WebView2 Runtime (pre-installed on current Windows 10/11)
- Rust stable with the MSVC toolchain (`x86_64-pc-windows-msvc`)

See [WINDOWS_BUILD.md](WINDOWS_BUILD.md) for native installer build and verification steps.

### macOS

- Xcode Command Line Tools
- Rust stable

macOS source builds are not packaged or tested for v0.4.1.

## Install and run

```bash
npm ci
npm run tauri dev
```

The Vite dev server listens on `http://localhost:1420`; Tauri embeds it in the native window.
Frontend-only work can also use `npm run dev` in a normal browser: metadata and theme/font
settings fall back to browser behavior, while SQLite-backed session/folder commands show a clear
"only available in the Kordexa desktop application" error because there is no Rust backend.

## Building and release helpers

```bash
npm run lint                            # oxlint (deny warnings)
npm run typecheck                       # tsc --noEmit
npm run build                           # type-check + production frontend bundle
npm run tauri build -- --no-bundle      # native executable without installers
npm run tauri build -- --bundles deb    # Linux x64 .deb
npm run tauri build -- --bundles rpm    # Linux x64 .rpm (Tauri Rust RPM bundler)
npm run tauri build -- --bundles nsis   # Windows x64 NSIS (on Windows)
```

Convenience scripts:

```bash
./scripts/verify.sh                     # version check, lint, typecheck, build, fmt, clippy, Rust tests
./scripts/build-linux.sh                # npm ci + .deb + stage artifacts/ (default)
./scripts/build-linux.sh rpm            # npm ci + .rpm + stage artifacts/
./scripts/build-linux.sh all            # npm ci + .deb and .rpm + stage artifacts/
bash scripts/validate-rpm.sh            # validate staged RPM metadata/payload/dependencies
pwsh ./scripts/build-windows.ps1        # npm ci + NSIS installer + stage artifacts/ on Windows
node scripts/check-versions.mjs         # verify all version fields agree
node scripts/stage-artifacts.mjs rpm    # or deb/linux/windows/exe
node scripts/generate-update-manifest.mjs artifacts --tag v0.4.1 --notes-file <notes>
node scripts/validate-artifacts.mjs artifacts --release
node scripts/checksums.mjs artifacts --strict
```

Set `TAURI_SIGNING_PRIVATE_KEY` (and optional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) only in the
local shell or CI secrets when a signed updater build is needed; never commit keys or `.sig`
outputs. RPM packaging can be built and validated on Debian/Ubuntu without Fedora/RHEL tooling,
but native Fedora/RHEL-family runtime testing is still pending. See
[RPM_PACKAGING.md](RPM_PACKAGING.md) and [RELEASE_PROCESS.md](RELEASE_PROCESS.md).

See [BUILDING.md](BUILDING.md), [LINUX_BUILD.md](LINUX_BUILD.md),
[WINDOWS_BUILD.md](WINDOWS_BUILD.md) and [RELEASE_PROCESS.md](RELEASE_PROCESS.md).

Application icons are generated from the supplied SVG source:

```bash
npx tauri icon public/assets/branding/kordexa-icon.svg --output src-tauri/icons
```

Do not hand-edit generated icons; update the SVG source and regenerate.

## Checks and tests

```bash
./scripts/verify.sh
```

Or individually:

```bash
npm run lint
npm run typecheck
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
node scripts/check-versions.mjs
npm audit --omit=dev --audit-level=high
cargo audit --file src-tauri/Cargo.lock
```

The same lint, typecheck, build, fmt, clippy and test checks run in GitHub Actions
(`.github/workflows/ci.yml`), with separate Linux and Windows Rust jobs plus Linux
`.deb`/`.rpm` and Windows NSIS packaging jobs.

Rust tests cover schema migrations (fresh, idempotent, upgrade with data preservation, rollback
of failed migrations, newer-schema rejection), session/folder CRUD and validation, duplicate
names, nested folder cycle prevention, moving sessions, folder-delete promotion and transaction
rollback, settings round-trip/validation (including themes/fonts/semantic/updater settings),
restart persistence, credential lifecycle/rotation and cleanup, credential-store failure without
fallback, secret redaction, absence of secret bytes in the SQLite file, Telnet
negotiation/sending, bounded command queue backpressure, batched output without loss, bounded
native output search, updater state/metadata/signature validation and actionable errors, TACACS
send-string/button import, sync permissions/package/transport logic, and Data Management
bulk-delete semantics, credential reference cleanup, sync tombstones, WAL-consistent
backup/restore validation, safety/rollback, reset scope, honest keyring failure reporting,
maintenance concurrency and transaction rollback.

### Custom `PKG_CONFIG_PATH` / sysroot

If your GTK/WebKitGTK development files live in a non-standard location, expose the `.pc` files
through `PKG_CONFIG_PATH` before running Cargo or Tauri commands. Do not commit machine-specific
paths or local environment scripts.

## Conventions

- TypeScript is strict (`noUncheckedIndexedAccess`, `noUnusedLocals`, `noUnusedParameters`). Avoid
  `any`; keep lint warning-free (`npm run lint` runs with `--deny-warnings`).
- Rust uses `Result`-based error handling. Avoid `unwrap()`/`expect()` on production paths and
  avoid `unsafe` code.
- UI colours come from CSS variables in `src/styles/theme.css`; never hard-code theme colours in
  components or terminal code.
- Terminal output must not be stored in React state.
- New Tauri commands require typed request/response structs and input validation.
- Sensitive values (passwords, tokens, send strings) must never be logged or stored in SQLite or
  browser storage.
- Schema changes must be added as a new numbered migration rather than editing an applied one.
- Keep platform-specific behavior behind Rust abstractions or conditional compilation; do not
  assume Linux-only APIs on shared paths.
- Branding assets under `public/assets/branding/` are source assets and must not be modified or
  replaced with generated placeholders.

## Manual smoke test

Use an isolated data directory (for example `XDG_DATA_HOME` on Linux) so testing never touches real
sessions or credentials. A headless Linux environment can use `xvfb-run` plus `dbus-run-session`
and `gnome-keyring-daemon` for keyring tests.

1. Launch the development or installed application with a fresh profile. Confirm the Kordexa
   window opens, the Session Manager shows the empty state (no sample data), and no mock/demo
   labels appear anywhere.
2. Confirm `kordexa.db` is created under the OS application-data directory (on Linux typically
   `$XDG_DATA_HOME/org.kordexa.desktop/kordexa.db`) with WAL mode and the expected tables.
3. Create nested folders and sessions; test edit, duplicate, move, delete, case-insensitive
   duplicate-name rejection, invalid host/port errors and folder-delete promotion.
4. Open a saved session and Quick Connect (`Ctrl/Cmd+Shift+O`): they connect automatically with a
   visible non-blocking unencrypted-Telnet warning. Test negotiation with a local Telnet server,
   resize/NAWS, Disconnect and Reconnect. Temporary tabs stay out of SQLite and credentials are
   discarded on close.
5. Password handling: with a working credential service, save/reopen/remove a password and verify
   only a reference appears in SQLite. With no service, saving must fail clearly and store
   nothing. Confirm secrets never appear in `kordexa.db`, `localStorage`, logs or previews.
6. TACACS: create/edit/delete entries, toggle Sync, test login autofill and Send String. Right-click
   the TACACS bar for **Add TACACS** / **Import TACACS**; verify preview omits send strings,
   duplicates are reported without failing the import, stored Send Strings appear in **Edit
   TACACS**, `\n` sequences send as separate Enter steps and secrets live in the keyring.
7. Settings: switch among System, Kordexa Dark, Kordexa Light, Classic Terminal and High
   Contrast; change terminal font family/weight/line-height/ligatures (live preview and reset) and
   display scale; toggle semantic highlighting; restart and confirm persistence, refit/cursor
   alignment and legacy theme migration. Confirm Fit, Search, Unicode 11 and native captured
   search match count behavior. Check **Updates** shows real current version/timestamps/errors and
   only offers Update Now for a valid newer signed release (do not fake a release).
8. Global Sync: create/join a group using both the one-code invitation and manual fields, manage
   members, publish versions, export/import packages, preview/apply, restore and inspect
   audit/peer records. Verify an invited device creates a pending member on the Owner after Refresh
   or the members poll, test the backup join-request code fallback when the receiver is unreachable,
   and confirm the Owner approval flow. Confirm automatic package sync is still not presented as a
   finished end-user workflow, and note that join-request TCP delivery is plaintext (signed).
9. Data Management: verify the displayed paths/counts/status/backup metadata, **Open Data
   Folder** and **Copy Database Path**; test each confirmed cleanup action (the same session
   cannot be submitted twice while busy; counts refresh after success); export a backup while WAL
   data exists and verify no overwrite on an existing path; reject invalid/foreign/corrupt backups;
   restore a valid backup and verify the safety backup path, closed tabs and reloaded state;
   exercise **Danger Zone → Reset Application Data** only with typed `DELETE` + second confirm,
   verify scope text, warning reporting (including unavailable keyring cleanup), cleanup of
   Kordexa-owned keyring entries only, and the explicit Reload Kordexa flow.
10. About: open the info button in the status bar and verify version/credential-storage notes.
11. Quit and relaunch: all saved data/settings persist. Check console/log output for errors and
    confirm no secret values appear.
12. For packaging verification, follow [LINUX_BUILD.md](LINUX_BUILD.md),
    [RPM_PACKAGING.md](RPM_PACKAGING.md) or [WINDOWS_BUILD.md](WINDOWS_BUILD.md). Report exactly
    what was built, installed and runtime tested on each platform; RPM is built and
    metadata-validated locally but native Fedora/RHEL-family runtime testing is pending.
