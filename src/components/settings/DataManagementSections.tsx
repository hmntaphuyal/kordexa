import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';

import {
  clearSessionsAndFolders,
  deleteAllFoldersBulk,
  deleteAllSessionsBulk,
  deleteEmptyFolders,
  exportDataBackup,
  getDataManagementOverview,
  getErrorMessage,
  openDataFolder,
  pickRestoreBackupFile,
  resetApplicationData,
  restoreDataBackup,
} from '../../services/backend';
import type {
  BackupResult,
  BulkOperationResult,
  DataManagementOverview,
  ResetResult,
  RestoreResult,
} from '../../types/dataManagement';
import {
  CopyIcon,
  FolderOpenIcon,
  InfoIcon,
  RefreshIcon,
  TrashIcon,
  UploadIcon,
  WarningIcon,
} from '../common/icons';
import { Modal } from '../common/Modal';

export interface DataMutationOptions {
  closeAllTabs?: boolean;
  closeSessionIds?: string[];
  reloadTacacs?: boolean;
}

interface DataManagementSectionsProps {
  onDataMutated: (options?: DataMutationOptions) => Promise<void> | void;
  onApplicationDataReset: () => void;
}

type Tone = 'success' | 'error' | 'warning' | 'info';

interface FeedbackState {
  tone: Tone;
  message: string;
  details?: string[];
}

type BulkKind =
  | 'delete-sessions'
  | 'delete-empty'
  | 'delete-folders'
  | 'clear-sessions-folders';

type ConfirmState =
  | { kind: BulkKind }
  | { kind: 'restore'; path: string };

type ResetStep = 'scope' | 'final' | null;

type BusyState =
  | null
  | BulkKind
  | 'open-folder'
  | 'copy-path'
  | 'export'
  | 'pick-restore'
  | 'restore'
  | 'reset'
  | 'refresh';

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return '—';
  }
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1024;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return `${value >= 10 ? value.toFixed(0) : value.toFixed(1)} ${units[index]}`;
}

function formatTimestamp(value: string | null): string {
  if (!value) {
    return 'No backup exported yet';
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return date.toLocaleString();
}

function fileNameFromPath(path: string): string {
  const normalized = path.replace(/\\/g, '/');
  const index = normalized.lastIndexOf('/');
  return index >= 0 ? normalized.slice(index + 1) : path;
}

function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
  return `${count} ${count === 1 ? singular : pluralForm}`;
}

function overviewStatusClass(overview: DataManagementOverview): string {
  return overview.databaseStatus === 'healthy'
    ? 'data-status data-status--healthy'
    : 'data-status data-status--warning';
}

function bulkSummary(kind: BulkKind, result: BulkOperationResult): string {
  switch (kind) {
    case 'delete-sessions':
      return `Deleted ${plural(result.deletedSessions, 'saved session')}.`;
    case 'delete-empty':
      return `Deleted ${plural(result.deletedFolders, 'empty folder')}.`;
    case 'delete-folders':
      return `Deleted ${plural(result.deletedFolders, 'folder')} and moved ${plural(
        result.movedSessions,
        'session',
      )} to Unfiled.`;
    case 'clear-sessions-folders':
      return `Deleted ${plural(result.deletedSessions, 'saved session')} and ${plural(
        result.deletedFolders,
        'folder',
      )}.`;
  }
}

