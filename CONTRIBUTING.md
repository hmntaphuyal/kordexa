# Contributing to Kordexa

Thank you for your interest in improving Kordexa. Contributions are welcome through GitHub issues
and pull requests.

## Ways to contribute

- Report bugs using the bug report issue template.
- Suggest features or network-engineering workflow improvements using the feature request
  template.
- Improve documentation, tests or code via a pull request.

## Development workflow

1. Fork the repository and create a topic branch from `main`.
2. Follow [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) to install prerequisites.
3. Make focused changes that follow the existing architecture and conventions.
4. Run all checks before opening a pull request:
   ```bash
   npm run typecheck
   npm run build
   cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --manifest-path src-tauri/Cargo.toml
   ```
5. Describe what changed, why, and how you tested it (including platform and display server).

## Guidelines

- Keep the application lightweight: avoid unnecessary dependencies and prefer Rust for networking
  and backend work.
- Use TypeScript strict mode and avoid `any`.
- Never store passwords in plaintext, log secrets or commit credentials.
- Do not modify or replace the supplied brand SVGs with generated placeholders.
- Keep changes cross-platform; isolate platform-specific code behind abstractions.
- Add tests for business logic and bug fixes.
- Do not claim a feature is complete unless it is implemented and tested.
- Respect the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security issues

Do not open public issues for security vulnerabilities. Follow [SECURITY.md](SECURITY.md).

## Licence

By contributing, you agree that your contributions are licensed under the Apache License 2.0.
