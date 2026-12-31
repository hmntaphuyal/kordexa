import { invoke, isTauri } from '@tauri-apps/api/core';

import type { AppInfo } from '../types/app';
import type {
  BackupResult,
  BulkOperationResult,
  DataManagementOverview,
  ResetApplicationDataInput,
  ResetResult,
  RestoreBackupInput,
  RestoreResult,
} from '../types/dataManagement';
import type {
  FolderDeleteResult,
  FolderDraft,
  SavedSession,
  SessionDraft,
  SessionFolder,
} from '../types/session';
import type { Theme } from '../types/theme';
import type { UpdaterSnapshot } from '../types/updater';
import type {
  CreateGroupResult,
  GroupInvitation,
  ImportDiffPreview,
  JoinGroupResult,
  SyncAuditEvent,
  SyncGroup,
  SyncMember,
  SyncPeerRecord,
  SyncPullResult,
  SyncReceiverInfo,
  SyncVersionSummary,
  TacacsCredential,
  TacacsCredentialInput,
  TacacsImportPreview,
  TacacsImportResult,
} from '../types/sync';

const FALLBACK_APP_INFO: AppInfo = {
  name: 'Kordexa',
  version: import.meta.env.VITE_APP_VERSION,
  tagline: 'Connect. Control. Command.',
};

export interface AppSettings {
  theme: Theme | null;
  terminalFontSize: number | null;
  uiScale: number | null;
  terminalFontFamily: string | null;
  terminalFontWeight: number | null;
  terminalLineHeight: number | null;
  terminalLigatures: boolean | null;
  semanticHighlighting: boolean | null;
  automaticUpdateChecks: boolean | null;
}

export interface AppSettingsPatch {
  theme?: Theme;
  terminalFontSize?: number;
  uiScale?: number;
  terminalFontFamily?: string;
  terminalFontWeight?: number;
  terminalLineHeight?: number;
  terminalLigatures?: boolean;
  semanticHighlighting?: boolean;
  automaticUpdateChecks?: boolean;
}

interface SessionPayload {
  name: string;
  host: string;
  port: number;
  folderId: string | null;
  protocol?: string;
  username?: string | null;
  password?: string;
  clearCredential?: boolean;
  terminalType?: string;
  timeoutSeconds?: number;
}

/** Converts typed backend/command errors into safe user-facing text. */
export function getErrorMessage(error: unknown): string {
  if (typeof error === 'string' && error.trim()) {
    return error;
  }
  if (error && typeof error === 'object' && 'message' in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === 'string' && message.trim()) {
      return message;
    }
  }
  if (error instanceof Error && error.message.trim()) {
    return error.message;
  }
  return 'An unexpected error occurred.';
}

function requireDesktopBackend(): void {
  if (!isTauri()) {
    throw new Error(
      'Persistent session storage is only available in the Kordexa desktop application.',
    );
  }
}

function toSessionPayload(draft: SessionDraft): SessionPayload {
  const payload: SessionPayload = {
    name: draft.name,
    host: draft.host,
    port: draft.port,
    folderId: draft.folderId,
    protocol: draft.protocol,
    username: draft.username,
    terminalType: draft.terminalType,
    timeoutSeconds: draft.timeoutSeconds,
  };
  if (draft.password && draft.password.length > 0) {
    payload.password = draft.password;
  }
  if (draft.clearCredential) {
    payload.clearCredential = true;
  }
  return payload;
}

export async function clipboardReadText(): Promise<string> {
  if (!isTauri()) {
    return navigator.clipboard?.readText ? await navigator.clipboard.readText() : '';
  }
  return invoke<string>('clipboard_read_text');
}

export async function clipboardWriteText(text: string): Promise<void> {
  if (!text) {
    return;
  }
  if (!isTauri()) {
    await navigator.clipboard?.writeText?.(text);
    return;
  }
  await invoke('clipboard_write_text', { text });
}

export interface XmlImportReport {
  importedSessions: number;
  skippedSessions: number;
  createdFolders: number;
  reusedFolders: number;
  warnings: string[];
}

