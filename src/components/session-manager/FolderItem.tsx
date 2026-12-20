import type { MouseEvent } from 'react';

import type { SessionTreeNode } from '../../services/sessionTree';
import type { SavedSession, SessionFolder } from '../../types/session';
import {
  ChevronDownIcon,
  ChevronRightIcon,
  FolderOpenIcon,
  FolderIcon,
} from '../common/icons';
import { SessionItem } from './SessionItem';

interface FolderItemProps {
  node: SessionTreeNode;
  depth: number;
  filterActive: boolean;
  expandedFolderIds: ReadonlySet<string>;
  activeSessionId: string | null;
  onToggleFolder: (folderId: string) => void;
  onOpenSession: (session: SavedSession) => void;
  onSessionContextMenu: (event: MouseEvent, session: SavedSession) => void;
  onFolderContextMenu: (event: MouseEvent, folder: SessionFolder) => void;
}

export function FolderItem({
  node,
  depth,
  filterActive,
  expandedFolderIds,
  activeSessionId,
  onToggleFolder,
  onOpenSession,
  onSessionContextMenu,
  onFolderContextMenu,
}: FolderItemProps) {
  const { folder, children, sessions } = node;
  const expanded = filterActive || expandedFolderIds.has(folder.id);
  const paddingLeft = 10 + depth * 16;

  const rowContent = (
    <>
      <span className="folder-row__chevron" aria-hidden="true">
        {expanded ? <ChevronDownIcon size={16} /> : <ChevronRightIcon size={16} />}
      </span>
      <span className="folder-row__icon" aria-hidden="true">
        {expanded ? <FolderOpenIcon size={17} /> : <FolderIcon size={17} />}
      </span>
      <span className="folder-row__name">{folder.name}</span>
      <span className="folder-row__count">{sessions.length + countDescendantSessions(node)}</span>
    </>
  );

  const handleContextMenu = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    onFolderContextMenu(event, folder);
  };

  return (
    <div className="folder-item">
      {filterActive ? (
        <div
          className="tree-row folder-row folder-row--static"
          style={{ paddingLeft }}
          role="treeitem"
          tabIndex={0}
          aria-expanded="true"
          data-tree-kind="folder"
          data-tree-id={folder.id}
          onContextMenu={handleContextMenu}
        >
          {rowContent}
        </div>
      ) : (
        <button
          type="button"
          className="tree-row folder-row"
          style={{ paddingLeft }}
          role="treeitem"
          aria-expanded={expanded}
          data-tree-kind="folder"
          data-tree-id={folder.id}
          onClick={() => onToggleFolder(folder.id)}
          onContextMenu={handleContextMenu}
        >
          {rowContent}
        </button>
      )}

      {expanded ? (
        <div role="group">
          {children.map((child) => (
            <FolderItem
              key={child.folder.id}
              node={child}
              depth={depth + 1}
              filterActive={filterActive}
              expandedFolderIds={expandedFolderIds}
              activeSessionId={activeSessionId}
              onToggleFolder={onToggleFolder}
              onOpenSession={onOpenSession}
              onSessionContextMenu={onSessionContextMenu}
              onFolderContextMenu={onFolderContextMenu}
            />
          ))}
          {sessions.map((session) => (
            <SessionItem
              key={session.id}
              session={session}
              depth={depth + 1}
              isActive={session.id === activeSessionId}
              onOpenSession={onOpenSession}
              onContextMenu={onSessionContextMenu}
            />
          ))}
          {children.length === 0 && sessions.length === 0 ? (
            <div className="folder-empty" style={{ paddingLeft: paddingLeft + 24 }}>
              Empty folder
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

function countDescendantSessions(node: SessionTreeNode): number {
  return node.children.reduce(
    (total, child) => total + child.sessions.length + countDescendantSessions(child),
    0,
  );
}
