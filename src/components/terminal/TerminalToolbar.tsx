import { connectionStatusLabel, formatProtocol } from '../../services/sessionFormat';
import { shortcut } from '../../services/platform';
import type { TerminalTab } from '../../types/terminal';
import { PlugIcon, RefreshIcon, SearchIcon, UnplugIcon } from '../common/icons';

interface TerminalToolbarProps {
  activeTab: TerminalTab | null;
  onConnect: (tabId: string) => void;
  onReconnect: (tabId: string) => void;
  onDisconnect: (tabId: string) => void;
  onFind: () => void;
}

export function TerminalToolbar({
  activeTab,
  onConnect,
  onReconnect,
  onDisconnect,
  onFind,
}: TerminalToolbarProps) {
  const supported = activeTab?.supported ?? false;
  const status = activeTab?.status ?? 'disconnected';
  const activeConnection = status === 'connected' || status === 'connecting';
  const canConnect = Boolean(activeTab) && supported && !activeConnection;
  const canDisconnect = Boolean(activeTab) && activeConnection;

  let statusText = 'No active terminal';
  if (activeTab) {
    statusText = supported
      ? connectionStatusLabel(status, Boolean(activeTab.statusMessage))
      : 'Unsupported protocol';
  }

  return (
    <div className="terminal-toolbar" role="toolbar" aria-label="Terminal toolbar">
      <div className="terminal-toolbar__actions">
        <button
          type="button"
          className="button button--sm"
          disabled={!canConnect}
          onClick={() => activeTab && onConnect(activeTab.id)}
          title={`Connect (${shortcut('Shift+C')})`}
        >
          <PlugIcon size={15} />
          Connect
        </button>
        <button
          type="button"
          className="button button--sm"
          disabled={!canConnect}
          onClick={() => activeTab && onReconnect(activeTab.id)}
          title={
            canConnect
              ? 'Reconnect to this host immediately'
              : 'Reconnect is available when the session is disconnected or has an error'
          }
        >
          <RefreshIcon size={15} />
          Reconnect
        </button>
        <button
          type="button"
          className="button button--sm"
          disabled={!canDisconnect}
          onClick={() => activeTab && onDisconnect(activeTab.id)}
          title={`Disconnect (${shortcut('Shift+D')})`}
        >
          <UnplugIcon size={15} />
          Disconnect
        </button>
        <span className="toolbar-separator" aria-hidden="true" />
        <button
          type="button"
          className="icon-button icon-button--sm"
          disabled={!activeTab}
          onClick={onFind}
          aria-label="Find in terminal"
          title={`Find in terminal (${shortcut('F')})`}
        >
          <SearchIcon size={16} />
        </button>
      </div>

      <div className="terminal-toolbar__meta">
        {activeTab ? (
          <>
            {activeTab.kind === 'temporary' ? (
              <span className="meta-chip meta-chip--temporary" title="Temporary connection — not saved">
                Temporary
              </span>
            ) : null}
            {!activeTab.supported ? (
              <span className="meta-chip meta-chip--unsupported" title="Protocol not supported">
                Unsupported
              </span>
            ) : null}
            <span className="terminal-toolbar__protocol" title={activeTab.statusMessage ?? statusText}>
              {formatProtocol(activeTab.protocol)} · {activeTab.host}:{activeTab.port}
            </span>
            <span className="connection-badge" data-status={status} title={statusText}>
              <span className="connection-badge__dot" aria-hidden="true" />
              {statusText}
            </span>
          </>
        ) : (
          <span className="terminal-toolbar__idle">No active terminal</span>
        )}
      </div>
    </div>
  );
}
