# Kordexa User Guide

## Saved Sessions & Telnet

1. Click **New session** (`+`) in the Session Manager or header to save a Telnet device.
2. Click a session to open its tab and connect automatically — no confirmation dialog is shown.
   The terminal banner shows the session, target, protocol and live connection status.
3. Use **Reconnect** in the terminal toolbar (or **Session → Reconnect** / `Shift+C` when
   disconnected) to reconnect immediately without a dialog.
4. If a device times out or drops an idle session, the tab turns gray and its status changes to
   **Disconnected**. Select the tab and press **Enter** (or click **Reconnect**) to open a new
   connection in that same tab.
5. Right-click a terminal tab for **Close selected tab**, **Close all disconnected tabs** and
   **Close all tabs**.
6. Click **Disconnect** or close the tab to close the socket and clean up resources immediately.


## Data Management, Backups & Reset

Open **Settings** (`Ctrl/Cmd+,`) and scroll to **Data Management** to inspect Kordexa storage:

- **Application data directory** and **SQLite database path** are resolved from Tauri's
  application-data APIs (for example `~/.local/share/org.kordexa.desktop/` on Linux,
  `%APPDATA%\org.kordexa.desktop\` on Windows, or
  `~/Library/Application Support/org.kordexa.desktop/` on macOS).
- The panel shows the **database file size** (plus WAL size when present), **total saved
  sessions**, **total folders**, **saved TACACS credential entries**, the **last successful
  backup** and **current database status**.
- **Open Data Folder** opens the app-data directory in the system file manager. **Copy Database
  Path** copies the SQLite path to the clipboard (if clipboard access is unavailable, select the
  displayed path manually).

### Cleanup operations

Every cleanup action asks for confirmation and runs inside a Rust/SQLite transaction with
duplicate-submission protection:

- **Delete All Sessions** removes every saved session and closes/disconnects affected terminal
  tabs. Folders, settings, TACACS entries and sync data are preserved. Saved passwords are
  removed from the OS credential manager only when no remaining session or TACACS entry still
  references them; shared sessions receive sync deletion markers when permitted.
- **Delete Empty Folders** removes only folders with no sessions and no child folders, innermost
  first. Non-empty folders, sessions, credentials, sync data and settings are kept.
- **Delete All Folders** deletes every folder while moving all saved sessions to **Unfiled**;
  sessions are never deleted or duplicated. Credentials, TACACS entries, sync data and settings
  are preserved.
- **Clear All Sessions and Folders** removes both while preserving settings, TACACS entries and
  sync metadata; it cleans unreferenced session credentials and records shared deletion markers
  where permitted. Affected tabs are closed and disconnected.

### Backup and restore

- **Export Backup** opens a native save dialog suggesting a timestamped
  `Kordexa-Backup-YYYYMMDD-HHMMSS.db` filename. Kordexa uses the SQLite online backup API so
  active WAL content is included consistently, refuses to silently overwrite an existing file,
  verifies integrity and schema compatibility, and reports the saved path and size.
- **Restore Backup** opens a native file picker and requires explicit confirmation. Kordexa
  validates the selected file (SQLite integrity, Kordexa tables/columns, complete known migration
  history, no broken references, and rejects backups from newer versions), blocks overlapping
  data operations, closes active terminal connections, creates and validates a pre-restore safety
  backup in the app-data `backups/` folder, then restores and reinitializes views. If restore
  fails, it attempts automatic rollback from the safety backup. Restoring an older compatible
  schema upgrades it safely; it never downgrades or corrupts the current schema.
- Backups may contain sensitive configuration, session/folder/TACACS metadata, sync
  configuration and credential references, so store them securely. They never contain passwords
  or secrets. Secrets remain in the OS credential manager and are not changed by backups or
  restore; sessions moved from another device may need their passwords entered again.

### Reset Application Data

**Settings → Danger Zone → Reset Application Data** permanently removes Kordexa-owned data on
this device. The first confirmation lists exactly what is deleted versus retained and requires
typing `DELETE`; a second explicit confirmation is required before execution.

- **Deleted:** saved sessions and folders, TACACS entries and Kordexa-owned secrets, sync groups,
  members, peers, versions, tombstones, audit events and local sync state, settings/preferences,
  SQLite WAL contents (checkpointed and compacted), app-owned backups under the app-data
  directory, Kordexa webview cache/local storage, and Kordexa credential-manager entries
  identified by service ownership.
- **Kept:** the SQLite database file and schema (reinitialized with defaults), Kordexa
  installation/version, unrelated OS credential-manager entries, and backups you exported
  outside the app-data directory.
- Active terminal connections are closed and concurrent database maintenance is rejected. The
  result dialog reports counts, database reinitialization, webview cleanup and credential
  cleanup status. If Kordexa cannot safely enumerate or delete every owned credential entry, it
  says so and asks you to remove remaining entries for Kordexa manually rather than claiming
  success. Click **Reload Kordexa** to start from a fresh database with default settings.

## Display Scale, Theme & Keyboard Shortcuts

- Open **Settings** (`Ctrl/Cmd+,`) to switch between System, Dark and Light themes, adjust the
  terminal font size (11–20px) and change the interface display scale (75–175%). Zoom is applied
  immediately, saved, and terminals are refitted automatically.
- **View → Zoom In / Zoom Out / Reset Zoom** (or `Ctrl/Cmd+Shift+=`, `Ctrl/Cmd+Shift+-`,
  `Ctrl/Cmd+Shift+0`) scale the entire interface.
- `Ctrl/Cmd++` / `Ctrl/Cmd+-` / `Ctrl/Cmd+0` adjust the terminal font size only.
- `Ctrl/Cmd+F` opens the find overlay for the active terminal; `Escape` closes it.
- `Ctrl/Cmd+B` toggles the sidebar, `Ctrl/Cmd+J` toggles the bottom notes panel, `Ctrl/Cmd+N` opens
  New Session, `Ctrl/Cmd+Shift+O` opens Quick Connect and `Ctrl/Cmd+W` closes the active tab.
- `Ctrl/Cmd+Tab` / `Ctrl/Cmd+Shift+Tab` switch tabs.

## Telnet Security & Troubleshooting

Telnet is unencrypted: Kordexa connects directly when you open a session, submit Quick Connect
or click **Reconnect**, and keeps a warning visible in the status bar and terminal notice instead
of blocking each connection behind a dialog. If a connection fails, the message distinguishes
refused connections, timeouts, unknown hosts, permission errors and missing local routes. Verify
the host/port, local network or VPN route, and that the device's Telnet service is listening.
Closing a tab or clicking Disconnect immediately cancels the socket and releases resources.

## Temporary Telnet Connection

Click the **lightning-bolt icon** in the Session Manager header to connect to a host without
creating or modifying any saved session or folder. After submitting the temporary connection form,
its tab opens and connects automatically without a confirmation dialog. Temporary passwords stay
in memory only and are discarded when the tab closes.

## TACACS & Saved Credentials (Per-Entry Sync Control)

Click the **Key icon** in the top header to manage reusable TACACS credential entries:

- Passwords and send strings are stored exclusively in the OS keyring.
- **Sync** is checked by default when creating a new entry.
- Uncheck **Sync** to keep an entry local-only (it continues working normally with the
  **Login / Autofill** button when a Telnet tab is connected, but is excluded from all sync and
  export packages).

### Import TACACS buttons

Right-click the TACACS button bar at the bottom (or open **Tools → Import TACACS…**) and choose
**Import TACACS** or **Add TACACS**. The import dialog accepts a TACACS button-bar text file,
drag-and-drop, or pasted contents. Files may contain section headers such as `Z:"Default"=00000014`,
`Z:"Login Detail"` and `Z:"Other"`, followed by entries that use literal `\n` escapes:

```text
 SEND,<username>\n<password>\n,ROUTER-LOGIN,,,0,0,
```

Preview lists each button's label, button bar and colour without ever displaying the send string.
Importing stores send strings only in the OS keyring. Labels that already exist on this computer
are skipped and reported as warnings rather than failing the import.

### About

Click the **info icon** beside the version in the bottom status bar to open the About dialog.

## Global Configuration Sync

Click the **Sync icon** in the top header to:

- Create a Sync Group (you become its permanent Owner) or submit a join request.
- Manage members, roles, temporary hosting, pause/resume, and key rotation.
- Explicitly **Publish / Sync Now** to create immutable signed versions.
- Export full/incremental portable JSON packages or validate/preview/apply offline imports.
- Restore older versions as new official versions without erasing history.
- View peer endpoints and the group audit log.
