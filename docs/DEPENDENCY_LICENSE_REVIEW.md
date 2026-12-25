# Dependency Licence Review

Review date: 2026-12-21 (Kordexa v0.1.0); v0.4.0 lockfile update noted 2026-12-24; v0.4.1
lockfile update noted 2026-12-25

This review began with the v0.1.0 locks (`package-lock.json`, `src-tauri/Cargo.lock`) and is
refreshed with each lockfile change. It is a licence inventory and compliance assessment,
not legal advice; maintainers should re-run the checks whenever dependencies change. The v0.4.0
locks (`package-lock.json` and 505-crate `src-tauri/Cargo.lock`) added `tauri-plugin-updater`
(Apache-2.0 OR MIT), `semver` (MIT OR Apache-2.0) and `serde_json` (MIT OR Apache-2.0) plus
their permissive transitive dependencies. The v0.4.1 locks (`package-lock.json` and 527-crate
`src-tauri/Cargo.lock`) add `arboard` 3.7.0 (`MIT OR Apache-2.0`) with `wayland-data-control`
and its transitive X11/Wayland/Windows clipboard crates (`wayland-*`, `wl-clipboard-rs`,
`clipboard-win`, `error-code`, `os_pipe`, `quick-xml`, `tree_magic_mini`, `x11rb` dependencies
and related helpers). All entries declare recognised permissive licences; no GPL/AGPL or
proprietary dependency was added.

## Method

| Ecosystem | Command / source | Result |
| --- | --- | --- |
| Frontend | `npm ci` + inspection of `license` fields in `package-lock.json` | 110 package entries with declared licences; none unreviewed |
| Rust | `cargo metadata --format-version 1` (527 resolved package entries) | All entries declare recognised licences; no missing `license` fields |
| Vulnerability data | `npm audit --omit=dev --audit-level=high`; `cargo audit --file src-tauri/Cargo.lock` | See [SECURITY_REVIEW.md](SECURITY_REVIEW.md) |

`package-lock.json` and `src-tauri/Cargo.lock` are committed and are the authoritative resolved
version lists. CI uses `npm ci` so installs follow the lockfile.

## Frontend (npm) summary

Declared licence expressions across 110 package entries:

| Licence | Entries |
| --- | --- |
| MIT | 60 |
| Apache-2.0 | 23 |
| Apache-2.0 OR MIT | 13 |
| MPL-2.0 | 12 (the `lightningcss` platform packages used by Vite) |
| ISC | 1 (`picocolors`) |
| BSD-3-Clause | 1 (`source-map-js`) |

All are OSI-approved permissive or weak file-level copyleft licences compatible with distributing
Kordexa under Apache-2.0. `lightningcss` is a build-time tool; its MPL-2.0 terms apply to the tool
itself and any files modified from it. Kordexa does not modify `lightningcss`. No GPL, AGPL or
proprietary build dependency was found.

Direct dependencies: React/React DOM (MIT), xterm.js and its Fit/Search/Unicode11 addons (MIT),
`@tauri-apps/api` (MIT OR Apache-2.0), Vite (MIT), `@vitejs/plugin-react` (MIT), TypeScript
(Apache-2.0), `@tauri-apps/cli` (MIT OR Apache-2.0), `oxlint` (MIT), and type packages (MIT).

## Rust (cargo) summary

Licence expressions across all 527 resolved package entries from `cargo metadata`:

| Licence expression | Entries |
| --- | ---: |
| MIT OR Apache-2.0 | 240 |
| MIT | 127 |
| Apache-2.0 OR MIT | 54 |
| Unicode-3.0 | 18 |
| Zlib OR Apache-2.0 OR MIT | 17 |
| MIT/Apache-2.0 | 15 |
| MPL-2.0 | 5 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| Unlicense OR MIT | 4 |
| Apache-2.0 | 4 |
| BSD-3-Clause | 3 |
| Apache-2.0/MIT | 3 |
| Zlib | 3 |
| Apache-2.0 OR ISC OR MIT | 3 |
| ISC | 3 |
| BSL-1.0 | 2 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| MIT OR Apache-2.0 OR Zlib | 2 |
| Unlicense/MIT | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| BSD-3-Clause AND MIT | 1 |
| BSD-3-Clause/MIT | 1 |
| Apache-2.0 AND MIT | 1 |
| Apache-2.0 / MIT | 1 |
| Apache-2.0 AND ISC | 1 |
| Apache-2.0 WITH LLVM-exception | 1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |
| CDLA-Permissive-2.0 | 1 |
| **Total** | **527** |

