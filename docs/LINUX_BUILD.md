# Linux Build and Packaging

Kordexa v0.4.1 builds Debian `.deb` and Fedora/RHEL-family `.rpm` packages for x86_64 Linux,
including signed updater `.sig` files when `TAURI_SIGNING_PRIVATE_KEY` is set for a release
build.
The RPM is built by
`build-linux.sh` and CI on Ubuntu 24.04 and metadata/payload-validated, but native
Fedora/RHEL-family runtime testing is still pending. AppImage is not built or published by
current workflows. See [RPM_PACKAGING.md](RPM_PACKAGING.md) for RPM metadata, dependencies and
the pending runtime-validation checklist.

## Prerequisites (Debian/Ubuntu)

```bash
sudo apt-get update
sudo apt-get install -y \
  build-essential curl wget file libssl-dev libxdo-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

Install Node.js 20+ (CI uses Node 22) and Rust 1.94+ via rustup.

## Build the `.deb`

From the repository root:

```bash
./scripts/build-linux.sh
```

The default target remains `deb`, so `.deb` builds do not install or require RPM build/validation
tools. The script accepts an optional target:

```bash
./scripts/build-linux.sh deb            # default: stage artifacts/Kordexa_0.4.1_amd64.deb (+ .sig if signed)
./scripts/build-linux.sh rpm            # stage artifacts/Kordexa-0.4.1-1.x86_64.rpm (+ .sig if signed)
./scripts/build-linux.sh all            # build and stage both packages
./scripts/build-linux.sh deb --skip-install   # skip npm ci when dependencies are installed
```

Or manually:

```bash
npm ci
node scripts/check-versions.mjs
npm run tauri build -- --bundles deb
node scripts/stage-artifacts.mjs linux
```

Outputs:

- Tauri bundle: `src-tauri/target/release/bundle/deb/Kordexa_0.4.1_amd64.deb`
- Public staged artifact: `artifacts/Kordexa_0.4.1_amd64.deb` and (when signing) `artifacts/Kordexa_0.4.1_amd64.deb.sig`
- Checksum file: `artifacts/SHA256SUMS.txt` (updated for the known release artifacts present in
  `artifacts/`)

The package is configured in `src-tauri/tauri.conf.json` with:

- Package name: `kordexa`
- Version: read from `tauri.conf.json` (`0.4.1`)
- Architecture: `amd64`
- Section: `net`
- Priority: `optional`
- Dependencies: `libwebkit2gtk-4.1-0`, `libgtk-3-0` (added by Tauri's Debian bundler)
- Desktop entry template: `packaging/linux/kordexa.desktop.hbs`, installed as `/usr/share/applications/Kordexa.desktop` (`Exec=kordexa`, `Icon=kordexa`, `StartupWMClass=kordexa`)
- Documentation files: `/usr/share/doc/kordexa/copyright` (repository `LICENSE`, Apache-2.0) and `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`
- Shared library: `/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so` (Tauri asset protocol helper)

## Inspect the package

```bash
dpkg-deb -I artifacts/Kordexa_0.4.1_amd64.deb
dpkg-deb -c artifacts/Kordexa_0.4.1_amd64.deb
sha256sum -c artifacts/SHA256SUMS.txt
```

Expected package contents include `/usr/bin/kordexa`, `/usr/share/applications/Kordexa.desktop`,
hicolor icons at 32/64/128/512/256@2 sizes, `/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so`,
`/usr/share/doc/kordexa/copyright` and `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`.

## Install and uninstall

On Debian/Ubuntu:

```bash
sudo apt install ./Kordexa_0.4.1_amd64.deb
kordexa
sudo apt remove kordexa
```

`apt remove` removes the application, desktop entry and icons. To remove local application data
and Kordexa-owned credential-manager entries cleanly, use **Settings → Danger Zone → Reset
Application Data** before uninstalling. To remove the remaining app-data directory manually after
uninstalling:

```bash
rm -rf "${XDG_DATA_HOME:-$HOME/.local/share}/org.kordexa.desktop"
```

Credentials saved through the desktop keyring are removed separately through the OS credential
manager. Uninstalling the app does not automatically delete keyring entries.

## Build, validate and install the `.rpm` (Fedora/RHEL-family)

Tauri's RPM bundler writes the RPM with the Rust `rpm` crate and does **not** require `rpmbuild`,
so the package can be built on Debian/Ubuntu:

```bash
./scripts/build-linux.sh rpm --skip-install
```

Outputs:

- Tauri bundle: `src-tauri/target/release/bundle/rpm/Kordexa-0.4.1-1.x86_64.rpm`
- Public staged artifact: `artifacts/Kordexa-0.4.1-1.x86_64.rpm` and (when signing) `artifacts/Kordexa-0.4.1-1.x86_64.rpm.sig`
- Checksum file: `artifacts/SHA256SUMS.txt`

`scripts/build-linux.sh` sets `umask 022` and normalizes packaged input permissions
(`0755` executable, `0644` data) because Tauri's RPM bundler inherits source filesystem modes.
The package configuration is described in [RPM_PACKAGING.md](RPM_PACKAGING.md).

Install the RPM query/validation tools on Debian/Ubuntu (they are not needed to build the
`.deb`) and run validation without installing the package:

```bash
sudo apt-get install -y rpm rpm2cpio cpio desktop-file-utils file
bash scripts/validate-rpm.sh artifacts/Kordexa-0.4.1-1.x86_64.rpm
```

This checks header metadata, exact file layout, runtime dependencies, `root:root` ownership and
`0755`/`0644` modes, desktop entry validation, license/notices contents, internal RPM digests and
optional `rpmlint` when installed. Payload extraction prefers `rpm2archive -n` + `tar` and falls
back to `rpm2cpio` + `cpio` (validating the extracted payload, not `rpm2cpio`'s exit code alone) so
Ubuntu 24.04's `rpm` 4.18 quirk does not fail validation. It does not prove runtime behavior on
Fedora/RHEL-family.

Install the published v0.4.0 RPM on Fedora 44+ or RHEL/Rocky/AlmaLinux 10 with EPEL 10:

```bash
sudo dnf install ./Kordexa-0.4.0-1.x86_64.rpm
kordexa
sudo dnf remove kordexa
```

The RPM package itself has no GPG signature (OS repository signing is not configured); release
builds include a Tauri updater `.sig` file and manifest entry. Verify the SHA-256 checksum
(`sha256sum -c SHA256SUMS.txt`) before
installing. Native install/launch/upgrade/removal checks on Fedora and EPEL 10-family systems
remain pending.

### Per-user icon helper (source builds)

For a source build without the `.deb`:

```bash
bash packaging/linux/install-icons.sh                 # ~/.local/share
sudo bash packaging/linux/install-icons.sh /usr/share # system-wide
```

The helper installs hicolor PNG/SVG icons and `org.kordexa.desktop` and refreshes desktop caches
when the cache tools are available. See [LINUX_PACKAGING.md](LINUX_PACKAGING.md) for icon details.

## Isolated verification without root

If root access is unavailable, the package can be unpacked and tested in an isolated root without
touching the host system:

```bash
tmp="$(mktemp -d)"
dpkg-deb -x artifacts/Kordexa_0.4.1_amd64.deb "$tmp/root"
dpkg-deb -e artifacts/Kordexa_0.4.1_amd64.deb "$tmp/control"
```

Package metadata, dependency declarations, maintainer scripts and installed file layout should be
checked. A full system `dpkg -i`/`dpkg -r` (or `apt install`/`apt remove`) round-trip on a clean
desktop VM remains the final release check, especially for desktop-cache triggers and keyring
availability. If root is unavailable, an isolated root can be tested with
`fakeroot dpkg --root=... --force-not-root --force-script-chrootless` after seeding dependency
metadata; report this as an isolated-root install test, not a host system install.

## Headless runtime smoke test

In a clean environment with Xvfb and a valid `DISPLAY`, launch the release binary with an isolated
`XDG_DATA_HOME` to avoid touching local user data. Confirm the window opens, SQLite is created in
the app-data directory, settings and session CRUD work, Telnet negotiation behaves, and secrets do
not appear in SQLite. A desktop keyring daemon (for example `gnome-keyring`) is required to test
saved-password flows; without one, password saving must fail clearly with no plaintext fallback.

## Updater signing for Linux builds

For local signed builds, export the maintainer signing key without printing it:

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$HOME/.config/kordexa/updater-signing.key")"
# export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="..." # only if the key has a password
./scripts/build-linux.sh --skip-install deb
```

Tauri produces `Kordexa_0.4.1_amd64.deb.sig` next to the bundle; the build script stages it and
verifies its base64 minisign trusted comment includes `version:0.4.1`. Without
`TAURI_SIGNING_PRIVATE_KEY`, the build remains unsigned and does not produce `.sig` files. The
private key must never be committed.

## CI workflow

`.github/workflows/build-linux.yml` has separate `linux-deb` and `linux-rpm` jobs on
`ubuntu-24.04`. The `.deb` job installs only the Tauri Linux dependencies and builds/stages the
Debian package; the RPM job additionally installs the query/validation tools and validates the
RPM. Both jobs run lint, typecheck, version checks, artifact validation and checksum
verification. The RPM validation job passes on Ubuntu 24.04 using `rpm2archive -n` + `tar`
extraction with an `rpm2cpio` + `cpio` fallback. The workflow is reusable from the tagged release
workflow and CI, and can also be run manually with `workflow_dispatch`.
