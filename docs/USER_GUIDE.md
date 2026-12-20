# Kordexa User Guide

## Saved Sessions & Telnet

1. Click **New session** (`+`) in the Session Manager or header to save a Telnet device.
2. Click a session to open its tab. Kordexa immediately opens the unencrypted Telnet confirmation
   dialog for it; click **Connect over Telnet** to connect.
3. Click **Disconnect** or close the tab to close the socket and clean up resources immediately.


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

Telnet is unencrypted; Kordexa always asks for confirmation before connecting. If a connection
fails, the message distinguishes refused connections, timeouts, unknown hosts, permission errors
and missing local routes. Verify the host/port, local network or VPN route, and that the device's
Telnet service is listening. Closing a tab or clicking Disconnect immediately cancels the socket
and releases resources.

## Temporary Telnet Connection

Click the **lightning-bolt icon** in the Session Manager header to connect to a host without
creating or modifying any saved session or folder. After submitting the temporary connection form,
its tab opens and the unencrypted Telnet confirmation dialog appears automatically. Temporary
passwords stay in memory only and are discarded when the tab closes.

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
