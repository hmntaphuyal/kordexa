import type { MouseEvent } from 'react';

import type { SessionTreeModel } from '../../services/sessionTree';
import type { SavedSession, SessionFolder } from '../../types/session';
import { FolderIcon, PlusIcon, SearchIcon } from '../common/icons';
import { FolderItem } from './FolderItem';
import { SessionItem } from './SessionItem';

interface SessionTreeProps {
  tree: SessionTreeModel;
  filterActive: boolean;
  expandedFolderIds: ReadonlySet<string>;
  activeSessionId: string | null;
  onToggleFolder: (folderId: string) => void;
  onOpenSession: (session: SavedSession) => void;
  onSessionContextMenu: (event: MouseEvent, session: SavedSession) => void;
  onFolderContextMenu: (event: MouseEvent, folder: SessionFolder) => void;
  onAddSession: () => void;
  onClearFilter: () => void;
}

export function SessionTree({
  tree,
  filterActive,
  expandedFolderIds,
  activeSessionId,
  onToggleFolder,
  onOpenSession,
  onSessionContextMenu,
  onFolderContextMenu,
  onAddSession,
  onClearFilter,
}: SessionTreeProps) {
  const hasResults = tree.nodes.length > 0 || tree.rootSessions.length > 0;

  if (!hasResults) {
    if (filterActive) {
      return (
        <div className="session-sidebar__empty">
          <SearchIcon size={26} className="session-sidebar__empty-icon" />
          <p className="session-sidebar__empty-title">No matching sessions</p>
          <p className="session-sidebar__empty-text">
            No saved session matches the current filter.
          </p>
          <button type="button" className="button button--ghost button--sm" onClick={onClearFilter}>
            Clear filter
          </button>
        </div>
      );
    }

    return (
      <div className="session-sidebar__empty">
        <FolderIcon size={28} className="session-sidebar__empty-icon" />
        <p className="session-sidebar__empty-title">No saved sessions</p>
        <p className="session-sidebar__empty-text">
          Add a session to keep Telnet targets organized in folders.
        </p>
        <button type="button" className="button button--primary button--sm" onClick={onAddSession}>
          <PlusIcon size={16} />
          Add session
        </button>
      </div>
    );
  }

  return (
    <div className="session-tree" role="tree" aria-label="Saved sessions">
      {tree.nodes.map((node) => (
        <FolderItem
          key={node.folder.id}
          node={node}
          depth={0}
          filterActive={filterActive}
          expandedFolderIds={expandedFolderIds}
          activeSessionId={activeSessionId}
          onToggleFolder={onToggleFolder}
          onOpenSession={onOpenSession}
          onSessionContextMenu={onSessionContextMenu}
          onFolderContextMenu={onFolderContextMenu}
        />
      ))}
      {tree.rootSessions.map((session) => (
        <SessionItem
          key={session.id}
          session={session}
          depth={0}
          isActive={session.id === activeSessionId}
          onOpenSession={onOpenSession}
          onContextMenu={onSessionContextMenu}
        />
      ))}
    </div>
  );
}