function confirmCopy(confirm: ConfirmState): {
  title: string;
  confirmLabel: string;
  workingLabel: string;
  body: ReactNode;
} {
  switch (confirm.kind) {
    case 'delete-sessions':
      return {
        title: 'Delete All Sessions',
        confirmLabel: 'Delete All Sessions',
        workingLabel: 'Deleting sessions…',
        body: (
          <>
            <p className="modal__message">
              This permanently deletes every saved session. Folders, application settings,
              TACACS credential entries, and all sync groups, members, versions, pending changes,
              and audit records are kept.
            </p>
            <ul className="data-confirm-list">
              <li>Open terminal tabs for deleted sessions are closed and disconnected.</li>
              <li>
                Saved passwords are removed from the OS credential manager only when no remaining
                session or TACACS credential entry still references them.
              </li>
              <li>Shared sessions receive sync deletion markers when you have permission.</li>
            </ul>
          </>
        ),
      };
    case 'delete-empty':
      return {
        title: 'Delete Empty Folders',
        confirmLabel: 'Delete Empty Folders',
        workingLabel: 'Deleting folders…',
        body: (
          <>
            <p className="modal__message">
              This permanently deletes folders that contain no saved sessions and no child
              folders. Nested empty folders are removed from the innermost level upward.
            </p>
            <ul className="data-confirm-list">
              <li>All saved sessions are kept.</li>
              <li>Folders that contain sessions or non-empty subfolders are kept.</li>
              <li>Passwords, TACACS entries, sync data, and settings are unchanged.</li>
            </ul>
          </>
        ),
      };
    case 'delete-folders':
      return {
        title: 'Delete All Folders',
        confirmLabel: 'Delete All Folders',
        workingLabel: 'Deleting folders…',
        body: (
          <>
            <p className="modal__message">
              This permanently deletes every saved folder. All saved sessions are kept and moved
              to Unfiled (no folder reference) without losing or duplicating session data.
            </p>
            <ul className="data-confirm-list">
              <li>Saved passwords, TACACS entries, sync data, and settings are kept.</li>
              <li>Open terminal tabs remain available because their sessions are preserved.</li>
            </ul>
          </>
        ),
      };
    case 'clear-sessions-folders':
      return {
        title: 'Clear All Sessions and Folders',
        confirmLabel: 'Clear All Sessions and Folders',
        workingLabel: 'Clearing all sessions and folders…',
        body: (
          <>
            <p className="modal__message">
              This permanently deletes every saved session and every folder. Application
              settings, TACACS credential entries, and sync groups, members, versions, pending
              changes, and audit records are kept.
            </p>
            <ul className="data-confirm-list">
              <li>Open terminal tabs for deleted sessions are closed and disconnected.</li>
              <li>
                Saved passwords are removed from the OS credential manager only when no remaining
                session or TACACS credential entry still references them.
              </li>
              <li>Shared sessions and folders receive sync deletion markers when permitted.</li>
            </ul>
          </>
        ),
      };
    case 'restore':
      return {
        title: 'Restore Backup',
        confirmLabel: 'Restore Backup',
        workingLabel: 'Restoring backup…',
        body: (
          <>
            <p className="modal__message">
              Restoring replaces all current sessions, folders, TACACS credential entries, sync
              configuration, and application settings with the contents of this backup:
            </p>
            <p className="data-confirm-path">{confirm.path}</p>
            <ul className="data-confirm-list">
              <li>
                Kordexa first saves and validates a safety backup of the current database in the
                application data folder.
              </li>
              <li>
                Active terminal connections are closed, and session, TACACS, and sync views
                reload from the restored database.
              </li>
              <li>
                Backups may contain sensitive configuration and credential references, but never
                passwords or secrets. OS credential manager entries are not changed by restoring.
              </li>
            </ul>
          </>
        ),
      };
  }
}

