# Building Kordexa

Kordexa is a Tauri 2 desktop application with a Vite/React/TypeScript frontend and a Rust
backend. Builds are reproducible from the committed `package-lock.json` and
`src-tauri/Cargo.lock`.

## Supported build hosts

| Host | Release output | Status |
| --- | --- | --- |
| Ubuntu/Debian x64 | `Kordexa_0.4.1_amd64.deb` | Supported; v0.4.0 is the latest published Linux package and v0.4.1 uses the same build configuration |
| Debian/Ubuntu x64 (Tauri Rust RPM bundler) | `Kordexa-0.4.1-1.x86_64.rpm` | Configured for tagged builds; v0.4.0 is the latest published RPM, built and metadata/payload-validated in CI on Ubuntu 24.04 and locally without Fedora/RHEL tooling; not runtime-tested on Fedora/RHEL-family |
| Windows x64 | `Kordexa-Setup-x64.exe` (NSIS) | Configured for and built on the native Windows GitHub Actions runner; v0.4.0 is the latest published installer and has not been installed or runtime-tested on Windows |
| macOS | Source only | Not packaged or tested for v0.4.1 |

## Prerequisites

- **Node.js 20 or newer** and npm 10+ (CI uses Node 22)
- **Rust 1.94 or newer** via rustup (`src-tauri/Cargo.toml` declares `rust-version = "1.94"`)
- **Tauri 2 system dependencies** for the chosen platform

Platform setup and packaging details:

- [Linux build and packaging](LINUX_BUILD.md)
- [RPM packaging (Fedora/RHEL-family)](RPM_PACKAGING.md)
- [Windows build and NSIS installer](WINDOWS_BUILD.md)
- [Development guide](DEVELOPMENT.md)

## Quick source build

```bash
npm ci
npm run lint
npm run typecheck
npm run build

# Linux x64 .deb
npm run tauri build -- --bundles deb

# Linux x64 .rpm (no rpmbuild required; built with Tauri's Rust RPM bundler)
npm run tauri build -- --bundles rpm

# Windows x64 NSIS installer (run on Windows)
npm run tauri build -- --bundles nsis
```

`npm run tauri build` invokes `npm run build` itself through `beforeBuildCommand`; the explicit
frontend build above is useful when validating the frontend independently.

## Build and verification scripts

| Command | Purpose |
| --- | --- |
| `node scripts/check-versions.mjs` | Verifies `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock` and `tauri.conf.json` versions agree |
| `node scripts/check-versions.mjs --tag v0.4.1` | Also verifies a release tag matches the project version |
| `./scripts/verify.sh` | Runs version check, lint, typecheck, production frontend build, `cargo fmt --check`, clippy and Rust tests |
| `./scripts/build-linux.sh [deb\|rpm\|all] [--skip-install]` | Runs `npm ci` (unless skipped), verifies versions and builds/stages the selected Linux package(s); default is `deb`. When `TAURI_SIGNING_PRIVATE_KEY` is set, enables `createUpdaterArtifacts` and stages the `.sig` file; otherwise remains unsigned |
| `bash scripts/validate-rpm.sh [path]` | Validates an RPM's metadata, exact payload, runtime dependencies, file modes/ownership, desktop entry, license/notices and internal digests using rpm query tools with a temporary rpmdb; runs `rpmlint` when available |
| `pwsh ./scripts/build-windows.ps1` | Runs `npm ci`, verifies versions and builds/stages `Kordexa-Setup-x64.exe` on Windows |
| `node scripts/stage-artifacts.mjs <deb\|linux\|rpm\|windows\|exe>` | Copies the built installer into `artifacts/` under its expected public release filename (fails on a filename mismatch) and updates `artifacts/SHA256SUMS.txt` for known artifacts present |
| `node scripts/checksums.mjs artifacts [--strict]` | Regenerates `SHA256SUMS.txt` from the expected installers plus any present `.sig` files/`update-manifest.json` for the current version, fails if any expected installer is missing, verifies hashes, and with `--strict` rejects unrelated entries |
| `node scripts/validate-artifacts.mjs [dir] [--allow-partial] [--release]` | Checks exact expected filenames/presence, rejects unexpected files, validates updater `.sig` files/manifest when present, and requires all installers (plus `.sig` files and `update-manifest.json` with `--release`) |
| `node scripts/generate-update-manifest.mjs [dir] --tag v<version> --repository owner/repo --notes-file <file>` | Generates and validates the Tauri static updater manifest from staged installers and `.sig` files |
| `node scripts/render-release-notes.mjs v<version> [out]` | Renders versioned release notes (or `docs/release-notes/TEMPLATE.md`) and checks required sections/install commands/updater-manifest/signature and checksum wording |