export async function importSessionsXml(xml: string): Promise<XmlImportReport> {
  requireDesktopBackend();
  return invoke<XmlImportReport>('import_sessions_xml', { xml });
}

export interface DetectedInput {
  kind: string;
  label: string;
  color: string;
  hint: string | null;
  normalized: string | null;
}

export async function detectInputType(text: string): Promise<DetectedInput | null> {
  if (!text.trim() || !isTauri()) {
    return null;
  }
  try {
    return await invoke<DetectedInput | null>('detect_input_type_cmd', { text });
  } catch {
    return null;
  }
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri()) {
    return FALLBACK_APP_INFO;
  }

  try {
    return await invoke<AppInfo>('app_info');
  } catch (error) {
    console.warn('Unable to read application metadata from the backend.', getErrorMessage(error));
    return FALLBACK_APP_INFO;
  }
}

const EMPTY_APP_SETTINGS: AppSettings = {
  theme: null,
  terminalFontSize: null,
  uiScale: null,
  terminalFontFamily: null,
  terminalFontWeight: null,
  terminalLineHeight: null,
  terminalLigatures: null,
  semanticHighlighting: null,
  automaticUpdateChecks: null,
};

export async function getAppSettings(): Promise<AppSettings> {
  if (!isTauri()) {
    return { ...EMPTY_APP_SETTINGS };
  }
  try {
    return await invoke<AppSettings>('get_app_settings');
  } catch (error) {
    console.warn('Unable to load application settings from SQLite.', getErrorMessage(error));
    return { ...EMPTY_APP_SETTINGS };
  }
}

export async function updateAppSettings(patch: AppSettingsPatch): Promise<void> {
  if (!isTauri()) {
    return;
  }
  try {
    await invoke('update_app_settings', { patch });
  } catch (error) {
    console.warn('Unable to save application settings to SQLite.', getErrorMessage(error));
  }
}

export async function listSessions(): Promise<SavedSession[]> {
  requireDesktopBackend();
  return invoke<SavedSession[]>('list_sessions');
}

export async function createSession(draft: SessionDraft): Promise<SavedSession> {
  requireDesktopBackend();
  return invoke<SavedSession>('create_session', { input: toSessionPayload(draft) });
}

export async function updateSession(
  sessionId: string,
  draft: SessionDraft,
): Promise<SavedSession> {
  requireDesktopBackend();
  return invoke<SavedSession>('update_session', {
    id: sessionId,
    input: toSessionPayload(draft),
  });
}

export async function deleteSession(sessionId: string): Promise<void> {
  requireDesktopBackend();
  await invoke('delete_session', { id: sessionId });
}

export async function moveSession(
  sessionId: string,
  folderId: string | null,
): Promise<SavedSession> {
  requireDesktopBackend();
  return invoke<SavedSession>('move_session', { id: sessionId, folderId });
}

export async function listFolders(): Promise<SessionFolder[]> {
  requireDesktopBackend();
  return invoke<SessionFolder[]>('list_folders');
}

export async function createFolder(draft: FolderDraft): Promise<SessionFolder> {
  requireDesktopBackend();
  return invoke<SessionFolder>('create_folder', { input: draft });
}

export async function updateFolder(
  folderId: string,
  draft: FolderDraft,
): Promise<SessionFolder> {
  requireDesktopBackend();
  return invoke<SessionFolder>('update_folder', {
    id: folderId,
    input: draft,
  });
}

export async function deleteFolder(folderId: string): Promise<FolderDeleteResult> {
  requireDesktopBackend();
  return invoke<FolderDeleteResult>('delete_folder', { folderId });
}


export type TelnetConnectTarget =
  | { kind: 'session'; sessionId: string }
  | {
      kind: 'temporary';
      host: string;
      port: number;
      username?: string;
      password?: string;
      terminalType?: string;
      timeoutSeconds?: number;
    };

export interface TelnetConnectRequest {
  connectionId: string;
  target: TelnetConnectTarget;
  cols?: number;
  rows?: number;
}

/**
 * Opens a real Telnet connection. Credentials for temporary sessions are
 * passed in memory and never logged or persisted by the frontend.
 */
