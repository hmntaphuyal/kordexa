# Future RPM Packaging Path (Document-Only)

> **Status: not implemented, not built, not tested and not published in v0.1.0.**
> No RPM artifact is produced by CI or the release workflow. Do not claim RPM support for a
> Kordexa release until a distribution-native package has been built, installed, upgraded and
> removed on a clean RPM-based system.

## Why RPM is deferred

Kordexa v0.1.0 releases are validated for Linux through the Debian `.deb` package. RPM ecosystems
(Fedora, RHEL/Rocky/Alma, openSUSE) have different runtime packages, desktop database practices,
WebKitGTK library naming and signing policies. Shipping an untested RPM would create a false
compatibility claim and add release risk.

## Planned approach

Tauri 2 can emit an RPM bundle from a Linux host with `rpmbuild` available:

```bash
# FUTURE / UNTESTED — do not enable in release automation yet
sudo apt-get install -y rpm
npm run tauri build -- --bundles rpm
```

Before enabling it, a future release should:

1. Add an explicit `bundle.linux.rpm` configuration in `src-tauri/tauri.conf.json` with verified
   `depends`, desktop file, license placement and icon installation.
2. Choose a target baseline (for example Fedora current stable and one Enterprise Linux rebuild)
   and document the required WebKitGTK 4.1 runtime package names.
3. Build on a native runner or distribution container for each supported RPM target.
4. Verify `rpm -qip`, `rpm -qlp`, `rpm -K` (if signed), install, launch, upgrade and erase on clean
   VMs.
5. Add an RPM job only alongside that verification, upload its checksum and document signing
   status honestly. Keep the release workflow free of untested RPM files until these steps pass.

## Current guarantees

- `.github/workflows/build-linux.yml` builds only `--bundles deb`.
- `.github/workflows/release.yml` publishes only `Kordexa_*.deb`, `Kordexa-Setup-x64.exe` and
  `SHA256SUMS.txt`.
- `src-tauri/tauri.conf.json` lists only `deb` and `nsis` targets.
- `docs/LINUX_BUILD.md` and `README.md` state clearly that RPM is not published.
