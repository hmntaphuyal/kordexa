import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ChangeEvent, KeyboardEvent as ReactKeyboardEvent, MouseEvent } from 'react';

import type { UseSessionManagerResult } from '../../hooks/useSessionManager';
import { getErrorMessage, importSessionsXml } from '../../services/backend';
import { buildSessionTree } from '../../services/sessionTree';
import type { FolderDraft, SavedSession, SessionDraft, SessionFolder } from '../../types/session';
import { ConfirmDialog } from '../common/ConfirmDialog';
import { ContextMenu } from '../common/ContextMenu';
import type { ContextMenuItem } from '../common/ContextMenu';
import {
  BoltIcon,
  CopyIcon,
  EditIcon,
  FolderPlusIcon,
  InfoIcon,
  PlayIcon,
  PlusIcon,
  SearchIcon,
  TrashIcon,
  UploadIcon,
  WarningIcon,
  XIcon,
} from '../common/icons';
import { FolderFormDialog } from './FolderFormDialog';
import { SessionFormDialog } from './SessionFormDialog';
import { SessionTree } from './SessionTree';

interface SessionManagerProps {
  manager: UseSessionManagerResult;
  width?: number;
  activeSessionId: string | null;
  onOpenSession: (session: SavedSession) => void;
  onOpenTemporary: () => void;
  newSessionRequest: number;
  onNewSessionHandled: () => void;
}

interface MenuState {
  x: number;
  y: number;
  target: { kind: 'session' | 'folder'; id: string };
}

type DialogState =
  | { kind: 'session'; session: SavedSession | null; folderId: string | null }
  | { kind: 'folder'; folder: SessionFolder | null; parentId: string | null };

interface ConfirmState {
  title: string;
  message: string;
  confirmLabel: string;
  onConfirm: () => void | Promise<void>;
}

