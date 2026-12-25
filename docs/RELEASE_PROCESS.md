# Release Process

Kordexa uses [Semantic Versioning](https://semver.org/) and
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) conventions.

## Version sources

The release version must match in every location below. `scripts/check-versions.mjs` enforces
this automatically:

- `package.json` (`version`)
- `package-lock.json` root package (`packages[""].version`)
- `src-tauri/Cargo.toml` (`[package].version`)
- `src-tauri/Cargo.lock` (`kordexa` package entry)
- `src-tauri/tauri.conf.json` (`version`)
- Release tag: `v<major>.<minor>.<patch>` (for example `v0.4.1`)

The current project version is **0.4.1**. The historical `v0.1.0` GitHub Release assets were
refreshed once on 2026-12-22 without moving that tag; normal tagged releases use the tagged
workflow and never overwrite existing release assets.

## Release artifacts and expected names

`scripts/lib/release-artifacts.mjs` derives expected artifact/signature names from the current
version and RPM release field:

| Kind | Expected filename |
| --- | --- |
| Linux x64 — Debian/Ubuntu | `Kordexa_<version>_amd64.deb` (currently `Kordexa_0.4.1_amd64.deb`) |
| Linux x64 — Fedora/RHEL-family | `Kordexa-<version>-<rpm-release>.x86_64.rpm` (currently `Kordexa-0.4.1-1.x86_64.rpm`) |
| Windows x64 | `Kordexa-Setup-x64.exe` |
| Signed updater signatures | `<installer>.sig` for each of the three installers above |
| Static updater manifest | `update-manifest.json` |
| Checksums | `SHA256SUMS.txt` (hashes installers, `.sig` files and `update-manifest.json`) |

`update-manifest.json` is the static Tauri updater manifest consumed by
`https://github.com/hmntaphuyal/kordexa/releases/latest/download/update-manifest.json`. It
contains `version`, `notes`, `pub_date` and per-target entries (`linux-x86_64-deb`,
`linux-x86_64-rpm`, `windows-x86_64-nsis`) with exact GitHub Release asset URLs and matching
`.sig` contents. Release notes for the current line are `docs/release-notes/v0.4.1.md`.

## Signing keys and GitHub Actions secrets

Kordexa embeds only the Tauri updater **public key** in `src-tauri/tauri.conf.json`. The matching
private key is generated locally outside Git (for example
`~/.config/kordexa/updater-signing.key`, mode `0600`, with its public key at
`~/.config/kordexa/updater-signing.key.pub`) and is never committed, printed in logs or packaged.
The public key must never be replaced with a dummy key.

To publish signed updater artifacts, configure these repository **Actions secrets** before
pushing a release tag:

- `TAURI_SIGNING_PRIVATE_KEY` — full contents of the private key file (required for tagged
  releases).
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — private-key password if one is set (optional when the
  key has no password).

The tagged release verification job fails clearly and does not publish if
`TAURI_SIGNING_PRIVATE_KEY` is missing. Ordinary CI/PR/untagged builds do not receive these
secrets, leave `createUpdaterArtifacts: false` in the base config and remain unsigned, so they
continue to build without keys. Build scripts enable updater artifact signing only when
`TAURI_SIGNING_PRIVATE_KEY` is present via a `--config` override for that build invocation.

## Pre-release checklist

1. Update the version in all five files above (or keep them in sync at the chosen version).
2. Update [`CHANGELOG.md`](../CHANGELOG.md), `README.md`, `docs/USER_GUIDE.md` and add
   `docs/release-notes/v<version>.md` (or update the template). Keep verification statements
   honest about what was built, installed, runtime-tested and left pending.
3. Run `./scripts/verify.sh` and confirm lint, typecheck, frontend build, `cargo fmt`, clippy and
   Rust tests pass. Also run `node scripts/check-versions.mjs`.
