import { connectionStatusLabel, formatProtocol } from '../../services/sessionFormat';
import type { AppInfo } from '../../types/app';
import type { TerminalTab } from '../../types/terminal';
import { InfoIcon, WarningIcon } from '../common/icons';

interface StatusBarProps {
  info: AppInfo | null;
  activeTab: TerminalTab | null;
  terminalSize: { cols: number; rows: number } | null;
  onOpenAbout: () => void;
}

export function StatusBar({ info, activeTab, terminalSize, onOpenAbout }: StatusBarProps) {
  const version = info?.version ?? import.meta.env.VITE_APP_VERSION;
  const sessionLabel = activeTab
    ? `${activeTab.title} · ${activeTab.host}:${activeTab.port}`
    : 'No active terminal';

  const supported = activeTab?.supported ?? true;
  const status = activeTab ? (supported ? activeTab.status : 'unsupported') : 'disconnected';
  const statusText = activeTab
    ? supported
      ? connectionStatusLabel(activeTab.status, Boolean(activeTab.statusMessage))
      : 'Unsupported protocol'
    : 'Not connected';
  const protocolText = activeTab ? formatProtocol(activeTab.protocol) : 'Telnet';
  const encodingText = activeTab ? activeTab.encoding ?? 'Default' : 'Default';
  const sizeText = terminalSize ? `${terminalSize.cols}×${terminalSize.rows}` : '—';

  return (
    <footer className="status-bar" aria-label="Application status">
      <div className="status-bar__group status-bar__group--left">
        <span
          className="status-bar__item status-bar__connection"
          data-status={status}
          title={activeTab?.statusMessage ?? statusText}
        >
          <span className="status-bar__dot" data-status={status} aria-hidden="true" />
          {statusText}
        </span>
        <span className="status-bar__divider" aria-hidden="true" />
        <span className="status-bar__item status-bar__session" title={sessionLabel}>
          {sessionLabel}
        </span>
        <span className="status-bar__divider" aria-hidden="true" />
        <span className="status-bar__item" title="Session protocol">
          {protocolText}
        </span>
        <span className="status-bar__divider" aria-hidden="true" />
        <span className="status-bar__item" title="Session encoding metadata">
          {encodingText}
        </span>
        <span className="status-bar__divider" aria-hidden="true" />
        <span className="status-bar__item status-bar__size" title="Terminal size (columns × rows)">
          {sizeText}
        </span>
      </div>

      <div className="status-bar__group status-bar__group--right">
        <span
          className="status-bar__item status-bar__warning"
          title="Telnet is unencrypted. Credentials and terminal traffic are not protected."
          aria-label="Telnet is unencrypted"
        >
          <WarningIcon size={14} />
        </span>
        <span className="status-bar__divider" aria-hidden="true" />
        <button
          type="button"
          className="status-bar__about"
          onClick={onOpenAbout}
          aria-label="About Kordexa"
          title="About Kordexa & Developer"
        >
          <InfoIcon size={14} />
        </button>
        <span className="status-bar__divider" aria-hidden="true" />
        <span className="status-bar__item">v{version}</span>
      </div>
    </footer>
  );
}