export function SessionManager({
  manager,
  width,
  activeSessionId,
  onOpenSession,
  onOpenTemporary,
  newSessionRequest,
  onNewSessionHandled,
}: SessionManagerProps) {
  const {
    folders,
    sessions,
    expandedFolderIds,
    loading,
    error,
    clearError,
    reload,
    toggleFolder,
    addFolder,
    updateFolder,
    deleteFolder,
    addSession,
    updateSession,
    deleteSession,
    duplicateSession,
  } = manager;

  const [filter, setFilter] = useState('');
  const [menu, setMenu] = useState<MenuState | null>(null);
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [confirm, setConfirm] = useState<ConfirmState | null>(null);
  const [importMessage, setImportMessage] = useState<string | null>(null);
  const xmlInputRef = useRef<HTMLInputElement>(null);

  const handleImportXmlFile = useCallback(
    async (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      event.target.value = '';
      if (!file) {
        return;
      }
      setImportMessage(null);
      clearError();
      try {
        const xml = await file.text();
        const report = await importSessionsXml(xml);
        await reload();
        const summary = `Imported ${report.importedSessions} session(s), ${report.createdFolders} new folder(s), skipped ${report.skippedSessions}.`;
        setImportMessage(
          report.warnings.length > 0 ? `${summary} ${report.warnings[0]}` : summary,
        );
      } catch (err) {
        setImportMessage(`Import failed: ${getErrorMessage(err)}`);
      }
    },
    [clearError, reload],
  );

  const filterActive = filter.trim().length > 0;
  const tree = useMemo(
    () => buildSessionTree(folders, sessions, filter),
    [folders, sessions, filter],
  );
  const hasData = folders.length > 0 || sessions.length > 0;

  const closeMenu = useCallback(() => setMenu(null), []);
  const closeFilter = useCallback(() => setFilter(''), []);

  const openAddSession = useCallback((folderId: string | null = null) => {
    setDialog({ kind: 'session', session: null, folderId });
  }, []);

  useEffect(() => {
    if (newSessionRequest > 0) {
      openAddSession(null);
      onNewSessionHandled();
    }
  }, [newSessionRequest, onNewSessionHandled, openAddSession]);

  const openSessionMenu = useCallback((event: MouseEvent, session: SavedSession) => {
    event.preventDefault();
    event.stopPropagation();
    setMenu({
      x: event.clientX,
      y: event.clientY,
      target: { kind: 'session', id: session.id },
    });
  }, []);

  const openFolderMenu = useCallback((event: MouseEvent, folder: SessionFolder) => {
    event.preventDefault();
    event.stopPropagation();
    setMenu({
      x: event.clientX,
      y: event.clientY,
      target: { kind: 'folder', id: folder.id },
    });
  }, []);

  const handleSessionSave = async (draft: SessionDraft) => {
    if (dialog?.kind === 'session' && dialog.session) {
      await updateSession(dialog.session.id, draft);
    } else {
      await addSession(draft);
    }
  };

  const handleFolderSave = async (draft: FolderDraft) => {
    if (dialog?.kind === 'folder' && dialog.folder) {
      await updateFolder(dialog.folder.id, draft);
    } else {
      await addFolder(draft);
    }
  };

  const requestDeleteSession = useCallback(
    (session: SavedSession) => {
      setConfirm({
        title: 'Delete session',
        message: `Delete “${session.name}”? Its saved configuration and any stored credential will be permanently removed.`,
        confirmLabel: 'Delete session',
        onConfirm: () => deleteSession(session.id),
      });
    },
    [deleteSession],
  );

  const requestDeleteFolder = useCallback(
    (folder: SessionFolder) => {
      setConfirm({
        title: 'Delete folder',
        message: `Delete “${folder.name}”? Child folders and sessions inside it will be moved to its parent folder (or to the top level), not deleted. This action cannot be undone.`,
        confirmLabel: 'Delete folder',
        onConfirm: async () => {
          await deleteFolder(folder.id);
        },
      });
    },
    [deleteFolder],
  );

  /**
   * Tree keyboard navigation: arrows move between visible rows, Enter opens,
   * F2 edits/renames, Delete confirms removal, and left/right collapse or
   * expand folders. Focus stays on real rows so screen readers follow along.
   */
  const handleTreeKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const row = (event.target as HTMLElement).closest<HTMLElement>('.tree-row');
    if (!row) {
      return;
    }
    const kind = row.dataset.treeKind;
    const id = row.dataset.treeId;
    if (!kind || !id) {
      return;
    }
    const rows = Array.from(
      event.currentTarget.querySelectorAll<HTMLElement>('.tree-row'),
    );
    const index = rows.indexOf(row);

    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const delta = event.key === 'ArrowDown' ? 1 : -1;
      const next = rows[(index + delta + rows.length) % rows.length];
      next?.focus();
      return;
    }

    if (kind === 'folder') {
      const folder = folders.find((item) => item.id === id);
      if (!folder) {
        return;
      }
      const expanded = expandedFolderIds.has(folder.id) || filterActive;
      if (event.key === 'ArrowRight' && !expanded) {
        event.preventDefault();
        toggleFolder(folder.id);
        return;
      }
      if (event.key === 'ArrowLeft' && expanded && !filterActive) {
        event.preventDefault();
        toggleFolder(folder.id);
        return;
      }
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        if (!filterActive) {
          toggleFolder(folder.id);
        }
        return;
      }
      if (event.key === 'F2') {
        event.preventDefault();
        setDialog({ kind: 'folder', folder, parentId: folder.parentId });
        return;
      }
      if (event.key === 'Delete') {
        event.preventDefault();
        requestDeleteFolder(folder);
      }
      return;
    }

    const session = sessions.find((item) => item.id === id);
    if (!session) {
      return;
    }
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      onOpenSession(session);
      return;
    }
    if (event.key === 'F2') {
      event.preventDefault();
      setDialog({ kind: 'session', session, folderId: session.folderId });
      return;
    }
    if (event.key === 'Delete') {
      event.preventDefault();
      requestDeleteSession(session);
    }
  };

  let menuItems: ContextMenuItem[] | null = null;
  if (menu?.target.kind === 'session') {
    const session = sessions.find((item) => item.id === menu.target.id);
    if (session) {
      menuItems = [
        {
          label: 'Open session',
          icon: <PlayIcon size={16} />,
          onClick: () => onOpenSession(session),
        },
        {
          label: 'Edit session',
          icon: <EditIcon size={16} />,
          onClick: () => setDialog({ kind: 'session', session, folderId: session.folderId }),
        },
        {
          label: 'Duplicate',
          icon: <CopyIcon size={16} />,
          onClick: () => {
            void duplicateSession(session.id).catch(() => undefined);
          },
        },
        {
          label: 'Delete session',
          icon: <TrashIcon size={16} />,
          danger: true,
          dividerBefore: true,
          onClick: () => requestDeleteSession(session),
        },
      ];
    }
  } else if (menu?.target.kind === 'folder') {
    const folder = folders.find((item) => item.id === menu.target.id);
    if (folder) {
      menuItems = [
        {
          label: 'New session here',
          icon: <PlusIcon size={16} />,
          onClick: () => openAddSession(folder.id),
        },
        {
          label: 'New folder here',
          icon: <FolderPlusIcon size={16} />,
          onClick: () => setDialog({ kind: 'folder', folder: null, parentId: folder.id }),
        },
        {
          label: 'Rename folder',
          icon: <EditIcon size={16} />,
          onClick: () => setDialog({ kind: 'folder', folder, parentId: folder.parentId }),
        },
        {
          label: 'Delete folder',
          icon: <TrashIcon size={16} />,
          danger: true,
          dividerBefore: true,
          onClick: () => requestDeleteFolder(folder),
        },
      ];
    }
  }

  const countLabel =
    tree.visibleSessionCount === tree.totalSessionCount
      ? `${tree.totalSessionCount} session${tree.totalSessionCount === 1 ? '' : 's'}`
      : `${tree.visibleSessionCount} of ${tree.totalSessionCount} sessions`;

  return (
    <aside
      className="session-sidebar"
      aria-label="Session Manager"
      style={width ? { width } : undefined}
      onKeyDown={handleTreeKeyDown}
    >
      <div className="session-sidebar__header">
        <div className="session-sidebar__heading">
          <h2 className="session-sidebar__title">Session Manager</h2>
          <span className="session-sidebar__count" aria-label={countLabel}>
            {filterActive
              ? `${tree.visibleSessionCount}/${tree.totalSessionCount}`
              : tree.totalSessionCount}
          </span>
        </div>
        <div className="session-sidebar__actions">
          <input
            ref={xmlInputRef}
            type="file"
            accept=".xml,text/xml,application/xml"
            style={{ display: 'none' }}
            onChange={(event) => void handleImportXmlFile(event)}
          />
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={() => xmlInputRef.current?.click()}
            aria-label="Import sessions from XML"
            title="Import sessions from SecureCRT XML (.xml)"
          >
            <UploadIcon size={17} />
          </button>
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={onOpenTemporary}
            aria-label="Quick temporary Telnet connection"
            title="Temporary Telnet connection (not saved)"
          >
            <BoltIcon size={17} />
          </button>
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={() => openAddSession(null)}
            aria-label="New session"
            title="New session"
          >
            <PlusIcon size={17} />
          </button>
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={() => setDialog({ kind: 'folder', folder: null, parentId: null })}
            aria-label="New folder"
            title="New folder"
          >
            <FolderPlusIcon size={17} />
          </button>
        </div>
      </div>

      <div className="session-sidebar__filter">
        <div className="search-field search-field--sm">
          <SearchIcon size={16} className="search-field__icon" />
          <input
            type="text"
            className="search-field__input"
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            placeholder="Filter sessions..."
            aria-label="Filter saved sessions"
            spellCheck={false}
            autoComplete="off"
          />
          {filter ? (
            <button
              type="button"
              className="search-field__clear"
              onClick={closeFilter}
              aria-label="Clear session filter"
              title="Clear filter"
            >
              <XIcon size={14} />
            </button>
          ) : null}
        </div>
      </div>

      <div className="session-sidebar__body">
        {loading && !hasData ? (
          <div className="session-sidebar__state" role="status" aria-live="polite">
            <span className="loading-spinner" aria-hidden="true" />
            <p className="session-sidebar__state-title">Loading saved sessions…</p>
            <p className="session-sidebar__state-text">Reading your local Kordexa database.</p>
          </div>
        ) : error && !hasData ? (
          <div className="session-sidebar__state" role="alert">
            <WarningIcon size={24} className="session-sidebar__state-icon" />
            <p className="session-sidebar__state-title">Unable to load sessions</p>
            <p className="session-sidebar__state-text">{error}</p>
            <button
              type="button"
              className="button button--ghost button--sm"
              onClick={() => void reload()}
            >
              Retry
            </button>
          </div>
        ) : (
          <>
            {importMessage ? (
              <div className="session-sidebar__error" role="status">
                <div className="session-sidebar__error-text">
                  <InfoIcon size={14} />
                  <span>{importMessage}</span>
                </div>
                <div className="session-sidebar__error-actions">
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() => setImportMessage(null)}
                  >
                    Dismiss
                  </button>
                </div>
              </div>
            ) : null}
            {error ? (
              <div className="session-sidebar__error" role="alert">
                <div className="session-sidebar__error-text">
                  <WarningIcon size={15} />
                  <span>{error}</span>
                </div>
                <div className="session-sidebar__error-actions">
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() => void reload()}
                  >
                    Retry
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={clearError}
                  >
                    Dismiss
                  </button>
                </div>
              </div>
            ) : null}
            <SessionTree
              tree={tree}
              filterActive={filterActive}
              expandedFolderIds={expandedFolderIds}
              activeSessionId={activeSessionId}
              onToggleFolder={toggleFolder}
              onOpenSession={onOpenSession}
              onSessionContextMenu={openSessionMenu}
              onFolderContextMenu={openFolderMenu}
              onAddSession={() => openAddSession(null)}
              onClearFilter={closeFilter}
            />
          </>
        )}
      </div>

      <div
        className="session-sidebar__footer"
        title="Sessions, folders and settings are stored in SQLite in your app data directory. Passwords stay in the OS credential manager."
      >
        <InfoIcon size={15} />
        <span>Saved locally in SQLite</span>
      </div>

      {menu && menuItems ? (
        <ContextMenu x={menu.x} y={menu.y} items={menuItems} onClose={closeMenu} />
      ) : null}

      {dialog?.kind === 'session' ? (
        <SessionFormDialog
          mode={dialog.session ? 'edit' : 'add'}
          session={dialog.session}
          initialFolderId={dialog.folderId}
          folders={folders}
          onSave={handleSessionSave}
          onClose={() => setDialog(null)}
        />
      ) : null}

      {dialog?.kind === 'folder' ? (
        <FolderFormDialog
          mode={dialog.folder ? 'edit' : 'add'}
          folder={dialog.folder}
          initialParentId={dialog.parentId}
          onSave={handleFolderSave}
          onClose={() => setDialog(null)}
        />
      ) : null}

      {confirm ? (
        <ConfirmDialog
          title={confirm.title}
          message={confirm.message}
          confirmLabel={confirm.confirmLabel}
          onConfirm={confirm.onConfirm}
          onCancel={() => setConfirm(null)}
        />
      ) : null}
    </aside>
  );
}
