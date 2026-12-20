## Summary

Describe the change and the problem it solves.

## Verification

- [ ] `npm run lint`
- [ ] `npm run typecheck`
- [ ] `npm run build`
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml`
- [ ] Version fields remain consistent (`node scripts/check-versions.mjs`)

Platform tested:

- OS / version:
- Display server / WebView:
- Installer or development build:

## Screenshots or logs

Include only non-sensitive material. Remove passwords, tokens, customer names, device credentials
and confidential addresses.

## Checklist

- [ ] No credentials, secrets, local paths, build output or logs are included.
- [ ] Documentation and tests are updated where needed.
- [ ] I have read [CONTRIBUTING.md](../CONTRIBUTING.md) and agree to the
      [Code of Conduct](../CODE_OF_CONDUCT.md).