4. Confirm the updater public key in `src-tauri/tauri.conf.json` matches the maintainer's local
   keypair and that `TAURI_SIGNING_PRIVATE_KEY` (plus optional password) exists as GitHub Actions
   secrets. Never embed or commit the private key; never disable TLS/signature verification to
   work around missing secrets.
5. Build and test Linux packages locally. With the signing key exported in the environment,
   `./scripts/build-linux.sh deb` and `./scripts/build-linux.sh rpm` produce signed installers and
   `.sig` files; without the key they produce unsigned installers only. Inspect the `.deb` with
   `dpkg-deb -I/-c`, validate the RPM with `bash scripts/validate-rpm.sh`, verify
   `scripts/validate-artifacts.mjs artifacts --allow-partial` and `sha256sum -c SHA256SUMS.txt`.
   Optionally launch an extracted `.deb` binary under Xvfb with isolated XDG directories.
6. State clearly what was runtime-tested. As with v0.3.2/v0.4.0, native Fedora/RHEL-family
   install/launch/upgrade/removal and Windows install/uninstall/runtime checks require those
   environments and must not be claimed from a Linux build alone.
7. Confirm Windows CI/release workflow configuration signs the NSIS installer when secrets are
   present and that the tagged release workflow can stage all expected artifacts.
8. Validate updater scripts and signatures (synthetic artifacts can exercise the scripts without
   publishing):

   ```bash
   node scripts/validate-artifacts.mjs artifacts --allow-partial
   # After all three installers and .sig files exist (signed build or synthetic check):
   node scripts/generate-update-manifest.mjs artifacts --tag "v<version>" \
     --repository hmntaphuyal/kordexa --notes-file release-notes.md
   node scripts/validate-artifacts.mjs artifacts --release
   node scripts/checksums.mjs artifacts --strict
   (cd artifacts && sha256sum -c SHA256SUMS.txt)
   node scripts/render-release-notes.mjs "v<version>" release-notes.md
   ```

   These commands fail on missing/misnamed/unexpected artifacts or signatures, validate `.sig`
   base64 minisign trusted-comment version binding and manifest URL/platform shape, include only
   the expected installers/`.sig`/manifest in `SHA256SUMS.txt` in deterministic order, and verify
   every generated hash.
9. Run dependency checks: `npm audit --omit=dev --audit-level=high` and
   `cargo audit --file src-tauri/Cargo.lock`. Review [SECURITY_REVIEW.md](SECURITY_REVIEW.md) and
   [DEPENDENCY_LICENSE_REVIEW.md](DEPENDENCY_LICENSE_REVIEW.md).
10. Confirm no build output, databases, credentials, private keys, logs, machine paths or
    competitor names are tracked (`git status --short`, `git ls-files`).
11. Only then create and push a new version tag. Do not move/delete an existing tag or overwrite
    published release assets through normal automation.

## Tagged release automation

`.github/workflows/release.yml` triggers on tags matching `v*` and:

1. Runs a read-only `verify` job that requires `TAURI_SIGNING_PRIVATE_KEY`, verifies the tag
   matches the project version with `node scripts/check-versions.mjs --tag`, and refuses to
   continue if a GitHub Release already exists for that tag.