export async function telnetConnect(request: TelnetConnectRequest): Promise<void> {
  requireDesktopBackend();
  await invoke('telnet_connect', { request });
}

export async function telnetSendInput(connectionId: string, data: string): Promise<void> {
  requireDesktopBackend();
  await invoke('telnet_send_input', { connectionId, data });
}

export async function telnetResize(
  connectionId: string,
  cols: number,
  rows: number,
): Promise<void> {
  requireDesktopBackend();
  await invoke('telnet_resize', { connectionId, cols, rows });
}

export async function telnetDisconnect(connectionId: string): Promise<void> {
  requireDesktopBackend();
  await invoke('telnet_disconnect', { connectionId });
}

export interface TerminalSearchMatch {
  offset: number;
  line: number;
  column: number;
  preview: string;
}

export interface TerminalSearchResult {
  query: string;
  totalMatches: number;
  returnedMatches: number;
  truncated: boolean;
  scannedBytes: number;
  droppedBytes: number;
  matches: TerminalSearchMatch[];
}

/** Searches the bounded native output history without changing remote bytes. */
export async function terminalSearch(
  connectionId: string,
  query: string,
  caseSensitive = false,
  maxResults = 50,
): Promise<TerminalSearchResult> {
  requireDesktopBackend();
  return invoke<TerminalSearchResult>('terminal_search', {
    connectionId,
    query,
    caseSensitive,
    maxResults,
  });
}

// --- Secure signed updates ---

function fallbackUpdaterSnapshot(): UpdaterSnapshot {
  return {
    currentVersion: FALLBACK_APP_INFO.version,
    state: 'idle',
    update: null,
    progress: null,
    error: null,
    lastCheckedAtMs: null,
  };
}

export async function getUpdaterStatus(): Promise<UpdaterSnapshot> {
  if (!isTauri()) {
    return fallbackUpdaterSnapshot();
  }
  return invoke<UpdaterSnapshot>('updater_status');
}

/** Checks the HTTPS release manifest. Never installs anything on its own. */
export async function checkForUpdates(): Promise<UpdaterSnapshot> {
  if (!isTauri()) {
    return {
      ...fallbackUpdaterSnapshot(),
      state: 'up-to-date',
      lastCheckedAtMs: Date.now(),
    };
  }
  return invoke<UpdaterSnapshot>('updater_check');
}

/**
 * Downloads, verifies the updater signature and installs the release found by
 * the previous check. Passing `force` confirms that active sessions may be
 * disconnected when Kordexa restarts; the backend rejects otherwise.
 */
export async function downloadAndInstallUpdate(force = false): Promise<UpdaterSnapshot> {
  requireDesktopBackend();
  return invoke<UpdaterSnapshot>('updater_download_and_install', { force });
}

// --- Per-TACACS Credential Manager ---

export async function listTacacs(): Promise<TacacsCredential[]> {
  requireDesktopBackend();
  return invoke<TacacsCredential[]>('list_tacacs');
}

export async function createTacacs(input: TacacsCredentialInput): Promise<TacacsCredential> {
  requireDesktopBackend();
  return invoke<TacacsCredential>('create_tacacs', { input });
}

export async function updateTacacs(
  id: string,
  input: TacacsCredentialInput,
): Promise<TacacsCredential> {
  requireDesktopBackend();
  return invoke<TacacsCredential>('update_tacacs', { id, input });
}

export async function deleteTacacs(id: string): Promise<void> {
  requireDesktopBackend();
  await invoke('delete_tacacs', { id });
}

/** Loads the stored Send String only when the Edit TACACS dialog is opened. */
export async function getTacacsSendString(id: string): Promise<string | null> {
  requireDesktopBackend();
  return invoke<string | null>('get_tacacs_send_string', { id });
}

export async function previewTacacsImport(
  content: string,
  defaultButtonBar?: string,
): Promise<TacacsImportPreview> {
  requireDesktopBackend();
  return invoke<TacacsImportPreview>('preview_tacacs_import', {
    content,
    defaultButtonBar,
  });
}

