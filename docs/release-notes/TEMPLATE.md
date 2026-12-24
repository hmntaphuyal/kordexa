# Kordexa {{TAG}}

Release notes template for the next tagged Kordexa release. Replace the What's New bullets when
creating `docs/release-notes/{{TAG}}.md`; the release workflow renders this template automatically
when no version-specific file exists.

## What's New

- Summarize the user-visible changes in this release and link to
  [CHANGELOG.md](https://github.com/hmntaphuyal/kordexa/blob/{{TAG}}/CHANGELOG.md) for the complete
  list.
- Mention packaging, security, compatibility and known-limitation changes that affect downloads.

## Downloads

| Platform | File | Install / notes |
| --- | --- | --- |
| Linux x64 — Debian/Ubuntu | [`{{DEB_NAME}}`](https://github.com/hmntaphuyal/kordexa/releases/download/{{TAG}}/{{DEB_NAME}}) | `sudo apt install ./{{DEB_NAME}}` |
| Linux x64 — Fedora / RHEL-family | [`{{RPM_NAME}}`](https://github.com/hmntaphuyal/kordexa/releases/download/{{TAG}}/{{RPM_NAME}}) | `sudo dnf install ./{{RPM_NAME}}` (Fedora releases with `webkit2gtk4.1`, or EL10-family with EPEL 10) |
| Windows x64 | [`{{EXE_NAME}}`](https://github.com/hmntaphuyal/kordexa/releases/download/{{TAG}}/{{EXE_NAME}}) | Run the per-user NSIS installer; WebView2 bootstrapper downloads when WebView2 is missing. See [WINDOWS_BUILD.md](https://github.com/hmntaphuyal/kordexa/blob/{{TAG}}/docs/WINDOWS_BUILD.md) |
| Signed updater metadata | [`{{MANIFEST_NAME}}`](https://github.com/hmntaphuyal/kordexa/releases/download/{{TAG}}/{{MANIFEST_NAME}}) | Static HTTPS manifest with per-platform installer URLs and signatures |
| Updater signatures | `{{DEB_SIG}}`, `{{RPM_SIG}}`, `{{EXE_SIG}}` | Signed updater signature files referenced by `{{MANIFEST_NAME}}` |
| Checksums | [`SHA256SUMS.txt`](https://github.com/hmntaphuyal/kordexa/releases/download/{{TAG}}/SHA256SUMS.txt) | Verify installers, signatures and manifest before installing |

All releases are listed on the version-independent
[latest release page](https://github.com/hmntaphuyal/kordexa/releases/latest).

### Install on Debian/Ubuntu

```bash
sudo apt install ./{{DEB_NAME}}
```

### Install on Fedora / RHEL-family

```bash
sudo dnf install ./{{RPM_NAME}}
```

The RPM targets Fedora releases that provide `webkit2gtk4.1` (and RHEL/Rocky/AlmaLinux 10-family
systems with EPEL 10 enabled). See [RPM_PACKAGING.md](https://github.com/hmntaphuyal/kordexa/blob/{{TAG}}/docs/RPM_PACKAGING.md)
for supported systems, dependency details and verification status.

### Windows

Download `{{EXE_NAME}}`, verify its SHA-256 digest, then run it from a standard user account. The
installer creates per-user Start Menu shortcuts and does not require administrator rights. Read
[WINDOWS_BUILD.md](https://github.com/hmntaphuyal/kordexa/blob/{{TAG}}/docs/WINDOWS_BUILD.md) for
runtime verification details.

## Verify downloads and signing status

Release builds include Tauri updater signatures (`.sig`) and `{{MANIFEST_NAME}}` verified by the
embedded updater public key. OS-level code signing is **not** configured: no Authenticode, GPG
package signature or Linux repository signing is present, so Windows SmartScreen or package tools
may warn that the publisher is unknown. Ordinary local/CI builds without signing secrets remain
**unsigned** and have no updater `.sig` files; do not treat a warning as proof that a download is
safe.

`SHA256SUMS.txt` contains SHA-256 hashes for the release installers, updater `.sig` files and
`{{MANIFEST_NAME}}`. On Linux, download the
installers and checksum file into one directory and run:

```bash
sha256sum -c SHA256SUMS.txt
```

To verify only the file you downloaded, use `sha256sum -c --ignore-missing SHA256SUMS.txt`. On
Windows PowerShell, compare:

```powershell
(Get-FileHash .\Kordexa-Setup-x64.exe -Algorithm SHA256).Hash.ToLower()
```

with the matching line in `SHA256SUMS.txt`. A SHA-256 checksum verifies file integrity and that
the bytes match the published checksum file; it is **not** a digital signature and does not prove
who built or signed the artifact. The updater `.sig` file is a Tauri minisign signature verified
by the app, not an OS code-signing certificate or GPG package signature. Download release assets from the official GitHub Release page.

## Known limitations

- Telnet is unencrypted by protocol; do not treat Telnet sessions as secure.
- SSH and serial protocols are not implemented yet.
- Automatic cross-device Global Sync networking, TLS 1.3 transport, asymmetric Ed25519 signatures
  and VPN integration are planned, not part of this release's user-facing flows.
- macOS packaging is not provided.
- Global terminal-output capture and cross-session search are planned.
