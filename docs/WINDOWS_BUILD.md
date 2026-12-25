# Windows Build and NSIS Installer

Kordexa v0.4.1 builds an x64 Windows installer with Microsoft's MSVC toolchain and Tauri 2's NSIS
bundler, plus a signed updater `.sig` file when release signing secrets are configured. The
v0.4.0 installer is the latest published Windows asset; v0.4.1 has not been published or
runtime-tested on Windows.

## Native Windows prerequisites

- Windows 10 or 11 x64
- Microsoft C++ Build Tools (Desktop development with C++, MSVC v143 toolset and Windows SDK)
- Rust stable with the `x86_64-pc-windows-msvc` target (`rustup default stable-msvc` or
  `rustup target add x86_64-pc-windows-msvc`)
- Node.js 20+ and npm (CI uses Node 22)
- WebView2 Runtime (pre-installed on current Windows 10/11; used at runtime)

Tauri's NSIS bundler downloads the NSIS toolchain automatically on Windows when building the
installer. PowerShell 5.1 or newer is used by the helper script.

## Native build

From a PowerShell prompt in the repository root:

```powershell
pwsh ./scripts/build-windows.ps1
```

Or manually:

```powershell
npm ci
node scripts/check-versions.mjs
npm run lint
npm run typecheck
npm run tauri build -- --bundles nsis
node scripts/stage-artifacts.mjs windows
```

Outputs:

- Tauri bundle: `src-tauri\target\release\bundle\nsis\Kordexa_0.4.1_x64-setup.exe`
- Public staged artifact: `artifacts\Kordexa-Setup-x64.exe`
- Checksum file: `artifacts\SHA256SUMS.txt`

The staging script copies Tauri's versioned installer to the stable release filename
`Kordexa-Setup-x64.exe`.

## NSIS configuration (`src-tauri/tauri.conf.json`)

- Installer: NSIS `.exe`, x64 application target (`x86_64-pc-windows-msvc`)
- Product name: `Kordexa`
- Version: `0.4.1` (verified against `package.json`, Cargo metadata and lockfiles)
- Install mode: `currentUser` (per-user install, no administrator prompt by default)
- Languages: English; language selector disabled
- Compression: LZMA
- Start Menu folder: `Kordexa`
- Installer/uninstaller icons: `src-tauri/icons/icon.ico`
- WebView2 mode: `downloadBootstrapper` with silent installation when WebView2 is missing; this
  requires internet access only when the runtime is absent
- Downgrades: disabled (`allowDowngrades: false`)
- License page: repository Apache-2.0 `LICENSE`
- Updater artifacts: disabled by default in the base config (`createUpdaterArtifacts: false`);
  release builds pass `--config src-tauri/tauri.updater.conf.json` only when
  `TAURI_SIGNING_PRIVATE_KEY` is set, producing `Kordexa-Setup-x64.exe.sig` alongside the
  installer

Uninstall is registered in Windows **Settings → Apps → Kordexa** and removes installed files,
Start Menu shortcuts and install metadata for the current user. Application data and Windows
Credential Manager entries are intentionally preserved on uninstall; remove the app-data directory
for `org.kordexa.desktop` manually if a complete data wipe is desired.

## Native verification checklist

Native Windows installation, uninstallation and runtime testing **must** be performed on a real
Windows 10/11 x64 machine or VM before describing a release as Windows-verified. Minimum checks:

1. Verify the SHA-256 checksum against `SHA256SUMS.txt` and confirm the installer is named
   `Kordexa-Setup-x64.exe` and (for release builds) `.sig`. The installer has no Authenticode
signature; note any SmartScreen warning. A SHA-256
   checksum is an integrity check, not a digital signature.
2. Run the installer as a standard user; confirm install location, Start Menu shortcut and
   uninstall entry.
3. Launch Kordexa; confirm the window opens with the Kordexa icon and title.
4. Confirm `kordexa.db` is created under the platform app-data directory for
   `org.kordexa.desktop` (Tauri `app.path().app_data_dir()`).
5. Create folders and saved sessions, edit settings/theme/display scale and restart to verify
   SQLite persistence.
6. Save a password and TACACS send string; confirm Windows Credential Manager stores them and
   that the strings do not appear in `kordexa.db`, `localStorage` or logs. Confirm error handling
   when secure storage is unavailable.
