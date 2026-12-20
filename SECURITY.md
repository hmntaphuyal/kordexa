# Security Policy

Kordexa is a network terminal application that may be used against production infrastructure.
We take security reports seriously.

## Supported versions

Kordexa is in pre-1.0 development. Security fixes are applied to the `main` branch and the latest
published preview build; older development snapshots are not supported.

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities or include secrets in issues,
logs or screenshots. Use GitHub's private vulnerability reporting for the repository
(`Security` → `Report a vulnerability`).

Please include:

- A clear description of the issue and its impact.
- Steps to reproduce or a proof of concept (without real credentials or confidential data).
- Affected version/commit and platform.

We will acknowledge reports as promptly as possible and coordinate disclosure with the reporter.

## Security practices

- Saved credentials and imported TACACS send strings are never written to SQLite in plaintext.
  Secure OS credential storage is used where available; if unavailable, Kordexa must not silently
  store secrets insecurely.
- Passwords and other secrets are never logged, shown in import previews or included in error
  messages.
- Tauri capabilities are restrictive; arbitrary shell execution, filesystem access and HTTP
  permissions are not exposed to the frontend.
- Frontend-to-backend commands validate all inputs and use typed Rust structs.
- No hardcoded credentials, secrets or network addresses are committed to the repository.
- Dependencies are kept minimal and reviewed.

## Telnet security warning

**Telnet transmits credentials and terminal data in plaintext.** Kordexa does not encrypt Telnet
sessions and does not claim that Telnet is secure. Saved sessions, Quick Connect and Reconnect
start directly without a blocking dialog, while a warning remains visible in the status bar and
terminal notice. Users should only connect to devices where they understand and accept this risk,
and should prefer encrypted protocols (planned for a future release) when available.
