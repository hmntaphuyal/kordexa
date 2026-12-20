import type { ITheme } from '@xterm/xterm';

function readToken(styles: CSSStyleDeclaration, token: string, fallback: string): string {
  const value = styles.getPropertyValue(token).trim();
  return value || fallback;
}

export interface SearchDecorationColors {
  matchBackground: string;
  matchBorder: string;
  matchOverviewRuler: string;
  activeMatchBackground: string;
  activeMatchBorder: string;
  activeMatchColorOverviewRuler: string;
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
    matchBackground: token('--search-match-bg', '#174d40'),
    matchBorder: token('--search-match-border', '#2f8f76'),
    matchOverviewRuler: token('--search-match-overview', '#2f8f76'),
    activeMatchBackground: token('--search-active-match-bg', '#0f7a63'),
    activeMatchBorder: token('--search-active-match-border', '#00d6a3'),
    activeMatchColorOverviewRuler: token('--search-active-match-overview', '#00d6a3'),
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
    background: token('--terminal-bg', '#000000'),
    foreground: token('--terminal-fg', '#dbe7e3'),
    cursor: token('--terminal-cursor', '#00d6a3'),
    cursorAccent: token('--terminal-cursor-accent', '#000000'),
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