7. Connect to a local test Telnet server, verify negotiation/output/input, resize, disconnect and
   Reconnect, and test temporary Quick Connect credentials in memory only.
8. Verify TACACS button import/preview, duplicate warning, secret-free preview, stored Send
   String visibility in **Edit TACACS**, `\n`/Enter step playback and button execution.
9. Verify Global Sync local group/version/export/import workflows and that secrets stay in the
   credential manager.
10. Uninstall from **Settings → Apps** (and silent uninstall if applicable); confirm the binary,
    shortcuts and install directory are removed and no unexpected files remain.

## Automated Windows build (recommended release path)

`.github/workflows/build-windows.yml` runs on `windows-latest` using the native MSVC toolchain,
builds only the NSIS bundle, enables updater signing when `TAURI_SIGNING_PRIVATE_KEY` is provided
by the release workflow, stages `Kordexa-Setup-x64.exe` plus `.sig`, validates its generated
`SHA256SUMS.txt` entry and uploads them as workflow artifacts. The tagged release workflow calls
it, verifies all three installers are present (`.deb`, `.rpm`, `.exe`), regenerates/verifies
`SHA256SUMS.txt` for those actual artifacts, and publishes the staged installer together with the
Linux `.deb`, `.rpm` and `SHA256SUMS.txt`. The v0.4.0 release includes the RPM and Windows installer. The published Windows installer has
not been installed or runtime-tested on Windows; run the checklist
below on a native Windows machine or VM before describing Windows as verified.

This is the reliable release path because it uses native MSVC/Windows SDK/NSIS tooling and leaves
runtime verification to a Windows runner or machine. The installer has no Authenticode signature
(OS code signing is not configured) but tagged releases include a Tauri updater `.sig`; verify
its SHA-256 digest against the release `SHA256SUMS.txt` (a checksum, not a digital signature).

## Linux-to-Windows cross-compilation investigation

Cross-compilation was investigated on Debian 13 with:

- `rustup target add x86_64-pc-windows-msvc`
- `cargo install cargo-xwin --locked` (cargo-xwin 0.25.0)
- LLVM 19 tools (`clang-cl`, `lld-link`, `llvm-ar`, `llvm-rc`, `llvm-lib`)
- Tauri CLI's NSIS bundler (requires a local `makensis`; not installed by default on Debian)

The MSVC target compiles Rust dependencies and downloads the MSVC CRT/Windows SDK through
`cargo-xwin`. On Debian 13 (trixie) the following combination produced an installer:

- LLVM 19 tools (`clang-cl`, `lld-link`, `llvm-ar`, `llvm-lib`, `llvm-rc`) on `PATH`
- `cargo-xwin` 0.25.0 with Rust target `x86_64-pc-windows-msvc`
- NSIS 3.11 `makensis` with `NSISDIR` pointing to the NSIS shared data; Tauri's bundler also
  downloads its `nsis_tauri_utils` plugin

Command used locally:

```bash
export PATH="/usr/lib/llvm-19/bin:<nsis-bin>:$PATH"
export NSISDIR="<nsis-share-dir>"
npm run tauri build -- --target x86_64-pc-windows-msvc --bundles nsis \
  --runner cargo-xwin --ci --no-sign -- --offline
```

Local result: Tauri reported `Finished 1 bundle` and produced
`src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Kordexa_0.4.0_x64-setup.exe`
(3.50 MiB), staged as `artifacts/Kordexa-Setup-x64.exe`. `file` identifies it as a PE32
executable (NSIS self-extracting archive), and `7z l` lists the installer payload (`kordexa.exe`
plus NSIS plugins). The link step emitted LNK4099 warnings because the downloaded CRT libraries
reference separate PDB files; this does not prevent the linker from producing the executable.

**Verification boundary:** this installer is **built only**. It has **not** been installed,
uninstalled, signed, or runtime-tested on Windows. Cross-compilation does not prove Windows
runtime behavior, Credential Manager integration, WebView2 behavior or NSIS install/uninstall
correctness. Native Windows GitHub Actions or a real Windows machine must perform the checklist
above before describing a release as Windows-verified. Cross-compilation is therefore an
investigation/packaging-verification path only, not the release path.
