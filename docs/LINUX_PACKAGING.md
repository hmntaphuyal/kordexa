# Linux Packaging & Desktop Icon Integration

Kordexa uses the branding assets in `public/assets/branding/` (`kordexa-dark-bg.svg`,
`kordexa-light-bg.svg`, `kordexa-icon.svg`) and generated Tauri icons in `src-tauri/icons/`.
`kordexa-icon.svg` is the high-contrast source icon (solid teal gradient tile with a bold terminal
prompt) used to regenerate every PNG/ICO/ICNS size with `npx tauri icon`.

## Files

- Desktop entry: `packaging/linux/org.kordexa.desktop`
- Icon & launcher installer: `packaging/linux/install-icons.sh`

## Installing Icons & Desktop Entry

For a single user (no root):

```bash
bash packaging/linux/install-icons.sh
```

System-wide (for packaging):

```bash
sudo bash packaging/linux/install-icons.sh /usr/share
```

This installs PNG sizes `32x32`, `64x64`, `128x128`, `256x256`, `512x512`, plus
`scalable/apps/kordexa.svg` into `icons/hicolor/` and `org.kordexa.desktop` into `applications/`,
then refreshes the icon and desktop caches. No paths point to a development checkout. The
desktop entry declares `StartupWMClass=kordexa`, which matches the Tauri window's `WM_CLASS` so
GNOME/KDE docks associate the running window with the installed icon.

## Building Packages

```bash
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --release --offline
npm run tauri build -- --bundles deb,appimage -- --offline
```

For the current user to see the icon in the application grid/dock immediately after building
from source, run `bash packaging/linux/install-icons.sh` and ensure a `kordexa` launcher exists
on `PATH` (for example install the release binary into `~/.local/bin/kordexa`). Debian packages
install the hicolor icon sizes and `.desktop` entry automatically under `/usr/share`.

## Desktop Environment Limitations

- On Wayland compositors (e.g. GNOME Shell, Sway), window/dock icons are matched via
  `StartupWMClass=kordexa` and the installed `.desktop` file; running the raw binary without
  installing the `.desktop` entry may show a generic icon.
- A raw binary launched without an installed `.desktop` entry or hicolor icons may show a generic
  dock/app-grid icon depending on the desktop environment.
- Fresh-install verification of `.deb` / `.AppImage` inside a clean desktop session should still
  be performed on each target distribution before tagging a production release.