Every entry has a recognised SPDX-style licence expression. No GPL/AGPL or unlicensed crate was
found.

### Weak-copyleft / notice-bearing components

| Component(s) | Licence | Role and assessment |
| --- | --- | --- |
| `cssparser` 0.38.0, `cssparser-macros` 0.7.1, `selectors` 0.41.0 | MPL-2.0 | Transitive through `dom_query`/`wry`/`tauri-utils` HTML/CSS handling. File-level copyleft; Kordexa does not modify these crates. Source is publicly available on crates.io and lockfile pins exact versions. |
| `dtoa-short` 0.3.5 | MPL-2.0 | Transitive serialization helper; unmodified. |
| `option-ext` 0.2.0 | MPL-2.0 | Transitive path/extension helper; unmodified. |
| `r-efi` 5.3.0, 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | Dual/triple choice; Kordexa relies on the permissive MIT/Apache-2.0 option. Included only for UEFI target support in transitive tooling. |
| ICU crates (`icu_*`, `tinystr`, `writeable`, `yoke*`, `zerovec*`, `zerofrom*`, `zerotrie`, `litemap`, `potential_utf`, `unicode-ident`) | Unicode-3.0 / MIT / Apache-2.0 | Permissive Unicode licence with attribution/notice requirements; included in third-party notices. |
| `adler2` | 0BSD | Permissive; no attribution required (notice still included). |
| `webpki-root-certs` 1.0.12 | CDLA-Permissive-2.0 | Transitive TLS root-certificate data for update/network dependencies; data is redistributed unmodified under the community data licence. |
| `dunce` | CC0-1.0 OR MIT-0 OR Apache-2.0 | Permissive alternative. |
| `clipboard-win` 5.5.1, `error-code` 3.4.0 | BSL-1.0 | Transitive Windows clipboard helpers through `arboard`; Boost Software License 1.0 is permissive and requires no source disclosure. |

### System libraries

On Linux, GTK 3, WebKitGTK, JavaScriptCoreGTK and libsoup 3 are dynamic system libraries supplied
by the distribution (LGPL-2.1+ / BSD-style) and are not bundled in the repository, `.deb` or `.rpm`
payload's application code. The `.deb` declares runtime package dependencies on
`libwebkit2gtk-4.1-0` and `libgtk-3-0`. RPM packaging is published in the v0.4.0 release using
the same dependency graph; the RPM declares
runtime package dependencies on `webkit2gtk4.1`, `javascriptcoregtk4.1`, `gtk3`, `libsoup3`,
`glib2`, `gdk-pixbuf2`, `cairo`, `dbus-libs`, `libgcc` and `glibc`. No additional bundled
third-party libraries are introduced by RPM packaging. On Windows, Microsoft Edge WebView2 is
provided by the OS/runtime bootstrapper, not redistributed in the repository.

## Attribution and redistribution

- Project licence: Apache License 2.0 (`LICENSE`).
- Summary of third-party components: [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
- Full licence texts and copyright notices for each npm/crate release are available in the
  installed package metadata (`node_modules/<pkg>/LICENSE*`, Cargo registry crate sources) and
  from the upstream registries referenced in the lockfiles.
- Binary distributions should remain accompanied by `LICENSE` and `THIRD_PARTY_NOTICES.md`. Both
  the `.deb` and RPM packages install the project license and third-party notices (the RPM
  installs `LICENSE` under `/usr/share/licenses/kordexa/` and `THIRD_PARTY_NOTICES.md` under
  `/usr/share/doc/kordexa/`).
- MPL-2.0 components are unmodified; if any are patched in future, publish the modified source
  files as required by MPL-2.0 and update this review.
- No dependency has been relicensed or replaced in a way that changes its declared terms.

## Re-running this review

```bash
npm ci
npm ls --all --json > /tmp/kordexa-npm-tree.json
cargo metadata --manifest-path src-tauri/Cargo.toml --format-version 1 > /tmp/kordexa-metadata.json
cargo audit --file src-tauri/Cargo.lock
npm audit --omit=dev --audit-level=high
```

Review any dependency that lacks a `license` field, introduces GPL/AGPL/proprietary terms, changes
lockfile ownership, or adds native/system library requirements.