2. Calls reusable `.github/workflows/build-linux.yml` (passing signing secrets), whose separate
   `linux-deb` and `linux-rpm` jobs build and validate the signed `.deb`/`.rpm` on `ubuntu-24.04`
   with `createUpdaterArtifacts` enabled only for that run, validate `.sig` presence and upload
   installers plus `.sig` files. RPM validation uses rpm query tools only (the RPM itself is built
   by Tauri's Rust RPM bundler; no `rpmbuild` is required).
3. Calls `.github/workflows/build-windows.yml` (passing signing secrets) to build and validate the
   signed NSIS installer and `Kordexa-Setup-x64.exe.sig` on `windows-latest`.
4. In the `publish` job (the only job with `contents: write`), refuses to continue if a draft or
   published release already exists for the tag, downloads all three artifact sets, renders
   release notes from `docs/release-notes/<tag>.md`, generates `update-manifest.json` from the
   staged installers and `.sig` contents, validates exact filenames, signatures and manifest with
   `scripts/validate-artifacts.mjs --release`, regenerates/verifies `SHA256SUMS.txt` with
   `scripts/checksums.mjs --strict`, and runs `sha256sum -c`.
5. Creates a **draft** GitHub Release with the `.deb`, `.rpm`, `.exe`, their `.sig` files,
   `update-manifest.json` and `SHA256SUMS.txt`, then verifies via the GitHub API that the draft
   contains exactly those eight expected assets. If any asset is missing/unexpected the job fails
   and the release is not published.
6. Only after verification does it publish the release. Release-note rendering requires
   **What's New**, a **Downloads** table with actual release links, Debian/Ubuntu and RPM-family
   install commands, Windows guidance, updater manifest and `.sig` signature explanations,
   unsigned ordinary-build transparency, and an explanation that SHA-256 checksums are not
   digital signatures.

Build jobs run with read-only `contents: read`; repository write permission is limited to the
publish job. No frontend updater capability is granted; the app verifies signatures in Rust.

## Release notes requirements

Use [docs/release-notes/TEMPLATE.md](release-notes/TEMPLATE.md) for the next tagged release or a
version-specific file. Required content:

- `## What's New` bullets for user-visible changes and verification boundaries.
- `## Downloads` table with actual release asset links (including `update-manifest.json` and
  `.sig` files) and a `https://github.com/hmntaphuyal/kordexa/releases/latest` reference; do not
  link an installer asset until it actually exists in a published release.
- Debian/Ubuntu command `sudo apt install ./Kordexa_0.4.1_amd64.deb` (versioned to the release).
- RPM-family command `sudo dnf install ./Kordexa-0.4.1-1.x86_64.rpm` (versioned to the release).
- Windows installer guidance (`Kordexa-Setup-x64.exe`, per-user NSIS install, WebView2 bootstrapper
  behavior).
- Explanation of signed updater `.sig` files/`update-manifest.json` validated by the embedded
  public key, plus transparency that ordinary local/CI builds are unsigned and OS code signing
  (Authenticode/GPG/repository signing) is not configured.
- SHA-256 verification commands and an explanation that a checksum verifies file integrity but is
  **not** a digital signature and does not prove publisher identity or OS code signing.

The v0.4.1 notes describe the native clipboard paste fixes and verification scope; v0.4.0
notes describe the bounded Rust terminal work, signed updater, four themes, font customization,
semantic highlighting and release automation changes. Historical v0.3.x/v0.2.x/v0.1.x notes
remain as published records.

## After publishing

1. Download the release assets and verify `sha256sum -c SHA256SUMS.txt`, including `.sig` files
   and `update-manifest.json`.
2. Perform clean-machine installation/uninstallation checks for published platforms and record
   results in the release notes or issue tracker.
3. Do not mark a Windows release as fully verified until native Windows installation,
   uninstallation and runtime smoke tests have passed.
4. Do not mark an RPM release as Fedora/RHEL-family verified until native install, launch,
   upgrade, dependency resolution and removal checks pass on supported distributions.
5. Do not claim end-to-end in-app update installation/restart verified until tested from a
   published signed older version to a newer signed release on the target OS; signature/version
   validation and script tests alone do not replace that runtime check.

## Signing status

Tagged release builds in v0.4.1 include Tauri updater `.sig` files and `update-manifest.json`
verified by the embedded public key. OS code signing is still not configured: there is no
Windows Authenticode signature, GPG package signature or Linux repository signing. Ordinary
local/CI builds without `TAURI_SIGNING_PRIVATE_KEY` are unsigned and produce no `.sig` files.
`SHA256SUMS.txt` is generated from the actual expected release artifacts and is not a substitute
for code signing or GPG signing.
