import type { Theme } from '../../types/theme';
import { BrandLogo } from '../branding/BrandLogo';
import { KeyIcon, PanelLeftIcon, PlusIcon, RefreshIcon, SettingsIcon } from '../common/icons';
import { ThemeToggle } from '../settings/ThemeToggle';

interface AppHeaderProps {
  theme: Theme;
  onToggleTheme: () => void;
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  onNewSession: () => void;
  onOpenTacacs: () => void;
  onOpenSync: () => void;
  settingsOpen: boolean;
  onOpenSettings: () => void;
}

export function AppHeader({
  theme,
  onToggleTheme,
  sidebarCollapsed,
  onToggleSidebar,
  onNewSession,
  onOpenTacacs,
  onOpenSync,
  settingsOpen,
  onOpenSettings,
}: AppHeaderProps) {
  const sidebarLabel = sidebarCollapsed ? 'Show sidebar' : 'Hide sidebar';

  return (
    <header className="app-header">
      <div className="app-header__left">
        <button
          type="button"
          className="icon-button"
          onClick={onToggleSidebar}
          aria-label={sidebarLabel}
          aria-pressed={!sidebarCollapsed}
          title={sidebarLabel}
        >
          <PanelLeftIcon size={16} />
        </button>

        <div className="app-header__brand">
          <BrandLogo theme={theme} />
          <span className="app-header__divider" aria-hidden="true" />
          <span className="app-header__product">Network Terminal &amp; Management</span>
        </div>
      </div>

      <div className="app-header__actions">
        <button
          type="button"
          className="button button--ghost button--sm app-header__new"
          onClick={onNewSession}
          title="Add a saved session"
        >
          <PlusIcon size={14} />
          <span>New session</span>
        </button>

        <button
          type="button"
          className="icon-button"
          onClick={onOpenTacacs}
          aria-label="TACACS credentials"
          title="TACACS & saved credentials"
        >
          <KeyIcon size={16} />
        </button>

        <button
          type="button"
          className="icon-button"
          onClick={onOpenSync}
          aria-label="Global Configuration Sync"
          title="Global Configuration Sync"
        >
          <RefreshIcon size={16} />
        </button>

        <span className="app-header__divider" aria-hidden="true" />

        <ThemeToggle theme={theme} onToggle={onToggleTheme} />

        <button
          type="button"
          className={`icon-button${settingsOpen ? ' icon-button--active' : ''}`}
          onClick={onOpenSettings}
          aria-label="Settings"
          aria-expanded={settingsOpen}
          aria-controls="settings-panel"
          title="Settings"
        >
          <SettingsIcon size={16} />
        </button>
      </div>
    </header>
  );
}
