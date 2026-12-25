# Third-Party Notices

Kordexa is licensed under the Apache License, Version 2.0 (`LICENSE`). This file summarises
third-party components used by Kordexa v0.4.1; it does not replace the full licence texts shipped
with each dependency. Exact versions are pinned in `package-lock.json` and
`src-tauri/Cargo.lock`. See [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md),
[docs/DEPENDENCY_LICENSE_REVIEW.md](docs/DEPENDENCY_LICENSE_REVIEW.md) and
[docs/SECURITY_REVIEW.md](docs/SECURITY_REVIEW.md).

## Direct Rust crates

| Crate | Licence |
| --- | --- |
| `tauri` 2.x, `tauri-build` 2.x, `tauri-plugin-dialog` 2.x, `tauri-plugin-opener` 2.x, `tauri-plugin-updater` 2.x | Apache-2.0 OR MIT |
| `arboard` 3.7.x | MIT OR Apache-2.0 |
| `serde` 1.x, `serde_json` 1.x | MIT OR Apache-2.0 |
| `rusqlite` 0.44.x with bundled SQLite (backup feature includes `libsqlite3-sys`) | MIT (SQLite itself is public domain) |
| `keyring` 4.2.x (with platform-native stores), `keyring-core` 1.1.x | MIT OR Apache-2.0 |
| `thiserror` 2.x | MIT OR Apache-2.0 |
| `uuid` 1.x | Apache-2.0 OR MIT |
| `tokio` 1.x | MIT |
| `futures-util` 0.3.x | MIT OR Apache-2.0 |
| `base64` 0.23.x | MIT OR Apache-2.0 |
| `getrandom` 0.3.x, `hex` 0.4.x, `hkdf` 0.13.x, `hmac` 0.13.x, `sha2` 0.11.x | MIT OR Apache-2.0 |
| `tempfile` 3.x (dev/test only) | MIT OR Apache-2.0 |

Selected transitive components with notice or weak-copyleft terms:

- **MPL-2.0**: `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`.
- **Unicode-3.0** (combined with MIT/Apache-2.0 in many cases): ICU4X components (`icu_*`),
  `tinystr`, `writeable`, `yoke`, `yoke-derive`, `zerovec`, `zerovec-derive`, `zerofrom`,
  `zerofrom-derive`, `zerotrie`, `litemap`, `potential_utf`, `unicode-ident`.
- **Apache-2.0 WITH LLVM-exception**: `linux-raw-sys`, `rustix`, `target-lexicon`, `wasi`,
  `wasip2`, `wit-bindgen`.
- **BSD-3-Clause**: `brotli`, `brotli-decompressor`, `alloc-no-stdlib`, `alloc-stdlib`,
  `num_enum`, `num_enum_derive`.
- **BSL-1.0**: `clipboard-win`, `error-code` (transitive through `arboard` on Windows).
- **CDLA-Permissive-2.0**: `webpki-root-certs` (transitive TLS root certificates bundled by update/network dependencies).
- **0BSD**: `adler2`. **ISC**: `libloading`. **CC0-1.0 OR MIT-0 OR Apache-2.0**: `dunce`.
- **Unlicense OR MIT**: `aho-corasick`, `byteorder`, `memchr`, `same-file`, `walkdir`,
  `winapi-util`.
- **MIT OR Apache-2.0 OR LGPL-2.1-or-later**: `r-efi` (Kordexa relies on the permissive option).
- **Zlib**: 21 transitive crates (e.g. compression/miniz-related dependencies).
- **MIT / Apache-2.0 / BSD / ISC / Zlib**: the remaining transitive crates in the Cargo lockfile.

## Direct npm packages

| Package | Licence |
| --- | --- |
| `react`, `react-dom` | MIT |
| `@xterm/xterm` | MIT |
| `@xterm/addon-fit`, `@xterm/addon-search`, `@xterm/addon-unicode11` | MIT |
| `@tauri-apps/api` | MIT OR Apache-2.0 |
| `vite` | MIT |
| `@vitejs/plugin-react` | MIT |
| `typescript` | Apache-2.0 |
| `@tauri-apps/cli` | MIT OR Apache-2.0 |
| `oxlint` | MIT |
| `@types/react`, `@types/react-dom`, `@types/node` | MIT |

Selected transitive npm components:

- **MPL-2.0**: `lightningcss` platform packages (build-time CSS tooling; unmodified).
- **ISC**: `picocolors`.
- **BSD-3-Clause**: `source-map-js`.
- **MIT / Apache-2.0 / Apache-2.0 OR MIT**: remaining packages listed in `package-lock.json`.

## System libraries and runtimes

Kordexa dynamically uses operating-system webview and desktop libraries that are not
redistributed in this repository: WebKitGTK / GTK 3 / JavaScriptCoreGTK / libsoup on Linux,
Microsoft Edge WebView2 on Windows, and system WebKit on macOS. Their licences and notices are
provided by the operating system or runtime distribution.

## Full licence texts

Full licence texts and copyright notices for each dependency are included in the respective npm
package directory (`node_modules/<package>/`) and Cargo registry source. Distribution of a built
Kordexa binary must include `LICENSE` and this `THIRD_PARTY_NOTICES.md` alongside the software.
