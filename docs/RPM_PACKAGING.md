# RPM Packaging (Fedora / RHEL-family)

## Status

RPM packaging for the current source version `0.4.1` expects `Kordexa-0.4.1-1.x86_64.rpm`;
the latest published RPM remains `Kordexa-0.4.0-1.x86_64.rpm` from the v0.4.0 GitHub Release.
The RPM is built with Tauri's Rust bundler on Debian 13 and in CI on Ubuntu 24.04, and
metadata/payload-validated with `scripts/validate-rpm.sh`, but has not yet been installed,
launched, upgraded or removed on a Fedora/RHEL-family system.

What has been done:

- `src-tauri/tauri.conf.json` enables the `rpm` bundle target and configures RPM metadata, the
  shared desktop entry, license/notices files and runtime package dependencies.
- `scripts/build-linux.sh` can build and stage the RPM on Debian/Ubuntu (`./scripts/build-linux.sh
  rpm` or `all`); the default remains the Debian `.deb` so `.deb` builds do not require RPM tools.
- `.github/workflows/build-linux.yml` has a separate RPM build/validation job that uploads the RPM
  as a workflow artifact. The tagged release workflow expects `.deb`, `.rpm`, `.exe` and
  `SHA256SUMS.txt`, validates exact filenames and rejects missing artifacts.
- `scripts/validate-rpm.sh` prefers `rpm2archive -n` + `tar` for payload extraction and falls back
  to `rpm2cpio` + `cpio` (checking the extracted payload rather than trusting `rpm2cpio`'s exit
  status alone). This fixes the Ubuntu 24.04 `rpm` 4.18 failure where `rpm2cpio` wrote a complete
  valid payload but exited with status 1.
- The published `v0.4.0` RPM was built in CI on Ubuntu 24.04 and metadata/payload-validated there
  and on Debian 13 (`rpm -qp*`, digest checks, `desktop-file-validate`, `rpm -Kv` and checksum
  verification). The local build remains ignored by Git.

What is still pending:

- **Native Fedora/RHEL-family runtime verification**: install, launch, desktop integration,
  SQLite/keyring behavior, upgrade and removal on clean Fedora and EPEL 10-family systems have not
  been performed. Do not describe the RPM as distribution-verified yet.
- `rpmlint` was not installed in the local Debian build environment; it is run automatically by
  `scripts/validate-rpm.sh` when available. CI/release builds report the same boundary.

## Target distributions

The RPM declares `webkit2gtk4.1` and `javascriptcoregtk4.1` as runtime dependencies. Those package
names are provided by recent Fedora releases (for example Fedora 44/45) and by EPEL 10 for
RHEL/Rocky/AlmaLinux 10-family systems. EPEL 8/9 do not provide `webkit2gtk4.1`, so they are not
supported targets for this package. openSUSE or other RPM ecosystems are not tested or claimed.

Build on a modern glibc distribution (the local reference build was produced on Debian 13 x86_64;
the published v0.4.0 CI build was produced on Ubuntu 24.04 x86_64) and validate on each target
distribution before describing it as distribution-verified. The RPM is x86_64-only and does not
replace the Debian `.deb` or Windows installer.

## Build without Fedora/RHEL tooling

Tauri 2's RPM bundler uses the Rust `rpm` crate to write the `.rpm` directly; it does **not**
require `rpmbuild`, and the package can be built on Debian/Ubuntu. The repository scripts:

```bash
# Build only the RPM (after `npm ci` once)
./scripts/build-linux.sh rpm --skip-install

# Or build and stage both Linux packages
./scripts/build-linux.sh all --skip-install

# Or invoke Tauri directly
npm run tauri build -- --bundles rpm
node scripts/stage-artifacts.mjs rpm
```

Outputs:

- Tauri bundle: `src-tauri/target/release/bundle/rpm/Kordexa-0.4.1-1.x86_64.rpm`
- Public staged artifact for the current version: `artifacts/Kordexa-0.4.1-1.x86_64.rpm`
- Shared checksum file: `artifacts/SHA256SUMS.txt`

`scripts/build-linux.sh` sets `umask 022` for Linux builds and normalizes the packaged input modes
before the RPM build. Tauri's RPM bundler inherits file permissions from the source filesystem, so
this keeps the package deterministic with `0755` executables/directories and `0644` data files
instead of leaking a permissive local umask.

## Package configuration

`src-tauri/tauri.conf.json` configures the RPM bundle with:

- `bundle.targets`: `deb`, `rpm`, `nsis`
- `bundle.linux.rpm.epoch`: `0`
- `bundle.linux.rpm.release`: `1`
- `bundle.linux.rpm.desktopTemplate`: `../packaging/linux/kordexa.desktop.hbs` (the same template
  used by the `.deb`, installed as `/usr/share/applications/Kordexa.desktop`)
- `bundle.linux.rpm.depends`:
  `webkit2gtk4.1`, `javascriptcoregtk4.1`, `gtk3`, `libsoup3`, `glib2`, `gdk-pixbuf2`, `cairo`,
  `dbus-libs`, `libgcc`, `glibc`
- `bundle.linux.rpm.files`:
  - `/usr/share/licenses/kordexa/LICENSE` (repository `LICENSE`, Apache-2.0)
  - `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`

Observed metadata in the local v0.4.0 build (`rpm -qpi`/`rpm -qp --queryformat`):

- Name: `kordexa`
- Epoch: `0`, Version: `0.4.0`, Release: `1`, Architecture: `x86_64`
- License: `Apache-2.0`
- URL: `https://github.com/hmntaphuyal/kordexa`
- Summary/Description: from the Tauri product metadata
- Vendor/Packager: empty; Group: `Unspecified` (the Tauri RPM bundler does not expose
  vendor/packager/group configuration, so do not expect these fields to be populated)
