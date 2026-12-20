# Linux Packaging and Desktop Icon Integration

Kordexa v0.1.0 publishes a Debian `.deb` package for x86_64 Linux. The package is built with
Tauri 2 configuration in `src-tauri/tauri.conf.json`; see [LINUX_BUILD.md](LINUX_BUILD.md) for
build, inspection and verification commands.

## Branding and icons

Branding sources live in `public/assets/branding/` (`kordexa-dark-bg.svg`,
`kordexa-light-bg.svg`, `kordexa-icon.svg`). `kordexa-icon.svg` is the high-contrast source icon
(solid teal gradient tile with a bold terminal prompt) used to regenerate every PNG/ICO/ICNS
size with `npx tauri icon public/assets/branding/kordexa-icon.svg --output src-tauri/icons`.

Generated icons are committed under `src-tauri/icons/` and installed by the Tauri `.deb`
bundler into `/usr/share/icons/hicolor/<size>/apps/`.

## Desktop entry

- Package template: `packaging/linux/kordexa.desktop.hbs` (rendered by Tauri's Debian bundler,
  installed as `/usr/share/applications/Kordexa.desktop`)
- Standalone/source helper entry: `packaging/linux/org.kordexa.desktop`
- Icon/desktop helper: `packaging/linux/install-icons.sh`

The entry declares `Categories=Network;`, `StartupWMClass=kordexa` (matching the Tauri window's
`WM_CLASS`) and a `kordexa` executable. No paths point to a development checkout.

## Source-build icon installation

For a source build without the `.deb`, install icons and a desktop entry for one user:

```bash
bash packaging/linux/install-icons.sh
```

Or system-wide (requires root):

```bash
sudo bash packaging/linux/install-icons.sh /usr/share
```

The helper installs PNG sizes `32x32`, `64x64`, `128x128`, `256x256`, `512x512` and
`scalable/apps/kordexa.svg` into `icons/hicolor/` and `org.kordexa.desktop` into
`applications/`, then refreshes icon/desktop caches when those cache tools are available.

For the current user to see the icon in the app grid/dock immediately after a source build,
also place the release binary on `PATH` (for example install it as `~/.local/bin/kordexa`).
Debian packages handle the desktop entry, icons and `/usr/bin/kordexa` automatically.

## Current packaging scope

- **Debian `.deb`**: Active and built by `scripts/build-linux.sh` and
  `.github/workflows/build-linux.yml`. The staged artifact is
  `artifacts/Kordexa_0.1.0_amd64.deb`.
- **AppImage**: Not built or published by v0.1.0 workflows.
- **RPM**: Document-only future path; not built, tested or published. See
  [RPM_PACKAGING.md](RPM_PACKAGING.md).

## Desktop environment limitations

- On Wayland compositors (GNOME Shell, Sway, etc.), window/dock icon matching relies on the
  installed `StartupWMClass=kordexa` entry. Launching the raw binary without installing the
  `.desktop` entry may show a generic icon.
- The `.deb` should be installed, launched and removed on each target distribution before a
  release is described as distribution-verified. See [LINUX_BUILD.md](LINUX_BUILD.md) for the
  local verification scope and limitations.
