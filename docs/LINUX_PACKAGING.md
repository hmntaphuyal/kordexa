# Linux Packaging & Desktop Icon Integration

Kordexa uses the supplied branding assets in `public/assets/branding/` (`kordexa-dark-bg.svg`,
`kordexa-light-bg.svg`, `kordexa-icon.svg`) and generated Tauri icons in `src-tauri/icons/`.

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
then refreshes the icon and desktop caches. No paths point to a development checkout.

## Building Packages

```bash
npm run tauri build
```

## Desktop Environment Limitations

- On Wayland compositors (e.g. GNOME Shell, Sway), window/dock icons are matched via
  `StartupWMClass=kordexa` and the installed `.desktop` file; running the raw binary without
  installing the `.desktop` entry may show a generic icon.
- Fresh-install verification of `.deb` / `.AppImage` inside a clean desktop session should be
  performed before tagging a production release.
