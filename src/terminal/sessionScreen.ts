import type { TerminalTab } from '../types/terminal';
import { formatProtocol } from '../services/sessionFormat';

const ESC = '\u001b[';

const RESET = `${ESC}0m`;
const BOLD = `${ESC}1m`;
const DIM = `${ESC}2m`;
const BRAND = `${ESC}1;32m`;
const CYAN = `${ESC}36m`;
const YELLOW = `${ESC}33m`;
const RED = `${ESC}31m`;

/**
 * Initial local terminal content for an opened tab. No network connection is
 * created and no fictional command output is shown.
 */
export function buildSessionScreen(tab: TerminalTab, version: string): string {
  const protocol = formatProtocol(tab.protocol);
  const target = tab.host ? `${tab.host}:${tab.port}` : 'No host configured';
  const lines: string[] = [
    '',
    `  ${BRAND}KORDEXA TERMINAL${RESET} ${DIM}v${version}${RESET}`,
    `  ${DIM}────────────────────────────────────────────────────────────${RESET}`,
    '',
    `  ${CYAN}${tab.kind === 'temporary' ? 'Temporary' : 'Session'}${RESET}   ${tab.title}`,
    `  ${CYAN}Target${RESET}    ${target}`,
    `  ${CYAN}Protocol${RESET}  ${protocol}`,
    `  ${CYAN}Status${RESET}    ${YELLOW}${BOLD}Not connected${RESET}`,
    '',
  ];

  if (!tab.supported) {
    lines.push(
      `  ${RED}${BOLD}This protocol is not supported.${RESET}`,
      `  Saved ${protocol} settings are preserved, but the session cannot be`,
      '  connected until that protocol is implemented. It will not be silently',
      '  converted to Telnet.',
      '',
    );
  } else {
    lines.push(
      '  No network connection has been opened yet. Use Connect in the toolbar',
      '  to start a Telnet session. Saved sessions and Quick Connect connect',
      '  immediately. Telnet is unencrypted: traffic and credentials are sent in',
      '  clear text and can be read or modified on the network path.',
      '',
    );
  }

  if (tab.kind === 'temporary') {
    lines.push(
      `  ${DIM}This temporary session is not saved to SQLite. Closing this tab discards${RESET}`,
      `  ${DIM}its configuration and any password entered for it.${RESET}`,
      '',
    );
  }

  return lines.join('\r\n');
}