export function DataManagementSections({
  onDataMutated,
  onApplicationDataReset,
}: DataManagementSectionsProps) {
  const [overview, setOverview] = useState<DataManagementOverview | null>(null);
  const [overviewLoading, setOverviewLoading] = useState(true);
  const [overviewError, setOverviewError] = useState<string | null>(null);
  const [busy, setBusy] = useState<BusyState>(null);
  const [feedback, setFeedback] = useState<FeedbackState | null>(null);
  const [confirm, setConfirm] = useState<ConfirmState | null>(null);
  const [confirmError, setConfirmError] = useState<string | null>(null);
  const [resetStep, setResetStep] = useState<ResetStep>(null);
  const [resetTyped, setResetTyped] = useState('');
  const [resetError, setResetError] = useState<string | null>(null);
  const [resetResult, setResetResult] = useState<ResetResult | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  const loadOverview = useCallback(async () => {
    setOverviewLoading(true);
    setOverviewError(null);
    try {
      setOverview(await getDataManagementOverview());
    } catch (error) {
      setOverviewError(getErrorMessage(error));
    } finally {
      setOverviewLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  useEffect(
    () => () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    },
    [],
  );

  const handleRefresh = useCallback(async () => {
    if (busy !== null) {
      return;
    }
    setBusy('refresh');
    setFeedback(null);
    await loadOverview();
    setBusy(null);
  }, [busy, loadOverview]);

  const handleOpenFolder = useCallback(async () => {
    if (busy !== null) {
      return;
    }
    setBusy('open-folder');
    setFeedback(null);
    try {
      await openDataFolder();
      setFeedback({ tone: 'info', message: 'Opened the Kordexa application data folder.' });
    } catch (error) {
      setFeedback({ tone: 'error', message: getErrorMessage(error) });
    } finally {
      setBusy(null);
    }
  }, [busy]);

  const handleCopyDatabasePath = useCallback(async () => {
    if (busy !== null || !overview) {
      return;
    }
    setBusy('copy-path');
    setFeedback(null);
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error('Clipboard access is unavailable in this webview.');
      }
      await navigator.clipboard.writeText(overview.databasePath);
      setFeedback({ tone: 'success', message: 'Database path copied to clipboard.' });
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      copyTimerRef.current = window.setTimeout(() => {
        copyTimerRef.current = null;
      }, 2500);
    } catch (error) {
      setFeedback({
        tone: 'error',
        message: `Unable to copy the database path: ${getErrorMessage(error)} Select the path manually if needed.`,
      });
    } finally {
      setBusy(null);
    }
  }, [busy, overview]);

  const handleExport = useCallback(async () => {
    if (busy !== null) {
      return;
    }
    setBusy('export');
    setFeedback(null);
    try {
      const result: BackupResult | null = await exportDataBackup();
      if (!result) {
        setFeedback({ tone: 'info', message: 'Backup canceled. No file was created.' });
        return;
      }
      await loadOverview();
      setFeedback({
        tone: result.warnings.length > 0 ? 'warning' : 'success',
        message: `Backup saved to ${result.fileName} (${formatBytes(result.sizeBytes)}). SQLite integrity verified.`,
        details: [result.path, ...result.warnings],
      });
    } catch (error) {
      setFeedback({ tone: 'error', message: getErrorMessage(error) });
    } finally {
      setBusy(null);
    }
  }, [busy, loadOverview]);

  const handlePickRestore = useCallback(async () => {
    if (busy !== null) {
      return;
    }
    setBusy('pick-restore');
    setFeedback(null);
    setConfirmError(null);
    try {
      const path = await pickRestoreBackupFile();
      if (path) {
        setConfirm({ kind: 'restore', path });
      }
    } catch (error) {
      setFeedback({ tone: 'error', message: getErrorMessage(error) });
    } finally {
      setBusy(null);
    }
  }, [busy]);

  const closeConfirm = useCallback(() => {
    if (busy !== null) {
      return;
    }
    setConfirm(null);
    setConfirmError(null);
  }, [busy]);

  const confirmAction = useCallback(async () => {
    if (!confirm || busy !== null) {
      return;
    }
    setBusy(confirm.kind);
    setConfirmError(null);
    try {
      if (confirm.kind === 'restore') {
        const restored: RestoreResult = await restoreDataBackup({
          path: confirm.path,
          confirmed: true,
        });
        try {
          await onDataMutated({ closeAllTabs: true, reloadTacacs: true });
        } catch {
          // The restore already succeeded; overview refresh and feedback still report it.
        }
        await loadOverview();
        setConfirm(null);
        setFeedback({
          tone: restored.warnings.length > 0 ? 'warning' : 'success',
          message: `Restored ${plural(restored.sessionCount, 'session')}, ${plural(
            restored.folderCount,
            'folder',
          )}, and ${plural(restored.tacacsCredentialCount, 'TACACS credential entry', 'TACACS credential entries')} from ${fileNameFromPath(
            restored.restoredFrom,
          )}.`,
          details: [
            `Pre-restore safety backup: ${restored.safetyBackupPath}`,
            ...restored.warnings,
          ],
        });
        return;
      }

      let result: BulkOperationResult;
      switch (confirm.kind) {
        case 'delete-sessions':
          result = await deleteAllSessionsBulk();
          break;
        case 'delete-empty':
          result = await deleteEmptyFolders();
          break;
        case 'delete-folders':
          result = await deleteAllFoldersBulk();
          break;
        case 'clear-sessions-folders':
          result = await clearSessionsAndFolders();
          break;
      }
      try {
        await onDataMutated({ closeSessionIds: result.deletedSessionIds });
      } catch {
        // The deletion already succeeded; reloading or manual refresh can update the UI.
      }
      await loadOverview();
      setConfirm(null);
      const credentialSummary =
        result.deletedCredentials > 0
          ? ` Removed ${plural(result.deletedCredentials, 'unreferenced credential entry', 'unreferenced credential entries')}.`
          : '';
      const details = [...result.warnings];
      if (result.credentialCleanupFailed > 0 && details.length === 0) {
        details.push(
          `${plural(result.credentialCleanupFailed, 'credential entry', 'credential entries')} could not be removed from the OS credential manager. Remove remaining Kordexa entries manually.`,
        );
      }
      const hasWarnings =
        result.warnings.length > 0 || result.credentialCleanupFailed > 0;
      setFeedback({
        tone: hasWarnings ? 'warning' : 'success',
        message: `${bulkSummary(confirm.kind, result)}${credentialSummary}`,
        details: details.length > 0 ? details : undefined,
      });
    } catch (error) {
      setConfirmError(getErrorMessage(error));
    } finally {
      setBusy(null);
    }
  }, [busy, confirm, loadOverview, onDataMutated]);

  const openResetScope = useCallback(() => {
    if (busy !== null) {
      return;
    }
    setFeedback(null);
    setResetTyped('');
    setResetError(null);
    setResetResult(null);
    setResetStep('scope');
  }, [busy]);

  const closeResetFlow = useCallback(() => {
    if (busy !== null) {
      return;
    }
    setResetStep(null);
    setResetError(null);
  }, [busy]);

  const confirmReset = useCallback(async () => {
    if (busy !== null) {
      return;
    }
    setBusy('reset');
    setResetError(null);
    try {
      const result = await resetApplicationData({
        confirmation: resetTyped,
        secondConfirmed: true,
      });
      setBusy(null);
      setResetStep(null);
      setResetResult(result);
    } catch (error) {
      setResetError(getErrorMessage(error));
      setBusy(null);
    }
  }, [busy, resetTyped]);

  const actionsDisabled = busy !== null || !overview;
  const confirmInfo = confirm ? confirmCopy(confirm) : null;
  const confirmBusy = confirm !== null && busy === confirm.kind;

  return (
    <>
      <section className="settings-section" aria-labelledby="settings-data-management">
        <div className="settings-section__heading-row">
          <h3 id="settings-data-management" className="settings-section__title">
            Data Management
          </h3>
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={() => void handleRefresh()}
            disabled={busy !== null || overviewLoading}
            aria-label="Refresh data management overview"
            title="Refresh overview"
          >
            <RefreshIcon size={15} />
          </button>
        </div>
        <p className="settings-section__desc">
          Inspect Kordexa storage, clean saved sessions and folders, or move your configuration
          with validated SQLite backups.
        </p>

        {overviewError ? (
          <div className="form-error settings-block-gap" role="alert">
            {overviewError}
          </div>
        ) : null}

        {overviewLoading && !overview ? (
          <p className="settings-loading" role="status">
            Loading storage details…
          </p>
        ) : null}

        {overview ? (
          <div className="data-mgmt-overview">
            <div className="data-mgmt-row">
              <span className="data-mgmt-row__label">Application data directory</span>
              <code className="data-mgmt-path selectable">{overview.dataDirectory}</code>
            </div>
            <div className="data-mgmt-row">
              <span className="data-mgmt-row__label">SQLite database path</span>
              <code className="data-mgmt-path selectable">{overview.databasePath}</code>
            </div>
            <div className="data-mgmt-stats">
              <div className="data-mgmt-stat">
                <span className="data-mgmt-stat__label">Database file size</span>
                <span className="data-mgmt-stat__value">
                  {formatBytes(overview.databaseSizeBytes)}
                  {overview.databaseWalSizeBytes > 0
                    ? ` + ${formatBytes(overview.databaseWalSizeBytes)} WAL`
                    : ''}
                </span>
              </div>
              <div className="data-mgmt-stat">
                <span className="data-mgmt-stat__label">Total saved sessions</span>
                <span className="data-mgmt-stat__value">{overview.sessionCount}</span>
              </div>
              <div className="data-mgmt-stat">
                <span className="data-mgmt-stat__label">Total folders</span>
                <span className="data-mgmt-stat__value">{overview.folderCount}</span>
              </div>
              <div className="data-mgmt-stat">
                <span className="data-mgmt-stat__label">Saved TACACS entries</span>
                <span className="data-mgmt-stat__value">{overview.tacacsCredentialCount}</span>
              </div>
            </div>
            <div className="data-mgmt-row">
              <span className="data-mgmt-row__label">Current database status</span>
              <span className={overviewStatusClass(overview)}>
                {overview.databaseStatus === 'healthy' ? 'Healthy' : 'Needs attention'}
              </span>
              <span className="data-mgmt-row__hint">{overview.databaseStatusDetail}</span>
            </div>
            <div className="data-mgmt-row">
              <span className="data-mgmt-row__label">Last successful backup</span>
              <span className="data-mgmt-row__value">{formatTimestamp(overview.lastBackupAt)}</span>
              {overview.lastBackupPath ? (
                <code className="data-mgmt-path data-mgmt-path--small selectable">
                  {overview.lastBackupPath}
                </code>
              ) : (
                <span className="data-mgmt-row__hint">
                  Backups are never uploaded or created automatically.
                </span>
              )}
            </div>
            <div className="data-mgmt-actions">
              <button
                type="button"
                className="button button--sm"
                onClick={() => void handleOpenFolder()}
                disabled={busy !== null}
              >
                <FolderOpenIcon size={14} />
                {busy === 'open-folder' ? 'Opening…' : 'Open Data Folder'}
              </button>
              <button
                type="button"
                className="button button--sm"
                onClick={() => void handleCopyDatabasePath()}
                disabled={busy !== null}
              >
                <CopyIcon size={14} />
                {busy === 'copy-path' ? 'Copying…' : 'Copy Database Path'}
              </button>
            </div>
          </div>
        ) : null}

        {feedback ? (
          <div
            className={`data-feedback data-feedback--${feedback.tone}`}
            role={feedback.tone === 'error' ? 'alert' : 'status'}
          >
            <span>{feedback.message}</span>
            {feedback.details && feedback.details.length > 0 ? (
              <ul className="data-feedback__details">
                {feedback.details.map((detail) => (
                  <li key={detail}>{detail}</li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}

        <div className="data-subsection">
          <h4 className="data-subsection__title">Saved sessions and folders</h4>
          <p className="data-subsection__desc">
            Destructive operations are executed and validated in the Rust backend inside SQLite
            transactions. Confirmation is required before anything is deleted.
          </p>
          <div className="data-operation-list">
            <div className="data-operation">
              <div>
                <div className="settings-row__label">Delete all sessions</div>
                <p className="settings-row__hint">
                  Removes every saved session; keeps folders, TACACS entries, settings and sync
                  data.
                </p>
              </div>
              <button
                type="button"
                className="button button--danger button--sm"
                onClick={() => {
                  setConfirmError(null);
                  setConfirm({ kind: 'delete-sessions' });
                }}
                disabled={actionsDisabled}
              >
                <TrashIcon size={14} />
                Delete All Sessions
              </button>
            </div>
            <div className="data-operation">
              <div>
                <div className="settings-row__label">Delete empty folders</div>
                <p className="settings-row__hint">
                  Removes folders with no sessions or child folders, innermost first.
                </p>
              </div>
              <button
                type="button"
                className="button button--danger button--sm"
                onClick={() => {
                  setConfirmError(null);
                  setConfirm({ kind: 'delete-empty' });
                }}
                disabled={actionsDisabled}
              >
                <TrashIcon size={14} />
                Delete Empty Folders
              </button>
            </div>
            <div className="data-operation">
              <div>
                <div className="settings-row__label">Delete all folders</div>
                <p className="settings-row__hint">
                  Removes every folder and moves all sessions to Unfiled.
                </p>
              </div>
              <button
                type="button"
                className="button button--danger button--sm"
                onClick={() => {
                  setConfirmError(null);
                  setConfirm({ kind: 'delete-folders' });
                }}
                disabled={actionsDisabled}
              >
                <TrashIcon size={14} />
                Delete All Folders
              </button>
            </div>
            <div className="data-operation">
              <div>
                <div className="settings-row__label">Clear all sessions and folders</div>
                <p className="settings-row__hint">
                  Removes both while keeping TACACS credentials, settings and sync records.
                </p>
              </div>
              <button
                type="button"
                className="button button--danger button--sm"
                onClick={() => {
                  setConfirmError(null);
                  setConfirm({ kind: 'clear-sessions-folders' });
                }}
                disabled={actionsDisabled}
              >
                <TrashIcon size={14} />
                Clear All Sessions and Folders
              </button>
            </div>
          </div>
        </div>

        <div className="data-subsection">
          <h4 className="data-subsection__title">Backup and restore</h4>
          <div className="settings-info">
            <InfoIcon size={16} />
            <span>
              Backups are consistent SQLite copies created with the online backup API and
              include sessions, folders, TACACS entries, sync configuration and settings. They
              may contain sensitive configuration and credential references, but never passwords
              or secrets. Secrets remain in this device&apos;s OS credential manager and are not
              included in backups.
            </span>
          </div>
          <div className="data-mgmt-actions data-mgmt-actions--backup">
            <button
              type="button"
              className="button button--primary button--sm"
              onClick={() => void handleExport()}
              disabled={actionsDisabled}
            >
              <UploadIcon size={14} />
              {busy === 'export' ? 'Exporting…' : 'Export Backup'}
            </button>
            <button
              type="button"
              className="button button--sm"
              onClick={() => void handlePickRestore()}
              disabled={actionsDisabled}
            >
              <FolderOpenIcon size={14} />
              {busy === 'pick-restore' ? 'Choosing…' : 'Restore Backup'}
            </button>
          </div>
          <p className="data-subsection__desc data-subsection__desc--compact">
            Export opens a native save dialog with a timestamped Kordexa filename and never
            overwrites an existing file. Restore validates the selected Kordexa backup, creates a
            safety backup of the current database first, and refuses incompatible or newer
            schemas.
          </p>
        </div>
      </section>

      <section
        className="settings-section settings-danger-zone"
        aria-labelledby="settings-danger-zone"
      >
        <h3 id="settings-danger-zone" className="settings-section__title">
          Danger Zone
        </h3>
        <p className="settings-section__desc">
          Reset Kordexa application data on this device. This removes saved sessions, folders,
          TACACS entries, sync configuration, settings, app-owned backups, and Kordexa credential
          manager entries.
        </p>
        <div className="settings-warning">
          <WarningIcon size={16} />
          <span>
            This action cannot be undone. Export a backup first if you may need this configuration
            again.
          </span>
        </div>
        <div className="data-mgmt-actions">
          <button
            type="button"
            className="button button--danger button--sm"
            onClick={openResetScope}
            disabled={busy !== null || resetStep !== null || resetResult !== null}
          >
            <WarningIcon size={14} />
            Reset Application Data
          </button>
        </div>
      </section>

      {confirm && confirmInfo ? (
        <Modal
          title={confirmInfo.title}
          onClose={closeConfirm}
          dismissible={!confirmBusy}
          footer={
            <>
              <button
                type="button"
                className="button button--ghost"
                onClick={closeConfirm}
                disabled={confirmBusy}
              >
                Cancel
              </button>
              <button
                type="button"
                className="button button--danger"
                onClick={() => void confirmAction()}
                disabled={confirmBusy}
              >
                {confirmBusy ? confirmInfo.workingLabel : confirmInfo.confirmLabel}
              </button>
            </>
          }
        >
          {confirmInfo.body}
          {confirmError ? (
            <p className="form-error form-error--dialog" role="alert">
              {confirmError}
            </p>
          ) : null}
        </Modal>
      ) : null}

      {resetStep === 'scope' ? (
        <Modal
          title="Reset Application Data"
          onClose={closeResetFlow}
          dismissible={busy !== 'reset'}
          size="md"
          footer={
            <>
              <button type="button" className="button button--ghost" onClick={closeResetFlow}>
                Cancel
              </button>
              <button
                type="button"
                className="button button--danger"
                onClick={() => {
                  setResetError(null);
                  setResetStep('final');
                }}
                disabled={resetTyped !== 'DELETE'}
              >
                Continue
              </button>
            </>
          }
        >
          <div className="reset-scope">
            <div className="form-warning">
              <WarningIcon size={16} />
              <span>
                Resetting application data permanently deletes Kordexa-owned data on this device.
                Active terminal connections are closed and the database is reinitialized with
                defaults.
              </span>
            </div>
            <div className="reset-scope__columns">
              <div>
                <h4 className="reset-scope__title">Deleted</h4>
                <ul className="data-confirm-list">
                  <li>
                    All saved sessions and all folders in the SQLite database (WAL and
                    shared-memory files are checkpointed and compacted)
                  </li>
                  <li>
                    All TACACS credential entries and Kordexa-owned secrets in the OS credential
                    manager
                  </li>
                  <li>
                    All sync groups, members, peers, versions, pending changes, tombstones, audit
                    events, local sync state, and sync group keys owned by Kordexa
                  </li>
                  <li>
                    All application settings and preferences in SQLite and Kordexa browser local
                    storage
                  </li>
                  <li>Kordexa webview cache, site storage, and WebKit local storage</li>
                  <li>App-owned backups in the Kordexa application data directory</li>
                </ul>
              </div>
              <div>
                <h4 className="reset-scope__title">Kept</h4>
                <ul className="data-confirm-list">
                  <li>
                    The Kordexa SQLite database file and application files (schema reset to
                    defaults)
                  </li>
                  <li>Your OS credential manager and any unrelated credential entries</li>
                  <li>Backup files you exported outside the app data folder</li>
                  <li>Kordexa application version and installation</li>
                </ul>
              </div>
            </div>
            <label className="form-field" htmlFor="reset-confirmation">
              <span className="form-field__label">
                Type <strong>DELETE</strong> to confirm
              </span>
              <input
                id="reset-confirmation"
                className="text-input"
                type="text"
                value={resetTyped}
                onChange={(event) => {
                  setResetTyped(event.target.value);
                  if (resetError) {
                    setResetError(null);
                  }
                }}
                autoComplete="off"
                spellCheck={false}
                aria-describedby="reset-confirmation-hint"
              />
            </label>
            <p id="reset-confirmation-hint" className="settings-row__hint">
              The next step asks for a second explicit confirmation before anything is deleted.
            </p>
            {resetError ? (
              <p className="form-error form-error--dialog" role="alert">
                {resetError}
              </p>
            ) : null}
          </div>
        </Modal>
      ) : null}

      {resetStep === 'final' ? (
        <Modal
          title="Confirm Reset Application Data"
          onClose={closeResetFlow}
          dismissible={busy !== 'reset'}
          size="sm"
          footer={
            <>
              <button
                type="button"
                className="button button--ghost"
                onClick={closeResetFlow}
                disabled={busy === 'reset'}
              >
                Cancel
              </button>
              <button
                type="button"
                className="button button--danger"
                onClick={() => void confirmReset()}
                disabled={busy === 'reset'}
              >
                {busy === 'reset' ? 'Resetting application data…' : 'Reset Application Data'}
              </button>
            </>
          }
        >
          <div className="reset-scope">
            <p className="modal__message">
              This is the second and final confirmation. You typed <strong>DELETE</strong>.
              Resetting permanently deletes every item listed in the previous step, closes all
              active terminal connections, and returns Kordexa to a fresh database with default
              settings. This cannot be undone.
            </p>
            {resetError ? (
              <p className="form-error form-error--dialog" role="alert">
                {resetError}
              </p>
            ) : null}
          </div>
        </Modal>
      ) : null}

      {resetResult ? (
        <Modal
          title="Application Data Reset"
          onClose={() => undefined}
          dismissible={false}
          size="md"
          footer={
            <button
              type="button"
              className="button button--primary"
              onClick={() => {
                setResetResult(null);
                onApplicationDataReset();
              }}
            >
              Reload Kordexa
            </button>
          }
        >
          <div className="reset-scope">
            <p className="modal__message">
              Kordexa application data was reset. Reload Kordexa to start with a fresh database
              and default settings.
            </p>
            {!resetResult.databaseReinitialized ? (
              <div className="form-warning">
                <WarningIcon size={16} />
                <span>
                  The database was cleared, but final compaction or verification reported a
                  warning. Review the details below.
                </span>
              </div>
            ) : null}
            <ul className="data-confirm-list">
              <li>{plural(resetResult.deletedSessions, 'saved session')} deleted</li>
              <li>{plural(resetResult.deletedFolders, 'folder')} deleted</li>
              <li>
                {plural(
                  resetResult.deletedTacacsCredentials,
                  'TACACS credential entry',
                  'TACACS credential entries',
                )}{' '}
                deleted
              </li>
              <li>{plural(resetResult.deletedSyncGroups, 'sync group')} deleted</li>
              <li>{plural(resetResult.clearedSettings, 'setting')} cleared</li>
              <li>{plural(resetResult.removedBackupFiles, 'app-owned backup file')} removed</li>
            </ul>
            <div
              className={
                resetResult.credentialCleanup.complete
                  ? 'data-feedback data-feedback--success'
                  : 'data-feedback data-feedback--warning'
              }
              role="status"
            >
              <span>
                {resetResult.credentialCleanup.complete
                  ? `Removed ${plural(
                      resetResult.credentialCleanup.deleted,
                      'Kordexa credential entry',
                      'Kordexa credential entries',
                    )} from the OS credential manager.`
                  : resetResult.credentialCleanup.message ??
                    `Removed ${plural(
                      resetResult.credentialCleanup.deleted,
                      'Kordexa credential entry',
                      'Kordexa credential entries',
                    )}, but could not remove ${plural(
                      resetResult.credentialCleanup.failed,
                      'entry',
                      'entries',
                    )}. Open your OS credential manager and remove remaining entries for Kordexa manually.`}
              </span>
            </div>
            <div
              className={
                resetResult.webviewDataCleared
                  ? 'data-feedback data-feedback--success'
                  : 'data-feedback data-feedback--warning'
              }
            >
              <span>
                {resetResult.webviewDataCleared
                  ? 'Webview cache and local storage were cleared.'
                  : 'Kordexa could not confirm that webview cache and local storage were cleared. Clear the app data folder manually if needed.'}
              </span>
            </div>
            {resetResult.warnings.filter(
              (warning) => warning !== resetResult.credentialCleanup.message,
            ).length > 0 ? (
              <div className="data-feedback data-feedback--warning">
                <ul className="data-feedback__details">
                  {resetResult.warnings
                    .filter((warning) => warning !== resetResult.credentialCleanup.message)
                    .map((warning) => (
                      <li key={warning}>{warning}</li>
                    ))}
                </ul>
              </div>
            ) : null}
          </div>
        </Modal>
      ) : null}
    </>
  );
}
