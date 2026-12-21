import { connectionStatusLabel, formatProtocol } from '../../services/sessionFormat';
import type { TerminalTab } from '../../types/terminal';

interface TerminalBannerProps {
  tab: TerminalTab;
  version: string;
}

/**
 * Persistent terminal identity banner. Status is rendered reactively outside
 * the xterm buffer so connection-state updates never interfere with remote
 * prompts or command output.
 */
export function TerminalBanner({ tab, version }: TerminalBannerProps) {
  const protocol = formatProtocol(tab.protocol);
  const target = tab.host ? `${tab.host}:${tab.port}` : 'No host configured';
  const statusLabel = !tab.supported
    ? 'Unsupported protocol'
    : connectionStatusLabel(tab.status, Boolean(tab.statusMessage));

  return (
    <div className="terminal-banner" role="status" aria-live="polite">
      <div className="terminal-banner__title">
        <span className="terminal-banner__brand">KORDEXA TERMINAL</span>{' '}
        <span className="terminal-banner__version">v{version}</span>
      </div>
      <div className="terminal-banner__rule" aria-hidden="true">
        ────────────────────────────────────────────────────────────
      </div>
      <div className="terminal-banner__meta">
        <span className="terminal-banner__label">Session</span>
        <span className="terminal-banner__value">{tab.title}</span>
        <span className="terminal-banner__label">Target</span>
        <span className="terminal-banner__value">{target}</span>
        <span className="terminal-banner__label">Protocol</span>
        <span className="terminal-banner__value">{protocol}</span>
        <span className="terminal-banner__label">Status</span>
        <span
          className="terminal-banner__value terminal-banner__status"
          data-status={!tab.supported ? 'unsupported' : tab.status}
          title={tab.statusMessage ?? statusLabel}
        >
          {statusLabel}
        </span>
      </div>
    </div>
  );
}
