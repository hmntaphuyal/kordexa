# Kordexa Global Configuration Sync — Architecture & Package Spec

## Overview

Kordexa Sync is a **serverless-first, manual-sync-by-default** configuration synchronization
system designed for ISPs, NOC teams, and distributed network engineers without requiring an
organization's own central configuration server.

## Core Design Principles

1. **No mandatory central server** — authorized peers communicate directly and any eligible peer
   holding a complete, verified version can act as a **Temporary Host** when the Owner is offline.
2. **Manual synchronization by default** — publishing (`Publish / Sync Now`) and applying updates
   are explicit user actions; changes are never silently pushed or overwritten.
3. **Personal vs. shared isolation** — `sessions.scope` and `folders.scope` separate `'personal'`
   from `'shared'` records. Sync operations never modify or delete personal sessions.
4. **Explicit deletion tombstones** — missing records never imply deletion. Deletions are recorded
   in `sync_tombstones` and applied only to matching shared records.
5. **No plaintext secrets** — passwords, private keys, tokens, and group signing secrets live only
   in the OS keyring (`CredentialStore`). SQLite stores only references and fingerprints.
6. **Per-TACACS Credential Sync Control** — each `tacacs_credentials` entry has a `sync_enabled`
   flag (default `true`/checked). Entries with `sync_enabled = false` remain usable locally for
   login/autofill, but are strictly excluded in the Rust backend from peer sync, full exports,
   incremental exports, and offline import/export.

## Layer Separation

| Layer | Module |
| --- | --- |
| UI | `src/components/sync/SyncPanel.tsx`, `src/components/sync/TacacsDialog.tsx` |
| Tauri IPC Commands | `src-tauri/src/commands/sync.rs`, `src-tauri/src/commands/tacacs.rs` |
| Core Sync Service | `src-tauri/src/sync/mod.rs` |
| RBAC Authorization | `src-tauri/src/sync/permissions.rs` |
| Portable Package Engine | `src-tauri/src/sync/package.rs` |
| Cryptography | `src-tauri/src/sync/crypto.rs` |
| Peer Transport (replaceable) | `src-tauri/src/sync/transport.rs` |
| Persistence | `src-tauri/src/database/migrations/003_tacacs_and_sync.sql` |

## Portable Package Format (`kordexa-sync-package`, schema v1)

SQLite database files are never copied or shared directly. Packages are versioned JSON envelopes:

- `payload`: `format`, `schemaVersion` (`1`), `groupId`, `groupName`, `versionId`,
  `versionNumber`, `parentVersionId`, `incremental`, `publisherMemberId`, `publisherDeviceId`,
  `keyVersion`, `summary`, `createdAt`, `folders`, `sessions`, `tacacsCredentials` (only
  `syncEnabled: true`, no passwords), `tombstones`, `manifest`.
- `integrityHash`: SHA-256 hex digest of canonical JSON payload.
- `signatureHex`: HMAC-SHA256 signature derived via HKDF-SHA256 (`package-signing:v<key_version>`).

Validation rejects wrong format/schema, wrong group ID, duplicate IDs, non-syncable TACACS entries,
integrity hash mismatches, and invalid signatures.

## Roles & Backend Authorization

Enforced in Rust (`src-tauri/src/sync/permissions.rs`):

- **Owner** — full authority, permanent ownership, publish, approve/revoke, transfer, rotate keys,
  pause/resume and restore versions.
- **Admin** — edit shared, host, download, view audit (plus explicitly delegated permissions).
- **Editor** — edit shared, host, download, view audit (publish only if allowed).
- **Viewer** — download verified published versions only.
- **Temporary Host** — download & redistribute verified published versions; cannot publish,
  approve members, or become Owner.

Removing a group from a device (`delete_group`) is a local **Delete / Leave Group** action, not a
remote group-management operation. It is available to pending, revoked and non-owner members so a
mistyped join request can always be cleaned up. It deletes the local group row and its keyring
secret and converts shared sessions/folders back to personal records without deleting personal
data. The keyring-backed `sync_group_invitation` command lets the UI show or copy the invitation
again without storing the group secret in SQLite.

## One-Code Invitations and Join-Request Delivery

The Sync UI supports both the original manual invitation fields and a compact one-code flow:

- **Invitation code** (`KDX-SYNC-1.<base64url JSON>`): carries group ID, group name, key version,
  key fingerprint, group secret and up to eight Owner receiver endpoints. Parsing validates the
  format, field lengths, endpoint syntax and key fingerprint before any local group is created.
  The code contains the group secret, so it must be shared through a secure channel.
- **Join request code** (`KDX-JOIN-1.<base64url JSON>`): a pending device signs its member/device
  identity and chosen role with HMAC-SHA256 derived from the group secret using the
  domain-separated purpose `join-request:v1`. It contains no group secret.
- **Owner receiver**: Kordexa starts a background TCP JSON-line receiver on the first available
  port in `47120..=47139` and binds all interfaces. The request handler only accepts the
  `joinRequest` peer message (signed request code) before membership; package status/fetch requests
  still require active-member auth tokens. Accepted requests create a `pending` member row in the
  Owner's local SQLite database, appear in the Members tab after Refresh or the periodic reload,
  and are deduplicated by device ID. Revoked devices cannot rejoin with an old code, and tampered or
  outdated-key codes are rejected. The Owner still explicitly approves or rejects each request.
- **Manual fallback**: if the invited device cannot reach the Owner's receiver, it shows the signed
  join request code. The Owner pastes it into **Members → Add Join Request Code**, which applies the
  same validation and creates the same pending member row. No central server is required.
- **Approval and sharing**: only the Owner (or a member explicitly delegated Manage Members) sees
  or can execute approve/reject/revoke and join-request import. Joined devices store invitation
  endpoints as peers; **Sync Now (Download Latest)** authenticates with the device token,
  confirms remote approval, and applies the latest signed published version. The **Shared Data**
  tab lets members with Edit Shared permission mark sessions, folders and sync-enabled TACACS
  entries as shared with the group before publishing.

## Security Model & Known Limitations

- Current build uses offline-cached maintained RustCrypto crates: `getrandom`, `sha2`, `hkdf`,
  `hmac`. Group secrets are stored exclusively in the OS keyring.
- Join-request delivery and manual peer pull use **plaintext TCP** (JSON-line framing, same
  10-second timeout and bounded frames as the core transport) over the local network. Signed
  requests and packages protect integrity/authenticity without exposing the group secret, but an
  on-path observer can see member/device names and metadata. Use the manual join request code or
  offline package transfer instead when the network is untrusted. The UI exposes manual
  **Sync Now (Download Latest)** pulls from saved peers; automatic peer discovery is still not
  wired into the UI.
- **Planned upgrades (when online crates are added):**
  - Replace symmetric HMAC-SHA256 package signing with asymmetric per-device **Ed25519**
    signatures so Temporary Hosts cannot hold a shared signing key.
  - Wrap P2P TCP transport with **TLS 1.3** / Noise encryption in transit.
  - Add optional Internet discovery, NAT traversal, and relay services behind `PeerTransport`.
  - **VPN integration** is intentionally postponed as a future transport module.
