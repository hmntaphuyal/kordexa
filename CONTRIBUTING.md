# Contributing to Kordexa

Thank you for your interest in improving Kordexa. Contributions are welcome through GitHub issues
and pull requests.

## Ways to contribute

- Report bugs using the bug report issue template.
- Suggest features or network-engineering workflow improvements using the feature request
  template.
- Improve documentation, tests or code via a pull request.
- Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Development workflow

1. Fork the repository and create a topic branch from `main`.
2. Follow [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) to install prerequisites.
3. Make focused changes that follow the existing architecture and conventions.
4. Run all checks before opening a pull request:
   ```bash
   ./scripts/verify.sh
   ```
   Or individually:
   ```bash
   node scripts/check-versions.mjs
   npm run lint
   npm run typecheck
   npm run build
   cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --manifest-path src-tauri/Cargo.toml
   ```
5. Describe what changed, why, and how you tested it (including platform, display server and any
   installer checks). Clearly distinguish built / installed / runtime-tested / not tested.

## Guidelines

- Keep the application lightweight: avoid unnecessary dependencies and prefer Rust for networking
  and persistence.
- Use TypeScript strict mode and avoid `any`; keep `npm run lint` clean (warnings fail lint).
- Never store passwords or send strings in plaintext, log secrets, or commit credentials,
  private addresses, local machine paths or customer data.
- Do not modify or replace the supplied brand SVGs with generated placeholders.
- Keep changes cross-platform; isolate platform-specific code behind Rust abstractions or
  conditional compilation. Do not introduce Linux-only assumptions on shared paths.
- Add tests for business logic and bug fixes; avoid `unsafe` Rust and production `unwrap()`/`expect()`.
- Schema changes must be new numbered migrations; never edit an already-applied migration.
- Do not claim a feature or package is complete/tested unless that is true.
- Do not commit build output (`dist/`, `target/`, `artifacts/`), local databases/logs, or secrets.
- Respect the [Code of Conduct](CODE_OF_CONDUCT.md).

## Versioning and releases

Versions are kept in sync across `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`,
`src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`, and verified by
`node scripts/check-versions.mjs`. Release tags must match the project version; see
[docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md). Maintainers handle tagging and publishing.

## Security issues

Do not open public issues for security vulnerabilities. Follow [SECURITY.md](SECURITY.md).

## Licence

By contributing, you agree that your contributions are licensed under the Apache License 2.0,
as described in [LICENSE](LICENSE).
