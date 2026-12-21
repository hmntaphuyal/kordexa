import type { ConnectionStatus } from '../types/terminal';

export function formatProtocol(protocol: string): string {
  switch (protocol.toLowerCase()) {
    case 'telnet':
      return 'Telnet';
    case 'ssh2':
      return 'SSH2';
    case 'serial':
      return 'Serial';
    case 'local-shell':
      return 'Local Shell';
    default:
      return protocol || 'Unknown';
  }
}

export function connectionStatusLabel(
  status: ConnectionStatus,
  wasConnectedOrDisconnected = false,
): string {
  switch (status) {
    case 'connected':
      return 'Connected';
    case 'connecting':
      return 'Connecting';
    case 'error':
      return 'Connection error';
    default:
      return wasConnectedOrDisconnected ? 'Disconnected' : 'Not connected';
  }
}
