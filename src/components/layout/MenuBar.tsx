import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';

import { MOD_KEY, shortcut } from '../../services/platform';
import { isDarkTheme, type Theme } from '../../types/theme';
import {
  BoltIcon,
  KeyIcon,
  PanelLeftIcon,
  PlusIcon,
  RefreshIcon,
  SettingsIcon,
} from '../common/icons';
import { ThemeToggle } from '../settings/ThemeToggle';

interface MenuItem {
  label: string;
  shortcut?: string;
  onSelect: () => void;
  disabled?: boolean;
  checked?: boolean;
  dividerBefore?: boolean;
}

interface MenuDefinition {
  id: string;
  label: string;
  items: MenuItem[];
}

interface MenuBarProps {
  theme: Theme;
  sidebarCollapsed: boolean;
  notesOpen: boolean;
  hasActiveTab: boolean;
  canConnect: boolean;
  canDisconnect: boolean;
  onToggleSidebar: () => void;
  onToggleNotes: () => void;
  onNewSession: () => void;
  onQuickConnect: () => void;
  onOpenSettings: () => void;
  onOpenTacacs: () => void;
  onImportTacacs: () => void;
  onOpenSync: () => void;
  onOpenAbout: () => void;
  onToggleTheme: () => void;
  onFind: () => void;
  onConnect: () => void;
  onDisconnect: () => void;
  onCloseTab: () => void;
  onNextTab: () => void;
  onPreviousTab: () => void;
  onIncreaseFontSize: () => void;
  onDecreaseFontSize: () => void;
  onIncreaseUiScale: () => void;
  onDecreaseUiScale: () => void;
  onResetUiScale: () => void;
  onResetLayout: () => void;
}

