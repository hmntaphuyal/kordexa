# Linux Build and Packaging

Kordexa v0.1.0 publishes a Debian package for x86_64 Linux. AppImage and RPM outputs are not
built or published by v0.1.0 workflows.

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

Or manually:

```bash
npm ci
node scripts/check-versions.mjs
npm run tauri build -- --bundles deb
node scripts/stage-artifacts.mjs linux
```

Outputs:

- Tauri bundle: `src-tauri/target/release/bundle/deb/Kordexa_0.1.0_amd64.deb`
- Public staged artifact: `artifacts/Kordexa_0.1.0_amd64.deb`
- Checksum file: `artifacts/SHA256SUMS.txt`

The package is configured in `src-tauri/tauri.conf.json` with:

- Package name: `kordexa`
- Version: read from `tauri.conf.json` (`0.1.0`)
- Architecture: `amd64`
- Section: `net`
- Priority: `optional`
- Dependencies: `libwebkit2gtk-4.1-0`, `libgtk-3-0` (added by Tauri's Debian bundler)
- Desktop entry template: `packaging/linux/kordexa.desktop.hbs`, installed as `/usr/share/applications/Kordexa.desktop` (`Exec=kordexa`, `Icon=kordexa`, `StartupWMClass=kordexa`)
- Documentation files: `/usr/share/doc/kordexa/copyright` (repository `LICENSE`, Apache-2.0) and `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`
- Shared library: `/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so` (Tauri asset protocol helper)

## Inspect the package

```bash
dpkg-deb -I artifacts/Kordexa_0.1.0_amd64.deb
dpkg-deb -c artifacts/Kordexa_0.1.0_amd64.deb
sha256sum -c artifacts/SHA256SUMS.txt
```

Expected package contents include `/usr/bin/kordexa`, `/usr/share/applications/Kordexa.desktop`,
hicolor icons at 32/64/128/512/256@2 sizes, `/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so`,
`/usr/share/doc/kordexa/copyright` and `/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md`.

## Install and uninstall

On Debian/Ubuntu:

```bash
sudo apt install ./Kordexa_0.1.0_amd64.deb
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
dpkg-deb -x artifacts/Kordexa_0.1.0_amd64.deb "$tmp/root"
dpkg-deb -e artifacts/Kordexa_0.1.0_amd64.deb "$tmp/control"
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

## CI workflow

`.github/workflows/build-linux.yml` builds and stages the `.deb` on `ubuntu-24.04`. It is
reusable from the tagged release workflow and can also be run manually with
`workflow_dispatch`.
