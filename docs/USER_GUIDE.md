# Kordexa User Guide

## Saved Sessions & Telnet

1. Click **New session** (`+`) in the Session Manager or header to save a Telnet device.
2. Double-click a session to open a tab.
3. Click **Connect** — Kordexa always displays an unencrypted Telnet warning before opening the
   socket.
4. Click **Disconnect** or close the tab to close the socket and clean up resources immediately.

## Temporary Telnet Connection

Click the **lightning-bolt icon** in the Session Manager header to connect to a host without
creating or modifying any saved session or folder. Temporary passwords stay in memory only and are
discarded when the tab closes.

## Importing from SecureCRT

Click the **Upload icon** in the Session Manager header, select your SecureCRT XML export, review
the preview (sessions, folders, unsupported protocols, conflicts, and omitted credentials), choose
conflict handling, and confirm. Passwords are never imported — add them via the OS keyring.

## TACACS & Saved Credentials (Per-Entry Sync Control)

Click the **Key icon** in the top header to manage reusable TACACS credential entries:

- Passwords are stored exclusively in the OS keyring.
- **Sync** is checked by default when creating a new entry.
- Uncheck **Sync** to keep an entry local-only (it continues working normally with the
  **Login / Autofill** button when a Telnet tab is connected, but is excluded from all sync and
  export packages).

## Global Configuration Sync

Click the **Sync icon** in the top header to:

- Create a Sync Group (you become its permanent Owner) or submit a join request.
- Manage members, roles, temporary hosting, pause/resume, and key rotation.
- Explicitly **Publish / Sync Now** to create immutable signed versions.
- Export full/incremental portable JSON packages or validate/preview/apply offline imports.
- Restore older versions as new official versions without erasing history.
- View peer endpoints and the group audit log.
