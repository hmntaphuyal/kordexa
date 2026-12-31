# Kordexa User Guide

## Download and Install

The latest published release is **v0.4.0**. Use the version-independent
[latest release page](https://github.com/hmntaphuyal/kordexa/releases/latest) to find the newest
published release, and download assets only from the official GitHub Release.

| Platform | Download | Install / notes |
| --- | --- | --- |
| Linux x64 — Debian/Ubuntu | [`Kordexa_0.4.0_amd64.deb`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.0/Kordexa_0.4.0_amd64.deb) | `sudo apt install ./Kordexa_0.4.0_amd64.deb`; pairs with `Kordexa_0.4.0_amd64.deb.sig` for the updater |
| Linux x64 — Fedora/RHEL-family | [`Kordexa-0.4.0-1.x86_64.rpm`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.0/Kordexa-0.4.0-1.x86_64.rpm) | `sudo dnf install ./Kordexa-0.4.0-1.x86_64.rpm` (Fedora releases with `webkit2gtk4.1` or EL10-family with EPEL 10). Built and metadata/payload-validated, but not yet runtime-tested on Fedora/RHEL-family; pairs with `.rpm.sig` |
| Windows x64 | [`Kordexa-Setup-x64.exe`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.0/Kordexa-Setup-x64.exe) | Run the per-user NSIS installer; no administrator rights required. WebView2 bootstrapper downloads if WebView2 is missing; pairs with `.exe.sig` |
| Updater manifest | [`update-manifest.json`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.0/update-manifest.json) | Static HTTPS manifest with per-platform installer URLs and updater signatures |
| Checksums | [`SHA256SUMS.txt`](https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.0/SHA256SUMS.txt) | Verify installers, `.sig` files and manifest before installing |
| All releases | [Latest GitHub Release](https://github.com/hmntaphuyal/kordexa/releases/latest) | Version-independent release page |

### Verify downloads and signing status

Tagged releases include **signed updater signatures** (`.sig`) and `update-manifest.json` for the
in-app updater. Kordexa embeds only the matching public key and verifies both the exact package
bytes and announced version before installing an update. OS-level code signing is still not
configured: there is no Windows Authenticode, GPG package signature or Linux repository signing,
so SmartScreen or package tools may still warn that the publisher is unknown. Ordinary
local/CI builds without signing secrets are unsigned and have no `.sig` files.

On Linux, download the installers, `.sig` files, `update-manifest.json` and `SHA256SUMS.txt` into
one directory and run:

```bash
sha256sum -c SHA256SUMS.txt
```

To verify only the file you downloaded, use `sha256sum -c --ignore-missing SHA256SUMS.txt`. On
Windows PowerShell, compare:

```powershell
(Get-FileHash .\Kordexa-Setup-x64.exe -Algorithm SHA256).Hash.ToLower()
```

with the matching line in `SHA256SUMS.txt`. A SHA-256 checksum verifies file integrity and that
the bytes match the published checksum file; it is **not** a digital signature and does not prove
who built or signed the artifact. The `.sig` files are Tauri updater minisign signatures
verified by the updater; they are not OS code-signing certificates.

On Debian/Ubuntu, uninstall with `sudo apt remove kordexa` (or `sudo apt purge kordexa`). On
Fedora/RHEL-family systems, uninstall with `sudo dnf remove kordexa`. Application data in the
platform app-data directory is intentionally left behind on uninstall; use **Settings → Danger
Zone → Reset Application Data** before uninstalling to clear Kordexa-owned data and credentials.
See [RPM_PACKAGING.md](RPM_PACKAGING.md) and [LINUX_BUILD.md](LINUX_BUILD.md) for packaging and
verification details.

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

## Display Scale, Theme, Terminal Fonts & Keyboard Shortcuts

- Open **Settings** (`Ctrl/Cmd+,`) to choose **System**, **Kordexa Dark**, **Kordexa Light**,
  **Classic Terminal** or **High Contrast**. Theme changes apply live to the application and every
  open terminal without reconnecting; legacy `dark`/`light` settings migrate automatically.
- Adjust terminal font family (System Monospace, JetBrains Mono, Fira Code, Cascadia Mono, DejaVu
  Sans Mono, Liberation Mono), size (11–20 px), weight (300–700), line height (0.9–2.0) and
  ligatures with a live preview and **Reset**. Kordexa does not bundle fonts; unavailable families
  fall back through CSS font stacks (availability is a best-effort heuristic). Because xterm.js
  uses fixed character cells, ligatures are limited and never change remote bytes.
- Enable or disable **Semantic highlighting** to visually decorate network interfaces, MAC/IP
  addresses, speeds, protocols, state words and warnings/errors in the visible viewport. This is
  display-only and does not alter bytes, ANSI output, copying or terminal input.
- Change interface display scale (75–175%). Zoom is applied immediately, saved, and terminals are
  refitted automatically with aligned cursor/cell metrics across tabs.
- **Settings → Updates** shows the current version, latest version, last-checked and
  release-published timestamps, an **automatic update check** toggle (at most once every 24 hours),
  **Check for Updates**, conditional **Update Now** / **Later** actions, release notes, download
  progress and errors. **Update Now** asks for confirmation, warns when active terminal sessions
  will be disconnected, verifies the signed package, installs and restarts. Dismissing with
  **Later** suppresses repeat notices for that version. Update checks and installs never fake
  success and refuse unsigned or non-newer releases.
- **View → Zoom In / Zoom Out / Reset Zoom** (or `Ctrl/Cmd+Shift+=`, `Ctrl/Cmd+Shift+-`,
  `Ctrl/Cmd+Shift+0`) scale the entire interface.
- `Ctrl/Cmd++` / `Ctrl/Cmd+-` / `Ctrl/Cmd+0` adjust the terminal font size only.
- `Ctrl/Cmd+F` opens the find overlay for the active terminal; `Escape` closes it. The overlay
  also shows the bounded native captured-output match count from Rust.
- `Ctrl/Cmd+B` toggles the sidebar, `Ctrl/Cmd+J` toggles the bottom notes panel, `Ctrl/Cmd+N` opens
  New Session, `Ctrl/Cmd+Shift+O` opens Quick Connect and `Ctrl/Cmd+W` closes the active tab.
- `Ctrl/Cmd+Tab` / `Ctrl/Cmd+Shift+Tab` switch tabs.
- Selecting terminal text copies it to the OS clipboard automatically. Right-click a connected
  terminal or press `Ctrl+Shift+V` / `Shift+Insert` to paste the current system clipboard; text
  copied from the Notes panel or another application pastes through the same path.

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
- Send String escapes such as `\n` are transmitted as separate input steps: `admin\nadmin`
  sends `admin`, presses **Enter**, then sends `admin`.
- Opening **Edit TACACS** loads the stored Send String from the OS keyring so imported and saved
  values can be viewed and edited. Leave it blank to keep the existing secret.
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

Send strings with double-escaped newlines (for example `enable\\n<password>\\n` copied from
some button-bar files) are accepted and normalized to the canonical `enable\n<password>\n`
form, so both forms play back as separate Enter keypresses.

Preview lists each button's label, button bar and colour without ever displaying the send string.
Importing stores send strings only in the OS keyring; lists, previews, exports and logs remain
secret-free. Labels that already exist on this computer are skipped and reported as warnings
rather than failing the import.

### About

Click the **info icon** beside the version in the bottom status bar to open the About dialog.

## Global Configuration Sync

Click the **Sync icon** in the top header to:

- Create a Sync Group (you become its permanent Owner) or submit a join request.
- Copy the Group Name, Group ID, Group Secret or Key Fingerprint with the per-field **Copy**
  buttons. **Show Invitation / Copy Secret** retrieves the keyring-backed invitation again after
  the initial dialog is dismissed.
- Share the **One-Code Invitation** (`KDX-SYNC-1.…`) and have the invited device paste it under
  **Connect with Invitation Code** with their name and device name. The code carries the Group ID,
  name, secret, key version, fingerprint and any reachable Owner PC addresses, so nobody has to
  enter those fields separately. It contains the group secret and must be shared securely.
- Invited devices can still use the manual fields (Group ID, Group name, Group secret, name and
  device name). Both join methods create a pending join request and attempt to deliver it
  automatically to the Owner PC's join-request receiver (TCP port 47120–47139).
- If automatic delivery is blocked (for example by a firewall or a different network), the invited
  device sees a **Backup Join Request Code** (`KDX-JOIN-1.…`). Send that code to the Owner, who
  pastes it under **Members → Add Join Request Code** to make the pending device appear for
  approval.
- Use the **Refresh** button (or **Refresh pending** in Members) to reload groups, members,
  pending invitations, versions, peers, audit events and receiver status. The Members and Overview
  tabs also poll periodically so an arriving join request appears without restarting Kordexa.
- Manage members, roles, temporary hosting, pause/resume, and key rotation. Pending devices appear
  in the Members tab with **Approve** / **Reject** actions only on the Owner device (or for a
  member explicitly delegated Manage Members permission).
- Open **Shared Data** to mark local sessions, folders and sync-enabled TACACS entries as shared
  with the active group (roles with Edit Shared permission only), then explicitly
  **Publish / Sync Now** to create immutable signed versions.
- On a joined device, click **Overview → Sync Now (Download Latest)** after the Owner approves the
  device and publishes a version. This confirms approval, downloads the latest verified published
  version from saved peers (Owner endpoints from the invitation code or added under Peers), and
  applies shared records while leaving personal records untouched.
- Export full/incremental portable JSON packages or validate/preview/apply offline imports.
- Restore older versions as new official versions without erasing history.
- Remove an unwanted or mistyped group with **Delete / Leave Group**. This is a local removal
  action available even for pending or non-owner join requests: the group and its keyring secret
  are removed from this device, and shared records become personal records; personal sessions are
  never deleted.
- View peer endpoints and the group audit log.
