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
