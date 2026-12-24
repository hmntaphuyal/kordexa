import type { ITheme } from '@xterm/xterm';

function readToken(styles: CSSStyleDeclaration, token: string, fallback: string): string {
  const value = styles.getPropertyValue(token).trim();
  return value || fallback;
}

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;

function readHexToken(
  styles: CSSStyleDeclaration,
  token: string,
  fallback: string,
): string {
  const value = readToken(styles, token, fallback);
  return HEX_COLOR.test(value) ? value : fallback;
}

export interface SearchDecorationColors {
  matchBackground: string;
  matchBorder: string;
  matchOverviewRuler: string;
  activeMatchBackground: string;
  activeMatchBorder: string;
  activeMatchColorOverviewRuler: string;
}

/** Semantic terminal colours derived from the active CSS theme. */
export interface SemanticColors {
  interface: string;
  address: string;
  mac: string;
  protocol: string;
  up: string;
  down: string;
  warning: string;
  error: string;
  speed: string;
}

/**
 * Reads search highlight colours from the active CSS theme. The xterm search
 * decoration API requires solid colours for backgrounds and borders.
 */
export function readSearchDecorations(
  root: HTMLElement = document.documentElement,
): SearchDecorationColors {
  const styles = getComputedStyle(root);
  const token = (name: string, fallback: string) => readToken(styles, name, fallback);

  return {
    matchBackground: token('--search-match-bg', '#143c34'),
    matchBorder: token('--search-match-border', '#1f7a66'),
    matchOverviewRuler: token('--search-match-overview', '#1f7a66'),
    activeMatchBackground: token('--search-active-match-bg', '#0e6b59'),
    activeMatchBorder: token('--search-active-match-border', '#00d6a3'),
    activeMatchColorOverviewRuler: token('--search-active-match-overview', '#00d6a3'),
  };
}

/**
 * Reads strictly #RRGGBB semantic colours for xterm decorations. Invalid or
 * non-hex theme values fall back to the Kordexa Dark palette so decorations
 * can never break terminal rendering.
 */
export function readSemanticColors(
  root: HTMLElement = document.documentElement,
): SemanticColors {
  const styles = getComputedStyle(root);
  const token = (name: string, fallback: string) =>
    readHexToken(styles, name, fallback);

  return {
    interface: token('--semantic-interface', '#5ad9e6'),
    address: token('--semantic-address', '#7bbcff'),
    mac: token('--semantic-mac', '#d68cff'),
    protocol: token('--semantic-protocol', '#f2c14e'),
    up: token('--semantic-up', '#3ee6bd'),
    down: token('--semantic-down', '#ff8f8f'),
    warning: token('--semantic-warning', '#ffd978'),
    error: token('--semantic-error', '#ff8f8f'),
    speed: token('--semantic-speed', '#b9a7ff'),
  };
}

/**
 * Builds an xterm.js palette from the active CSS theme variables so terminal
 * colours always follow the application theme without duplicating values.
 */
export function readTerminalTheme(root: HTMLElement = document.documentElement): ITheme {
  const styles = getComputedStyle(root);
  const token = (name: string, fallback: string) => readToken(styles, name, fallback);

  return {
    background: token('--terminal-bg', '#0b0f0e'),
    foreground: token('--terminal-fg', '#d7e2df'),
    cursor: token('--terminal-cursor', '#00d6a3'),
    cursorAccent: token('--terminal-cursor-accent', '#0b0f0e'),
    selectionBackground: token('--terminal-selection', 'rgba(0, 214, 163, 0.28)'),
    black: token('--ansi-black', '#2a322f'),
    red: token('--ansi-red', '#ff6b6b'),
    green: token('--ansi-green', '#00d6a3'),
    yellow: token('--ansi-yellow', '#f2c14e'),
    blue: token('--ansi-blue', '#5aa7ff'),
    magenta: token('--ansi-magenta', '#d68cff'),
    cyan: token('--ansi-cyan', '#5ad9e6'),
    white: token('--ansi-white', '#e8f0ed'),
    brightBlack: token('--ansi-bright-black', '#68756f'),
    brightRed: token('--ansi-bright-red', '#ff8f8f'),
    brightGreen: token('--ansi-bright-green', '#3ee6bd'),
    brightYellow: token('--ansi-bright-yellow', '#ffd978'),
    brightBlue: token('--ansi-bright-blue', '#7bbcff'),
    brightMagenta: token('--ansi-bright-magenta', '#e3a9ff'),
    brightCyan: token('--ansi-bright-cyan', '#82e6f0'),
    brightWhite: token('--ansi-bright-white', '#ffffff'),
  };
}
