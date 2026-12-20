# Development Guide

## Prerequisites

- **Node.js** 20+ and npm (the project is developed with Node 26 / npm 11)
- **Rust** 1.89 or newer via [rustup](https://rustup.rs) (edition 2021; `src-tauri/Cargo.toml`
  sets `rust-version = "1.89"`)
- **Tauri 2 system dependencies** for your platform
- A working OS credential service for password storage (e.g. Secret Service / gnome-keyring on
  Linux). Sessions without stored passwords work without it; attempting to save a password when
  the service is unavailable shows an error and stores nothing.

### Linux (Debian/Ubuntu)

```bash
sudo apt update
sudo apt install -y \
  build-essential curl wget file libssl-dev libxdo-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

Other distributions need the equivalent WebKitGTK 4.1 / GTK 3 development packages; see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

### Windows

- Microsoft C++ Build Tools
- WebView2 Runtime (pre-installed on current Windows 10/11)
- Rust stable (MSVC toolchain)

### macOS

- Xcode Command Line Tools
- Rust stable

## Install and run

```bash
npm install
npm run tauri dev
```

The Vite dev server listens on `http://localhost:1420`; Tauri embeds it in the native window.
Frontend-only work can also use `npm run dev` in a normal browser: metadata and theme/font
settings fall back to browser behavior, while SQLite-backed session/folder commands show a clear
“only available in the Kordexa desktop application” error because there is no Rust backend.

## Building

```bash
npm run build                          # type-check + production frontend bundle
npm run tauri build -- --no-bundle     # native executable without installers
npm run tauri build                    # executable + platform bundles (Linux: deb/AppImage/rpm)
```

Application icons are generated from the supplied SVG source with:

```bash
npx tauri icon public/assets/branding/kordexa-icon.svg --output src-tauri/icons
```

Do not hand-edit generated icons; update the SVG source and regenerate.

## Checks and tests

```bash
npm run typecheck
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

The same checks run in GitHub Actions (`.github/workflows/ci.yml`).

Rust tests cover schema migrations (fresh, idempotent, upgrade with data preservation, rollback
of failed migrations, newer-schema rejection), session/folder CRUD and validation, duplicate
names, nested folder cycle prevention, moving sessions, folder-delete promotion and transaction
rollback, settings round-trip/validation, restart persistence, credential lifecycle/rotation and
cleanup, credential-store failure without fallback, secret redaction and absence of secret bytes
in the SQLite file.

### Custom PKG_CONFIG_PATH / sysroot

If your GTK/WebKitGTK development files live in a non-standard location, expose the `.pc` files
through `PKG_CONFIG_PATH` before running Cargo or Tauri commands. Do not commit machine-specific
paths or local environment scripts.

## Conventions

- TypeScript is strict (`noUncheckedIndexedAccess`, `noUnusedLocals`, `noUnusedParameters`). Avoid
  `any`.
- Rust uses `Result`-based error handling. Avoid `unwrap()`/`expect()` on production paths.
- UI colours come from CSS variables in `src/styles/theme.css`; never hard-code theme colours in
  components or terminal code.
- Terminal output must not be stored in React state.
- New Tauri commands require typed request/response structs and input validation.
- Sensitive values (passwords, tokens) must never be logged or stored in SQLite/localStorage.
- Schema changes must be added as a new numbered migration rather than editing an applied one.
- Branding assets under `public/assets/branding/` are source assets and must not be modified or
  replaced with generated placeholders.

## Manual smoke test (Milestone 3)

1. Start with a fresh profile/data directory (for example by pointing `XDG_DATA_HOME` at a new
   location on Linux) and run `npm run tauri dev` (or launch the built executable).
2. Confirm the Kordexa window opens, the Session Manager finishes loading and shows an empty
   state (no sample data), and no demo/mock labels appear anywhere. Confirm the workspace shows
   the empty state with a new-session action and the settings panel reports storage information.
3. Confirm `kordexa.db` is created under the OS application-data directory (on Linux typically
   `$XDG_DATA_HOME/org.kordexa.desktop/kordexa.db`) and contains the `schema_migrations`,
   `folders`, `sessions` and `settings` tables.
4. Create folders, including a nested folder, and rename one. Create a session from the header,
   workspace empty state, tab bar and folder context menu; verify validation errors (empty
   name/host, invalid port, duplicate name case-insensitively) and that saving shows a busy
   state and keeps the dialog open on error.
5. Open saved sessions as tabs: confirm the tab label matches the session, the content is the
   honest “Not connected” screen, and the status bar says `Not connected`. Clicking the same
   session reuses its tab. Edit a session name and confirm the tab updates; delete the session
   and confirm its tab closes.
6. Right-click a session and test duplicate, edit, move to another folder/root, and delete
   (with confirmation). Duplicate should propose `Name (copy)`, `Name (copy 2)` and copy
   configuration without copying the password.
7. Delete a folder that contains a child folder and sessions: the confirmation must explain
   that children move to the parent folder rather than being deleted. Afterwards confirm the
   child folder and sessions moved to the deleted folder's parent (or root) and none were lost.
8. Password handling: edit a session and enter a password. With a working OS credential service,
   save and reopen the dialog: the password field should be empty and a “saved credential”
   indicator shown. With no credential service (e.g. headless/Xvfb without Secret Service), saving
   must fail with a clear error and leave the session unchanged (or uncreated). Verify the
   password string never appears in `kordexa.db`, in `localStorage` or in logs. Test removing a
   saved credential too.
9. Change the terminal font size and theme (header button and Settings). Restart the app and
   confirm both settings persist (loaded from SQLite), all open terminals refit, and the light
   theme updates the logo, terminal palette, highlights and native title bar. Confirm filters,
   search on open tabs, keyboard/context menus and resizing still behave.
10. Quit and relaunch: folders, nested relationships, sessions and settings must be unchanged.
    Check the development console/log for runtime errors.

> Current scope note: Milestone 3 has no Telnet networking. Saved-session tabs show a local
> “Not connected” screen; no socket is created and no output is simulated.