- Signature: no GPG package signature (OS signing not configured); release builds include a Tauri updater `.sig` file

Observed installed payload:

- `/usr/bin/kordexa` (x86_64 ELF executable)
- `/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so` (Tauri asset protocol helper)
- `/usr/share/applications/Kordexa.desktop` (`Exec=kordexa`, `Icon=kordexa`,
  `StartupWMClass=kordexa`, `Categories=Network;`, `Terminal=false`)
- Hicolor icons at `32x32`, `64x64`, `128x128`, `256x256@2` and `512x512` under
  `/usr/share/icons/hicolor/<size>/apps/kordexa.png`
- `/usr/share/licenses/kordexa/LICENSE`
- `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`

Observed dependency relationship (`rpm -qpR` in the local build) contains the configured package
names above, plus the soname requirements `libgtk-3.so.0()(64bit)` and
`libwebkit2gtk-4.1.so.0()(64bit)` and standard `rpmlib(...)` capability tags. No `-devel`/`-dev`
packages are required. The validation script checks that all configured runtime dependencies are
present and that no development package dependency leaks in.

Observed file permissions/ownership (`rpm -qp --dump`): directories `0755`, executables
`/usr/bin/kordexa` and `libgsttauriasset.so` `0755`, data/icon/desktop/license files `0644`, all
owned by `root:root`, with no setuid/setgid/sticky bits.

## Validate the RPM without installing it

On Debian/Ubuntu, install the query/validation tools (they are not needed to build, only to
inspect; the `rpm` package provides `rpm2archive` on Ubuntu 24.04 and Debian 13):

```bash
sudo apt-get install -y rpm rpm2cpio cpio desktop-file-utils file
bash scripts/validate-rpm.sh artifacts/Kordexa-0.4.1-1.x86_64.rpm
```

The script uses a temporary rpmdb (no root/host rpm database writes) and verifies:

1. Header metadata (`Name`, `Epoch`, `Version`, `Release`, `Architecture`, `License`, `URL`,
   summary/description).
2. Exact runtime file list and absence of development files.
3. Configured runtime dependencies, WebKitGTK 4.1 requirement and no `-devel`/`-dev` packages.
4. `root:root` ownership and `0755`/`0644` modes with no group/world writable entries.
5. Payload extraction using `rpm2archive -n` + `tar` (preferred), with an `rpm2cpio` + `cpio`
   fallback that checks the extracted payload rather than trusting `rpm2cpio`'s exit status; then
   extracted desktop entry validation via `desktop-file-validate`, executable format (`file`) and
   exact `LICENSE`/`THIRD_PARTY_NOTICES.md` contents.
6. RPM internal digests via `rpm --dbpath <temp> -Kv` (an unsigned package still has valid header
   and payload digests).
7. Optional `rpmlint` errors when `rpmlint` is installed (warnings are printed; local runs may
   report that `rpmlint` is unavailable).

Manual inspection commands:

```bash
rpm -qip artifacts/Kordexa-0.4.1-1.x86_64.rpm
rpm -qpl artifacts/Kordexa-0.4.1-1.x86_64.rpm
rpm -qpR artifacts/Kordexa-0.4.1-1.x86_64.rpm
rpm -qp --dump artifacts/Kordexa-0.4.1-1.x86_64.rpm
(cd artifacts && sha256sum -c SHA256SUMS.txt)
```

## Install / remove on Fedora / RHEL-family

The published v0.4.0 release asset is `Kordexa-0.4.0-1.x86_64.rpm`. Download it with
`SHA256SUMS.txt` from the official v0.4.0 GitHub Release, verify the checksum, then install:

```bash
sudo dnf install ./Kordexa-0.4.0-1.x86_64.rpm
kordexa
sudo dnf remove kordexa
```

The RPM has no GPG package signature (OS signing not configured); release builds include a Tauri
updater `.sig` file referenced by `update-manifest.json`. Verify the SHA-256 checksum against the
published `SHA256SUMS.txt`
before installing; a SHA-256 checksum is an integrity check, not a digital signature. RPM
installs files owned by root; application data lives in the user's app-data directory and is
intentionally preserved on removal (use **Settings → Danger Zone → Reset Application Data** before
uninstalling to clear Kordexa-owned data and credentials).

## Native runtime verification checklist (pending)

Before describing an RPM release as Fedora/RHEL-family verified, test on clean VMs for Fedora 44+
and RHEL/Rocky/AlmaLinux 10 with EPEL 10:

1. Verify the checksum (`sha256sum -c SHA256SUMS.txt`) and `rpm -qip`/`rpm -qpl` metadata.
2. Install with `sudo dnf install ./Kordexa-0.4.0-1.x86_64.rpm` and confirm dependencies resolve
   from the configured repositories.
3. Launch `kordexa`; confirm the window, icon, desktop entry/`StartupWMClass`, SQLite database
   creation and OS keyring behavior (Secret Service availability/failure path).
4. Exercise sessions, TACACS/credential storage, Data Management backup/restore/reset and Telnet
   connectivity.
5. Test upgrade to a rebuilt RPM with an incremented version/release and uninstall with
   `sudo dnf remove kordexa`; confirm installed files are removed and user data behavior matches
   the documented policy.
6. Run `rpmlint` if available on the target and record `rpm -qip`, `rpm -qpl`, `rpm -qpR` output in
   the release verification notes.

Until these checks pass, report the RPM as **built and metadata/payload-validated locally, not
runtime-tested on Fedora/RHEL-family**.