Build output, `node_modules/`, `src-tauri/target/` and `artifacts/` are ignored by Git.

## Release artifact naming

| Platform | Public filename | Tauri bundle source |
| --- | --- | --- |
| Linux x64 (Debian/Ubuntu) | `Kordexa_0.4.1_amd64.deb` | `src-tauri/target/release/bundle/deb/` |
| Linux x64 (Fedora/RHEL-family) | `Kordexa-0.4.1-1.x86_64.rpm` | `src-tauri/target/release/bundle/rpm/` |
| Windows x64 | `Kordexa-Setup-x64.exe` | `src-tauri/target/release/bundle/nsis/` |

The staging script verifies that Tauri's generated `.deb`, `.rpm` and NSIS filenames exactly
match the expected public names (the Windows workflow copies Tauri's
`Kordexa_0.4.1_x64-setup.exe` to `Kordexa-Setup-x64.exe`). Signed builds also produce
`<installer>.sig` files for each installer; tagged releases add `update-manifest.json` generated
from those signatures. `SHA256SUMS.txt` covers the actual expected installers, `.sig` files and
manifest for the current version and fails if an expected installer is missing. See
[RPM_PACKAGING.md](RPM_PACKAGING.md) and [RELEASE_PROCESS.md](RELEASE_PROCESS.md).

## Icon regeneration

Application icons are generated from the original SVG source:

```bash
npx tauri icon public/assets/branding/kordexa-icon.svg --output src-tauri/icons
```

Do not hand-edit generated icon files; update the SVG source and regenerate.

## Cross-compilation from Debian to Windows

The project does **not** rely on Linux-to-Windows cross-compilation for release artifacts. The
release workflow builds Windows installers on a native `windows-latest` runner so the MSVC
toolchain, Windows SDK, WebView2 metadata and NSIS bundler are genuine native components and can be
validated in a real Windows environment.

An experimental Linux-to-Windows path was investigated using:

- Rust target `x86_64-pc-windows-msvc`
- `cargo-xwin` (downloads MSVC CRT and Windows SDK headers/libraries)
- `clang-cl`, `lld-link`, `llvm-ar`, `llvm-rc` from LLVM
- a local NSIS `makensis` installation for Tauri's NSIS bundler

Local result: using LLVM 19, `cargo-xwin` 0.25.0, NSIS 3.11 (`makensis`) and Tauri 2's NSIS
bundler, the cross-build produced a valid PE32 NSIS installer
(`src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Kordexa_0.4.0_x64-setup.exe`,
staged as `artifacts/Kordexa-Setup-x64.exe`). It was structurally inspected (`file`, `7z`) but
**not installed or executed on Windows**. Cross-compilation does not replace native Windows
install/uninstall and runtime testing, so it is not used for published Windows releases. See
[WINDOWS_BUILD.md](WINDOWS_BUILD.md) for details.

## Reproducibility and version policy

- Keep `package-lock.json` and `src-tauri/Cargo.lock` committed.
- Install frontend dependencies with `npm ci` in CI and release workflows.
- Use `node scripts/check-versions.mjs --tag "$GITHUB_REF_NAME"` before publishing.
- RPM output inherits source file modes; `scripts/build-linux.sh` uses `umask 022` and normalizes
  packaged input permissions (`0755` executable, `0644` data) so local umasks do not leak into the
  package.
- Do not commit build directories, generated installers, `.sig` files, updater signing private
  keys, local databases, logs or machine paths. Tagged release builds require
  `TAURI_SIGNING_PRIVATE_KEY` (and optional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) as GitHub
  Actions secrets; ordinary local/CI builds stay unsigned without keys.
