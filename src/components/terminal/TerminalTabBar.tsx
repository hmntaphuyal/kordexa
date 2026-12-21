import { useCallback, useState } from 'react';
import type { DragEvent, MouseEvent as ReactMouseEvent } from 'react';

import type { TerminalTab } from '../../types/terminal';
import { connectionStatusLabel } from '../../services/sessionFormat';
import { ContextMenu } from '../common/ContextMenu';
import type { ContextMenuItem } from '../common/ContextMenu';
import { PlusIcon, TrashIcon, XIcon } from '../common/icons';

interface TerminalTabBarProps {
  tabs: TerminalTab[];
  activeTabId: string | null;
  onSelect: (tabId: string) => void;
  onClose: (tabId: string) => void;
  onCloseTabs: (tabIds: string[]) => void;
  onReorder: (tabId: string, targetId: string) => void;
  onNew: () => void;
}

interface TabMenuState {
  x: number;
  y: number;
  tabId: string | null;
}

const isDisconnected = (tab: TerminalTab) =>
  !tab.supported || tab.status === 'disconnected' || tab.status === 'error';

export function TerminalTabBar({
  tabs,
  activeTabId,
  onSelect,
  onClose,
  onCloseTabs,
  onReorder,
  onNew,
}: TerminalTabBarProps) {
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dropTargetId, setDropTargetId] = useState<string | null>(null);
  const [menu, setMenu] = useState<TabMenuState | null>(null);

  const closeMenu = useCallback(() => setMenu(null), []);

  const handleDragStart = (event: DragEvent<HTMLDivElement>, tabId: string) => {
    setDraggingId(tabId);
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', tabId);
  };

  const handleDragOver = (event: DragEvent<HTMLDivElement>, tabId: string) => {
    if (!draggingId || draggingId === tabId) {
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect = 'move';
    if (dropTargetId !== tabId) {
      setDropTargetId(tabId);
    }
  };

  const handleDrop = (event: DragEvent<HTMLDivElement>, tabId: string) => {
    event.preventDefault();
    const sourceId = draggingId ?? event.dataTransfer.getData('text/plain');
    if (sourceId && sourceId !== tabId) {
      onReorder(sourceId, tabId);
    }
    setDraggingId(null);
    setDropTargetId(null);
  };

  const handleDragEnd = () => {
    setDraggingId(null);
    setDropTargetId(null);
  };

  const openTabMenu = (event: ReactMouseEvent<HTMLDivElement>, tab: TerminalTab) => {
    event.preventDefault();
    event.stopPropagation();
    if (tab.id !== activeTabId) {
      onSelect(tab.id);
    }
    setMenu({ x: event.clientX, y: event.clientY, tabId: tab.id });
  };

  const openBarMenu = (event: ReactMouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    setMenu({ x: event.clientX, y: event.clientY, tabId: activeTabId });
  };

  const menuTab = menu?.tabId ? tabs.find((tab) => tab.id === menu.tabId) ?? null : null;
  const disconnectedIds = tabs.filter(isDisconnected).map((tab) => tab.id);

  let menuItems: ContextMenuItem[] | null = null;
  if (menu) {
    menuItems = [];
    if (menuTab) {
      menuItems.push({
        label: 'Close selected tab',
        icon: <XIcon size={14} />,
        onClick: () => onClose(menuTab.id),
      });
    }
    menuItems.push(
      {
        label: 'Close all disconnected tabs',
        icon: <TrashIcon size={14} />,
        disabled: disconnectedIds.length === 0,
        dividerBefore: Boolean(menuTab),
        onClick: () => onCloseTabs(disconnectedIds),
      },
      {
        label: 'Close all tabs',
        icon: <TrashIcon size={14} />,
        danger: true,
        disabled: tabs.length === 0,
        onClick: () => onCloseTabs(tabs.map((tab) => tab.id)),
      },
    );
  }

  return (
    <div className="terminal-tabbar" onContextMenu={openBarMenu}>
      <div className="terminal-tabbar__tabs" role="tablist" aria-label="Terminal tabs">
        {tabs.length === 0 ? (
          <span className="terminal-tabbar__empty">No open terminals</span>
        ) : (
          tabs.map((tab) => {
            const active = tab.id === activeTabId;
            const state = !tab.supported ? 'unsupported' : tab.status;
            const statusLabel = !tab.supported
              ? `${tab.protocol.toUpperCase()} unsupported`
              : connectionStatusLabel(tab.status, Boolean(tab.statusMessage));
            const inactive = isDisconnected(tab);
            return (
              <div
                key={tab.id}
                className={`terminal-tab${active ? ' terminal-tab--active' : ''}${
                  dropTargetId === tab.id ? ' terminal-tab--drop' : ''
                }${draggingId === tab.id ? ' terminal-tab--dragging' : ''}${
                  inactive ? ' terminal-tab--disconnected' : ''
                }`}
                data-kind={tab.kind}
                data-status={state}
                draggable
                onContextMenu={(event) => openTabMenu(event, tab)}
                onDragStart={(event) => handleDragStart(event, tab.id)}
                onDragOver={(event) => handleDragOver(event, tab.id)}
                onDrop={(event) => handleDrop(event, tab.id)}
                onDragLeave={() => {
                  if (dropTargetId === tab.id) {
                    setDropTargetId(null);
                  }
                }}
                onDragEnd={handleDragEnd}
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={active}
                  className="terminal-tab__select"
                  onClick={() => onSelect(tab.id)}
                  onAuxClick={(event: ReactMouseEvent<HTMLButtonElement>) => {
                    if (event.button === 1) {
                      event.preventDefault();
                      onClose(tab.id);
                    }
                  }}
                  title={`${tab.title}${tab.kind === 'temporary' ? ' (temporary)' : ''} — ${statusLabel}`}
                >
                  <span className="terminal-tab__dot" data-state={state} aria-hidden="true" />
                  <span className="terminal-tab__title">{tab.title}</span>
                  {tab.kind === 'temporary' ? (
                    <span className="terminal-tab__badge" title="Temporary — not saved">
                      TEMP
                    </span>
                  ) : null}
                  {!tab.supported ? (
                    <span className="terminal-tab__badge terminal-tab__badge--unsupported">
                      N/A
                    </span>
                  ) : null}
                </button>
                <button
                  type="button"
                  className="terminal-tab__close"
                  aria-label={`Close ${tab.title}`}
                  title="Close tab"
                  onClick={() => onClose(tab.id)}
                >
                  <XIcon size={14} />
                </button>
              </div>
            );
          })
        )}
      </div>
      <button
        type="button"
        className="icon-button icon-button--sm terminal-tabbar__new"
        onClick={onNew}
        aria-label="Add a new session"
        title="New session"
      >
        <PlusIcon size={17} />
      </button>
      {menu && menuItems ? (
        <ContextMenu x={menu.x} y={menu.y} items={menuItems} onClose={closeMenu} />
      ) : null}
    </div>
  );
}