export function MenuBar({
  theme,
  sidebarCollapsed,
  notesOpen,
  hasActiveTab,
  canConnect,
  canDisconnect,
  onToggleSidebar,
  onToggleNotes,
  onNewSession,
  onQuickConnect,
  onOpenSettings,
  onOpenTacacs,
  onImportTacacs,
  onOpenSync,
  onOpenAbout,
  onToggleTheme,
  onFind,
  onConnect,
  onDisconnect,
  onCloseTab,
  onNextTab,
  onPreviousTab,
  onIncreaseFontSize,
  onDecreaseFontSize,
  onIncreaseUiScale,
  onDecreaseUiScale,
  onResetUiScale,
  onResetLayout,
}: MenuBarProps) {
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const barRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!openMenu) {
      return;
    }
    const handlePointerDown = (event: PointerEvent) => {
      if (barRef.current && !barRef.current.contains(event.target as Node)) {
        setOpenMenu(null);
      }
    };
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpenMenu(null);
      }
    };
    window.addEventListener('pointerdown', handlePointerDown, true);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('pointerdown', handlePointerDown, true);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [openMenu]);

  const menus: MenuDefinition[] = [
    {
      id: 'file',
      label: 'File',
      items: [
        { label: 'New Session…', shortcut: shortcut('N'), onSelect: onNewSession },
        {
          label: 'Quick Connect…',
          shortcut: shortcut('Shift+O'),
          onSelect: onQuickConnect,
        },
        {
          label: 'Settings…',
          shortcut: shortcut(','),
          onSelect: onOpenSettings,
          dividerBefore: true,
        },
      ],
    },
    {
      id: 'edit',
      label: 'Edit',
      items: [
        { label: 'Find in Terminal…', shortcut: shortcut('F'), onSelect: onFind },
        {
          label: 'Increase Terminal Font Size',
          shortcut: shortcut('+'),
          onSelect: onIncreaseFontSize,
        },
        {
          label: 'Decrease Terminal Font Size',
          shortcut: shortcut('-'),
          onSelect: onDecreaseFontSize,
        },
      ],
    },
    {
      id: 'view',
      label: 'View',
      items: [
        {
          label: 'Toggle Sidebar',
          shortcut: shortcut('B'),
          onSelect: onToggleSidebar,
          checked: !sidebarCollapsed,
        },
        {
          label: 'Toggle Notes Panel',
          shortcut: shortcut('J'),
          onSelect: onToggleNotes,
          checked: notesOpen,
        },
        {
          label: 'Zoom In',
          shortcut: `${MOD_KEY}+Shift+=`,
          onSelect: onIncreaseUiScale,
          dividerBefore: true,
        },
        {
          label: 'Zoom Out',
          shortcut: `${MOD_KEY}+Shift+-`,
          onSelect: onDecreaseUiScale,
        },
        {
          label: 'Reset Zoom (100%)',
          shortcut: `${MOD_KEY}+Shift+0`,
          onSelect: onResetUiScale,
        },
        {
          label: 'Reset Layout',
          onSelect: onResetLayout,
          dividerBefore: true,
        },
        {
          label: isDarkTheme(theme) ? 'Use Kordexa Light Theme' : 'Use Kordexa Dark Theme',
          onSelect: onToggleTheme,
          dividerBefore: true,
        },
      ],
    },
    {
      id: 'session',
      label: 'Session',
      items: [
        {
          label: 'Connect',
          shortcut: shortcut('Shift+C'),
          onSelect: onConnect,
          disabled: !canConnect,
        },
        {
          label: 'Disconnect',
          shortcut: shortcut('Shift+D'),
          onSelect: onDisconnect,
          disabled: !canDisconnect,
        },
        {
          label: 'Reconnect',
          onSelect: onConnect,
          disabled: !canConnect,
        },
        {
          label: 'Close Tab',
          shortcut: shortcut('W'),
          onSelect: onCloseTab,
          disabled: !hasActiveTab,
          dividerBefore: true,
        },
        {
          label: 'Next Tab',
          shortcut: `${MOD_KEY}+Tab`,
          onSelect: onNextTab,
          disabled: !hasActiveTab,
        },
        {
          label: 'Previous Tab',
          shortcut: `${MOD_KEY}+Shift+Tab`,
          onSelect: onPreviousTab,
          disabled: !hasActiveTab,
        },
      ],
    },
    {
      id: 'tools',
      label: 'Tools',
      items: [
        { label: 'TACACS Button Manager…', onSelect: onOpenTacacs },
        { label: 'Import TACACS…', onSelect: onImportTacacs },
        { label: 'Global Configuration Sync…', onSelect: onOpenSync },
      ],
    },
    {
      id: 'help',
      label: 'Help',
      items: [{ label: 'About Kordexa', onSelect: onOpenAbout }],
    },
  ];

  const handleMenuKeyDown = (
    event: ReactKeyboardEvent<HTMLElement>,
    menuId: string,
  ) => {
    if (event.key === 'ArrowDown' || event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      setOpenMenu(menuId);
      window.requestAnimationFrame(() => {
        barRef.current
          ?.querySelector<HTMLButtonElement>(
            `[data-menu="${menuId}"] .menubar__dropdown .menubar__item:not(:disabled)`,
          )
          ?.focus();
      });
    } else if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
      event.preventDefault();
      const index = menus.findIndex((menu) => menu.id === menuId);
      const delta = event.key === 'ArrowRight' ? 1 : -1;
      const next = menus[(index + delta + menus.length) % menus.length];
      if (!next) {
        return;
      }
      setOpenMenu(next.id);
      window.requestAnimationFrame(() => {
        barRef.current?.querySelector<HTMLButtonElement>(`[data-menu="${next.id}"] > button`)?.focus();
      });
    } else if (event.key === 'Escape') {
      setOpenMenu(null);
    }
  };

  return (
    <div className="menubar" role="menubar" aria-label="Application menu" ref={barRef}>
      <div className="menubar__left">
        <img
          className="menubar__mark"
          src={`${import.meta.env.BASE_URL}assets/branding/kordexa-icon.svg`}
          alt=""
          draggable={false}
        />
        {menus.map((menu) => (
          <div
            key={menu.id}
            className={`menubar__menu${openMenu === menu.id ? ' menubar__menu--open' : ''}`}
            data-menu={menu.id}
            onMouseEnter={() => {
              if (openMenu) {
                setOpenMenu(menu.id);
              }
            }}
          >
            <button
              type="button"
              className="menubar__trigger"
              aria-haspopup="menu"
              aria-expanded={openMenu === menu.id}
              onClick={() => setOpenMenu((current) => (current === menu.id ? null : menu.id))}
              onKeyDown={(event) => handleMenuKeyDown(event, menu.id)}
            >
              {menu.label}
            </button>
            {openMenu === menu.id ? (
              <div className="menubar__dropdown" role="menu" aria-label={menu.label}>
                {menu.items.map((item) => (
                  <div key={`${menu.id}-${item.label}`}>
                    {item.dividerBefore ? <div className="menubar__divider" role="separator" /> : null}
                    <button
                      type="button"
                      role="menuitem"
                      className="menubar__item"
                      disabled={item.disabled}
                      onClick={() => {
                        setOpenMenu(null);
                        item.onSelect();
                      }}
                      onKeyDown={(event) => {
                        if (event.key === 'Escape') {
                          setOpenMenu(null);
                        }
                      }}
                    >
                      <span className="menubar__check" aria-hidden="true">
                        {item.checked ? '✓' : ''}
                      </span>
                      <span className="menubar__item-label">{item.label}</span>
                      {item.shortcut ? (
                        <span className="menubar__shortcut">{item.shortcut}</span>
                      ) : null}
                    </button>
                  </div>
                ))}
              </div>
            ) : null}
          </div>
        ))}
      </div>

      <div className="menubar__actions">
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={onNewSession}
          aria-label="New session"
          title={`New session (${shortcut('N')})`}
        >
          <PlusIcon size={17} />
        </button>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={onQuickConnect}
          aria-label="Quick temporary connection"
          title={`Quick Connect (${shortcut('Shift+O')})`}
        >
          <BoltIcon size={17} />
        </button>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={onOpenTacacs}
          aria-label="TACACS credentials"
          title="TACACS & saved credentials"
        >
          <KeyIcon size={17} />
        </button>
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={onOpenSync}
          aria-label="Global Configuration Sync"
          title="Global Configuration Sync"
        >
          <RefreshIcon size={17} />
        </button>
        <span className="menubar__separator" aria-hidden="true" />
        <ThemeToggle theme={theme} onToggle={onToggleTheme} />
        <button
          type="button"
          className="icon-button icon-button--sm"
          onClick={onOpenSettings}
          aria-label="Settings"
          title={`Settings (${shortcut(',')})`}
        >
          <SettingsIcon size={17} />
        </button>
        <button
          type="button"
          className={`icon-button icon-button--sm${sidebarCollapsed ? '' : ' icon-button--active'}`}
          onClick={onToggleSidebar}
          aria-label={sidebarCollapsed ? 'Show sidebar' : 'Hide sidebar'}
          aria-pressed={!sidebarCollapsed}
          title={`${sidebarCollapsed ? 'Show' : 'Hide'} sidebar (${shortcut('B')})`}
        >
          <PanelLeftIcon size={17} />
        </button>
      </div>
    </div>
  );
}
