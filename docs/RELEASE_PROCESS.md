# Release Process

Kordexa uses [Semantic Versioning](https://semver.org/) and
[Keep a Changelog](https://keepachangelog.com/1.1.0/) conventions.

## Version sources

The release version must match in every location below. `scripts/check-versions.mjs` enforces
this automatically:

- `package.json` (`version`)
- `package-lock.json` root package (`packages[""].version`)
- `src-tauri/Cargo.toml` (`[package].version`)
- `src-tauri/Cargo.lock` (`kordexa` package entry)
- `src-tauri/tauri.conf.json` (`version`)
- Release tag: `v<major>.<minor>.<patch>` (for example `v0.1.0`)

The current release version is **0.1.0**.

## Pre-release checklist

1. Update the version in all five files above (or keep them in sync at the chosen version).
2. Update [`CHANGELOG.md`](../CHANGELOG.md) and add `docs/release-notes/v<version>.md` when the
   default generated notes are not enough.
3. Run `./scripts/verify.sh` and confirm lint, typecheck, frontend build, `cargo fmt`, clippy and
   Rust tests pass.
4. Build and test the Linux `.deb` with `./scripts/build-linux.sh`; inspect with `dpkg-deb -I/-c`
   and verify install/uninstall in an isolated or clean environment.
5. Confirm Windows CI/release workflow configuration is unchanged or perform native Windows
   install/uninstall/runtime checks on a Windows runner or VM. A Linux-to-Windows cross-build can
   validate NSIS packaging output but does not replace Windows runtime testing. State clearly what
   was built, installed, tested and not tested.
6. Run dependency checks: `npm audit --omit=dev --audit-level=high` and
   `cargo audit --file src-tauri/Cargo.lock`. Review [SECURITY_REVIEW.md](SECURITY_REVIEW.md) and
   [DEPENDENCY_LICENSE_REVIEW.md](DEPENDENCY_LICENSE_REVIEW.md).
7. Confirm no build output, databases, credentials, logs, machine paths or competitor names are
   tracked (`git status --short`, `git ls-files`).

## Tagged release automation

`.github/workflows/release.yml` triggers on tags matching `v*` and:

1. Verifies the tag matches the project version with `node scripts/check-versions.mjs --tag`.
2. Calls `.github/workflows/build-linux.yml` to build the Debian package on `ubuntu-24.04`.
3. Calls `.github/workflows/build-windows.yml` to build the NSIS installer on `windows-latest`.
4. Downloads both artifacts, stages `Kordexa_0.1.0_amd64.deb` and `Kordexa-Setup-x64.exe`, writes
   `SHA256SUMS.txt` with SHA-256 digests and publishes a GitHub Release with the notes and files.

No RPM artifact is published. The release workflow requires repository write permission only in
the publish job; build jobs run with read-only contents permission.

## After publishing

1. Download the release assets and verify `sha256sum -c SHA256SUMS.txt`.
2. Perform clean-machine installation/uninstallation checks for the published platforms and
   record results in the release notes or issue tracker.
3. Do not mark a Windows release as fully verified until native Windows installation,
   uninstallation and runtime smoke tests have passed.

## Signing status

v0.1.0 installers are unsigned unless maintainers add signing secrets and configuration later.
Windows SmartScreen and Linux repository signing are not configured in this repository; do not
claim signed builds until signatures are actually produced and verified.