export async function importTacacs(
  content: string,
  defaultButtonBar?: string,
): Promise<TacacsImportResult> {
  requireDesktopBackend();
  return invoke<TacacsImportResult>('import_tacacs', {
    content,
    defaultButtonBar,
  });
}

export async function executeTacacsButton(
  connectionId: string,
  tacacsId: string,
  clipboard?: string,
): Promise<void> {
  requireDesktopBackend();
  await invoke('execute_tacacs_button', { connectionId, tacacsId, clipboard });
}

export async function autofillTacacsLogin(
  connectionId: string,
  tacacsId: string,
): Promise<void> {
  requireDesktopBackend();
  await invoke('autofill_tacacs_login', { connectionId, tacacsId });
}

// --- Global Configuration Sync ---

export async function syncListGroups(): Promise<SyncGroup[]> {
  requireDesktopBackend();
  return invoke<SyncGroup[]>('sync_list_groups');
}

export async function syncCreateGroup(input: {
  name: string;
  ownerName: string;
  deviceName: string;
}): Promise<CreateGroupResult> {
  requireDesktopBackend();
  return invoke<CreateGroupResult>('sync_create_group', { input });
}

export async function syncJoinGroup(input: {
  groupId: string;
  groupName: string;
  groupSecret: string;
  displayName: string;
  deviceName: string;
  role?: string;
  keyVersion?: number;
  ownerAddress?: string;
}): Promise<JoinGroupResult> {
  requireDesktopBackend();
  return invoke<JoinGroupResult>('sync_join_group', { input });
}

export async function syncJoinGroupByCode(input: {
  code: string;
  displayName: string;
  deviceName: string;
  role?: string;
}): Promise<JoinGroupResult> {
  requireDesktopBackend();
  return invoke<JoinGroupResult>('sync_join_group_by_code', { input });
}

export async function syncImportJoinRequestCode(code: string): Promise<SyncMember> {
  requireDesktopBackend();
  return invoke<SyncMember>('sync_import_join_request_code', { code });
}

export async function syncInvitationCode(groupId: string): Promise<string> {
  requireDesktopBackend();
  return invoke<string>('sync_invitation_code', { groupId });
}

export async function syncReceiverInfo(): Promise<SyncReceiverInfo> {
  requireDesktopBackend();
  return invoke<SyncReceiverInfo>('sync_receiver_info');
}

export async function syncListMembers(groupId: string): Promise<SyncMember[]> {
  requireDesktopBackend();
  return invoke<SyncMember[]>('sync_list_members', { groupId });
}

export async function syncUpdateMember(
  groupId: string,
  memberId: string,
  status: string,
  role?: string,
): Promise<SyncMember> {
  requireDesktopBackend();
  return invoke<SyncMember>('sync_update_member', { groupId, memberId, status, role });
}

export async function syncTransferOwnership(
  groupId: string,
  newOwnerMemberId: string,
): Promise<SyncGroup> {
  requireDesktopBackend();
  return invoke<SyncGroup>('sync_transfer_ownership', { groupId, newOwnerMemberId });
}

export async function syncSetPaused(groupId: string, paused: boolean): Promise<SyncGroup> {
  requireDesktopBackend();
  return invoke<SyncGroup>('sync_set_paused', { groupId, paused });
}

export async function syncSetHosting(
  groupId: string,
  hostingEnabled: boolean,
): Promise<SyncGroup> {
  requireDesktopBackend();
  return invoke<SyncGroup>('sync_set_hosting', { groupId, hostingEnabled });
}

export async function syncGroupInvitation(groupId: string): Promise<GroupInvitation> {
  requireDesktopBackend();
  return invoke<GroupInvitation>('sync_group_invitation', { groupId });
}

export async function syncRotateKey(groupId: string): Promise<GroupInvitation> {
  requireDesktopBackend();
  return invoke<GroupInvitation>('sync_rotate_key', { groupId });
}

export async function syncDeleteGroup(groupId: string): Promise<void> {
  requireDesktopBackend();
  await invoke('sync_delete_group', { groupId });
}

export async function syncPublishVersion(groupId: string, summary: string): Promise<unknown> {
  requireDesktopBackend();
  return invoke('sync_publish_version', { groupId, summary });
}

