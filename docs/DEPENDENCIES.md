# Dependencies and Licences

Kordexa is licensed under Apache-2.0. Third-party dependencies remain under their own licences.
Exact resolved versions are recorded in `package-lock.json` and `src-tauri/Cargo.lock`. For the
full review process and findings see [DEPENDENCY_LICENSE_REVIEW.md](DEPENDENCY_LICENSE_REVIEW.md)
and [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

## Frontend / build tooling (npm)

| Dependency | Purpose | Licence |
| --- | --- | --- |
| `react`, `react-dom` | UI runtime | MIT |
| `@xterm/xterm` | Terminal emulator core | MIT |
| `@xterm/addon-fit` | Resize terminal to container | MIT |
| `@xterm/addon-search` | Active-terminal search and future captured-output search | MIT |
| `@xterm/addon-unicode11` | Unicode 11 character width rules | MIT |
| `@tauri-apps/api` | Frontend IPC / window API | MIT OR Apache-2.0 |
| `vite` | Frontend dev server and bundler | MIT |
| `@vitejs/plugin-react` | React support for Vite | MIT |
| `typescript` | Type checking | Apache-2.0 |
| `@tauri-apps/cli` | Tauri build/dev CLI (dev dependency) | MIT OR Apache-2.0 |
| `oxlint` | Frontend linter (dev dependency) | MIT |
| `@types/react`, `@types/react-dom`, `@types/node` | TypeScript type definitions (dev) | MIT |

## Backend (Rust crates)

| Crate | Purpose | Licence |
| --- | --- | --- |
| `tauri` | Desktop application framework | MIT OR Apache-2.0 |
| `tauri-build` | Tauri build script helpers (build dependency) | MIT OR Apache-2.0 |
| `tauri-plugin-dialog` | Native save/open dialogs invoked from Rust commands | Apache-2.0 OR MIT |
| `tauri-plugin-opener` | Open/reveal the app-data folder via the OS file manager from Rust | Apache-2.0 OR MIT |
| `serde`, `serde_json` | Serialization for typed commands and updater manifest/events | MIT OR Apache-2.0 |
| `semver` | Update version comparison/validation | MIT OR Apache-2.0 |
| `tauri-plugin-updater` | Signed HTTPS update checks/downloads/install and public-key verification | Apache-2.0 OR MIT |
| `arboard` (`wayland-data-control`) | In-process OS clipboard read/write for terminal copy/paste and Notes-to-terminal paste on Linux/X11, Linux/Wayland, Windows and macOS | MIT OR Apache-2.0 |
| `rusqlite` (`bundled`, `backup`) | SQLite persistence and online backup API via bundled SQLite | MIT |
| `keyring` | OS credential manager integration (Secret Service, Credential Manager, Keychain) | MIT OR Apache-2.0 |
| `keyring-core` | Cross-store credential enumeration for positively owned Kordexa cleanup | MIT OR Apache-2.0 |
| `thiserror` | Typed application error definitions | MIT OR Apache-2.0 |
| `uuid` (`v4`) | Session/folder IDs and credential references | Apache-2.0 OR MIT |
| `tokio` | Async runtime, TCP sockets and timers for Telnet and Sync join-request transport | MIT |
| `futures-util` | Select/stream combinators used by Telnet and Sync transport tasks | MIT OR Apache-2.0 |
| `base64` | Encoding terminal output events over IPC | MIT OR Apache-2.0 |
| `getrandom`, `hex`, `hkdf`, `hmac`, `sha2` | Sync/credential cryptography primitives | MIT OR Apache-2.0 |
| `tempfile` (dev only) | Temporary database files in Rust tests | MIT OR Apache-2.0 |

Major runtime libraries linked through Tauri on Linux include GTK 3 (LGPL-2.1+), WebKitGTK
(LGPL-2.1+ / BSD-style), libsoup 3 (LGPL-2.1+), and JavaScriptCoreGTK (LGPL-2.1+ / BSD-style).
They are dynamically linked system libraries supplied by the Linux distribution and are not
redistributed in the source repository, `.deb` or `.rpm` payloads. The Debian package declares
runtime dependencies on `libwebkit2gtk-4.1-0` and `libgtk-3-0` (added by Tauri's Debian bundler);
the RPM declares runtime package dependencies including `webkit2gtk4.1`,
`javascriptcoregtk4.1`, `gtk3`, `libsoup3`, `glib2`, `gdk-pixbuf2`, `cairo`, `dbus-libs`, `libgcc`
and `glibc`. Windows builds use the system WebView2 runtime and Windows APIs.

## Branding assets

`public/assets/branding/kordexa-dark-bg.svg`, `kordexa-light-bg.svg` and `kordexa-icon.svg` are
original Kordexa project assets covered by the project's Apache-2.0 licence. Generated application
icons in `src-tauri/icons/` are derived from `kordexa-icon.svg`.
