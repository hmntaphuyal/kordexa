import type { Terminal } from '@xterm/xterm';
import type { SearchAddon } from '@xterm/addon-search';

export type ConnectionStatus = 'disconnected' | 'connecting' | 'connected' | 'error';

export type TerminalTabKind = 'session' | 'temporary';

/**
 * A terminal tab. Saved-session tabs are keyed by session id; temporary tabs
 * have a unique `temp-...` id and are never persisted to SQLite.
 */
export interface TerminalTab {
  id: string;
  title: string;
  kind: TerminalTabKind;
  sessionId: string | null;
  host: string;
  port: number;
  protocol: string;
  supported: boolean;
  encoding: string | null;
  status: ConnectionStatus;
  statusMessage: string | null;
  remoteAddress: string | null;
  connectionId: string | null;
}

/**
 * Imperative xterm resources registered by a mounted TerminalView. Terminal
 * output and buffers stay outside React state.
 */
export interface TerminalHandle {
  terminal: Terminal;
  search: SearchAddon;
  fit: () => { cols: number; rows: number } | null;
  focus: () => void;
}

export interface TelnetOutputEvent {
  type: 'output';
  connectionId: string;
  data: string;
}

export interface TelnetStateEvent {
  type: 'state';
  connectionId: string;
  status: ConnectionStatus;
  message: string | null;
  remoteAddress: string | null;
}

export type TelnetEvent = TelnetOutputEvent | TelnetStateEvent;