export async function syncListVersions(groupId: string): Promise<SyncVersionSummary[]> {
  requireDesktopBackend();
  return invoke<SyncVersionSummary[]>('sync_list_versions', { groupId });
}

export async function syncRestoreVersion(
  groupId: string,
  versionNumber: number,
): Promise<unknown> {
  requireDesktopBackend();
  return invoke('sync_restore_version', { groupId, versionNumber });
}

export async function syncExportPackage(
  groupId: string,
  versionNumber?: number,
  incremental?: boolean,
): Promise<string> {
  requireDesktopBackend();
  return invoke<string>('sync_export_package', { groupId, versionNumber, incremental });
}

export async function syncPreviewImport(
  groupId: string,
  packageJson: string,
): Promise<ImportDiffPreview> {
  requireDesktopBackend();
  return invoke<ImportDiffPreview>('sync_preview_import', { groupId, packageJson });
}

export async function syncApplyImport(groupId: string, packageJson: string): Promise<SyncGroup> {
  requireDesktopBackend();
  return invoke<SyncGroup>('sync_apply_import', { groupId, packageJson });
}

export async function syncListAudit(groupId: string): Promise<SyncAuditEvent[]> {
  requireDesktopBackend();
  return invoke<SyncAuditEvent[]>('sync_list_audit', { groupId });
}

export async function syncListPeers(groupId: string): Promise<SyncPeerRecord[]> {
  requireDesktopBackend();
  return invoke<SyncPeerRecord[]>('sync_list_peers', { groupId });
}

export async function syncAddPeer(
  groupId: string,
  address: string,
  port: number,
): Promise<SyncPeerRecord> {
  requireDesktopBackend();
  return invoke<SyncPeerRecord>('sync_add_peer', { groupId, address, port });
}

export async function syncPullLatest(groupId: string): Promise<SyncPullResult> {
  requireDesktopBackend();
  return invoke<SyncPullResult>('sync_pull_latest', { groupId });
}

export async function syncSetSharedScope(
  groupId: string,
  recordType: 'session' | 'folder' | 'tacacs_credential',
  recordId: string,
  shared: boolean,
): Promise<void> {
  requireDesktopBackend();
  await invoke('sync_set_shared_scope', { groupId, recordType, recordId, shared });
}

// --- Data Management ---

export async function getDataManagementOverview(): Promise<DataManagementOverview> {
  requireDesktopBackend();
  return invoke<DataManagementOverview>('data_management_overview');
}

export async function openDataFolder(): Promise<void> {
  requireDesktopBackend();
  await invoke('data_management_open_data_folder');
}

export async function exportDataBackup(): Promise<BackupResult | null> {
  requireDesktopBackend();
  return invoke<BackupResult | null>('data_management_export_backup');
}

export async function pickRestoreBackupFile(): Promise<string | null> {
  requireDesktopBackend();
  return invoke<string | null>('data_management_pick_backup_file');
}

export async function restoreDataBackup(input: RestoreBackupInput): Promise<RestoreResult> {
  requireDesktopBackend();
  return invoke<RestoreResult>('data_management_restore_backup', { input });
}

export async function deleteAllSessionsBulk(): Promise<BulkOperationResult> {
  requireDesktopBackend();
  return invoke<BulkOperationResult>('data_management_delete_all_sessions');
}

export async function deleteEmptyFolders(): Promise<BulkOperationResult> {
  requireDesktopBackend();
  return invoke<BulkOperationResult>('data_management_delete_empty_folders');
}

export async function deleteAllFoldersBulk(): Promise<BulkOperationResult> {
  requireDesktopBackend();
  return invoke<BulkOperationResult>('data_management_delete_all_folders');
}

export async function clearSessionsAndFolders(): Promise<BulkOperationResult> {
  requireDesktopBackend();
  return invoke<BulkOperationResult>('data_management_clear_sessions_and_folders');
}

export async function resetApplicationData(
  input: ResetApplicationDataInput,
): Promise<ResetResult> {
  requireDesktopBackend();
  return invoke<ResetResult>('data_management_reset_application_data', { input });
}
