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
- Release tag: `v<major>.<minor>.<patch>` (for example `v0.2.0`)

The current project version is **0.3.2**. The existing historical `v0.1.0` GitHub Release assets
were explicitly refreshed once on 2026-12-22 (by maintainer request) without moving that tag;
future releases use the normal tagged release automation rather than overwriting existing release
assets.

## Release artifacts and expected names

`scripts/lib/release-artifacts.mjs` derives the expected artifact names from the current version
and RPM release field:

| Platform | Expected filename |
| --- | --- |
| Linux x64 — Debian/Ubuntu | `Kordexa_<version>_amd64.deb` (currently `Kordexa_0.3.2_amd64.deb`) |
| Linux x64 — Fedora/RHEL-family | `Kordexa-<version>-<rpm-release>.x86_64.rpm` (currently `Kordexa-0.3.2-1.x86_64.rpm`) |
| Windows x64 | `Kordexa-Setup-x64.exe` |
| Checksums | `SHA256SUMS.txt` (contains hashes for the three installers above only) |

Downloads are listed on the repository's
[latest release page](https://github.com/hmntaphuyal/kordexa/releases/latest) and in the
version-specific release notes. The v0.3.2 GitHub Release publishes the `.deb`, `.rpm`, `.exe` and
`SHA256SUMS.txt` assets.

## Pre-release checklist

1. Update the version in all five files above (or keep them in sync at the chosen version).
2. Update [`CHANGELOG.md`](../CHANGELOG.md); move unreleased entries (including RPM packaging) into
   the new version section, and add `docs/release-notes/v<version>.md` or update
   `docs/release-notes/TEMPLATE.md` content for the release.
3. Run `./scripts/verify.sh` and confirm lint, typecheck, frontend build, `cargo fmt`, clippy and
   Rust tests pass. Also run `node scripts/check-versions.mjs`.
4. Build and test the Linux `.deb` with `./scripts/build-linux.sh`; inspect with `dpkg-deb -I/-c`
   and verify install/uninstall in an isolated or clean environment.
5. Build the RPM with `./scripts/build-linux.sh rpm` and validate metadata, payload, dependencies,
   file modes and digests with `bash scripts/validate-rpm.sh`. Native Fedora/RHEL-family install,
   launch, upgrade and removal checks should be performed on clean VMs (Fedora releases providing
   `webkit2gtk4.1` and RHEL/Rocky/AlmaLinux 10 with EPEL 10) before describing the RPM as
   distribution-verified. If publishing before those runtime checks (as with the v0.3.2
   release), release notes and docs must clearly state that the RPM is built and
   metadata/payload-validated but not runtime-tested on Fedora/RHEL-family. Record `rpmlint`
   results when available.
6. Confirm Windows CI/release workflow configuration is unchanged or perform native Windows
   install/uninstall/runtime checks on a Windows runner or VM. A Linux-to-Windows cross-build can
   validate NSIS packaging output but does not replace Windows runtime testing. State clearly what
   was built, installed, tested and not tested.
7. Stage all three installers and generate/verify checksums:

   ```bash
   node scripts/validate-artifacts.mjs artifacts
   node scripts/checksums.mjs artifacts --strict
   (cd artifacts && sha256sum -c SHA256SUMS.txt)
   node scripts/render-release-notes.mjs "v<version>" release-notes.md
   ```

   These commands fail on missing/misnamed/unexpected artifacts, include only the actual expected
   installers in `SHA256SUMS.txt` in a deterministic sorted order, and verify every generated
   hash.
8. Run dependency checks: `npm audit --omit=dev --audit-level=high` and
   `cargo audit --file src-tauri/Cargo.lock`. Review [SECURITY_REVIEW.md](SECURITY_REVIEW.md) and
   [DEPENDENCY_LICENSE_REVIEW.md](DEPENDENCY_LICENSE_REVIEW.md).
9. Confirm no build output, databases, credentials, logs, machine paths or competitor names are
   tracked (`git status --short`, `git ls-files`).
10. Only then create and push a new version tag. Do not move or delete an existing tag or
    overwrite published release assets through normal automation. Any explicit maintainer-approved
    historical refresh (such as the one-off v0.1.0 installer refresh on 2026-12-22) must leave
    the tag unchanged, rebuild all expected installers, validate exact assets/checksums, and
    update docs only after the assets actually exist.

## Tagged release automation

`.github/workflows/release.yml` triggers on future tags matching `v*` and:

1. Verifies the tag matches the project version with `node scripts/check-versions.mjs --tag` and
   refuses to continue if a GitHub Release already exists for that tag.
2. Calls `.github/workflows/build-linux.yml`, whose separate `linux-deb` and `linux-rpm` jobs
   build and validate the `.deb` and `.rpm` on `ubuntu-24.04`, then uploads them as workflow
   artifacts. RPM validation uses rpm query tools only (the RPM itself is built by Tauri's Rust
   RPM bundler; no `rpmbuild`/Fedora packages are required).
3. Calls `.github/workflows/build-windows.yml` to build and validate the NSIS installer on
   `windows-latest`, staging `Kordexa-Setup-x64.exe`.
4. In the publish job (the only job with `contents: write`), refuses to continue if a draft or
   published release already exists for the tag, downloads all three artifact sets, validates
   exact filenames and presence with `scripts/validate-artifacts.mjs`, regenerates and verifies
   `SHA256SUMS.txt` for those actual artifacts with `scripts/checksums.mjs --strict`, and checks it
   again with `sha256sum -c`.
5. Renders release notes from `docs/release-notes/<tag>.md` (or `docs/release-notes/TEMPLATE.md`)
   with `scripts/render-release-notes.mjs`. The notes must include **What's New**, a **Downloads**
   table with actual GitHub Release links, Debian/Ubuntu and RPM-family install commands, Windows
   installer guidance, unsigned-build transparency, and an explanation that SHA-256 checksums are
   integrity checks, not digital signatures.
6. Creates a **draft** GitHub Release with the `.deb`, `.rpm`, `.exe` and `SHA256SUMS.txt`, then
   verifies via the GitHub API that the draft contains exactly those four expected assets. If any
   asset is missing or unexpected, the job fails and the release is not published. Only after
   verification does it publish the release.

Build jobs run with read-only `contents: read` permission; repository write permission is limited
to the publish job. The workflow has a non-cancelling concurrency group and duplicate-release
checks so an incomplete concurrent run cannot publish a partial release.

## Release notes requirements

Use [docs/release-notes/TEMPLATE.md](release-notes/TEMPLATE.md) for the next tagged release (or a
version-specific file). Required content:

- `## What's New` bullets for user-visible changes.
- `## Downloads` table with actual release asset links and a
  `https://github.com/hmntaphuyal/kordexa/releases/latest` reference for the version-independent
  latest release; do not link an installer asset until it actually exists in a published release.
- Debian/Ubuntu command `sudo apt install ./Kordexa_0.3.2_amd64.deb` (versioned to the release).
- RPM-family command `sudo dnf install ./Kordexa-0.3.2-1.x86_64.rpm` (versioned to the release).
- Windows installer guidance (`Kordexa-Setup-x64.exe`, per-user NSIS install, WebView2 bootstrapper
  behavior).
- Explicit statement that builds are unsigned, with no Authenticode, GPG package or repository
  signing configured.
- SHA-256 verification commands and an explanation that a checksum verifies file integrity and
  matches the published checksum file, but is **not** a digital signature and does not prove
  publisher identity or that a build was signed.

The v0.3.2 notes describe the TACACS double-escaped Send String import normalization and
playback fix and the release verification scope. Historical v0.3.1 notes describe Send String
newline/Enter playback and Edit TACACS Send String visibility. Historical v0.3.0 notes describe
the native Rust terminal core, clipboard/input fixes, stale-version and cache invalidation fix,
and clean release artifact staging. Historical v0.1.0 notes record the documented 2026-12-22
release-asset refresh (tag unchanged). All current notes state the Fedora/RHEL-family, Windows
and macOS runtime verification boundaries.

## After publishing

1. Download the release assets and verify `sha256sum -c SHA256SUMS.txt`.
2. Perform clean-machine installation/uninstallation checks for the published platforms and
   record results in the release notes or issue tracker.
3. Do not mark a Windows release as fully verified until native Windows installation,
   uninstallation and runtime smoke tests have passed.
4. Do not mark an RPM release as Fedora/RHEL-family verified until native install, launch,
   upgrade, dependency resolution and removal checks pass on the supported distributions.

## Signing status

All current installers are unsigned unless maintainers add signing secrets and configuration
later. Windows SmartScreen and Linux package/repository signing are not configured in this
repository; do not claim signed builds until signatures are actually produced and verified.
`SHA256SUMS.txt` is generated from the actual expected release artifacts and is not a substitute
for code signing or GPG signing.
