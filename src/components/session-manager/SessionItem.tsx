import type { MouseEvent } from 'react';

import type { SavedSession } from '../../types/session';

interface SessionItemProps {
  session: SavedSession;
  depth: number;
  isActive: boolean;
  onOpenSession: (session: SavedSession) => void;
  onContextMenu: (event: MouseEvent, session: SavedSession) => void;
}

export function SessionItem({
  session,
  depth,
  isActive,
  onOpenSession,
  onContextMenu,
}: SessionItemProps) {
  const paddingLeft = 10 + depth * 16;

  return (
    <button
      type="button"
      role="treeitem"
      aria-selected={isActive}
      data-tree-kind="session"
      data-tree-id={session.id}
      className={`tree-row session-row${isActive ? ' session-row--active' : ''}`}
      style={{ paddingLeft }}
      onClick={() => onOpenSession(session)}
      onContextMenu={(event) => onContextMenu(event, session)}
      title={`Click to open & connect to ${session.name} (${session.host}:${session.port})`}
    >
      <span
        className="session-status-dot"
        data-status={isActive ? 'connected' : 'disconnected'}
        aria-hidden="true"
      />
      <span className="session-row__body">
        <span className="session-row__name">{session.name}</span>
        <span className="session-row__meta">
          {session.host}:{session.port}
        </span>
      </span>
      <span className="sr-only">Click to open and connect</span>
    </button>
  );
}
