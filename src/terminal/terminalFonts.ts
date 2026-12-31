/**
 * Terminal font catalogue.
 *
 * Kordexa does not bundle any of these fonts. Each option asks the webview for
 * an installed system font by name and falls back through the listed stack.
 * Font files, when used, remain governed by their own licenses (listed below
 * for transparency; Kordexa does not redistribute them).
 */

export const TERMINAL_FONT_FAMILY_IDS = [
  'system',
  'jetbrains-mono',
  'fira-code',
  'cascadia-mono',
  'dejavu-sans-mono',
  'liberation-mono',
] as const;

export type TerminalFontFamily = (typeof TERMINAL_FONT_FAMILY_IDS)[number];

export interface TerminalFontOption {
  id: TerminalFontFamily;
  label: string;
  /** Name used for canvas availability probing; null for the system stack. */
  probeFamily: string | null;
  cssStack: string;
  license: string;
  description: string;
}

const FALLBACK_STACK = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";

export const TERMINAL_FONT_OPTIONS: TerminalFontOption[] = [
  {
    id: 'system',
    label: 'System Monospace',
    probeFamily: null,
    cssStack:
      "'DejaVu Sans Mono', 'Liberation Mono', 'Ubuntu Mono', 'Noto Sans Mono', 'JetBrains Mono', 'Cascadia Mono', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
    license: 'Depends on the fonts installed by your operating system',
    description: 'Matches native Linux/GNOME Terminal monospace rendering.',
  },
  {
    id: 'jetbrains-mono',
    label: 'JetBrains Mono',
    probeFamily: 'JetBrains Mono',
    cssStack: `'JetBrains Mono', 'DejaVu Sans Mono', ${FALLBACK_STACK}`,
    license: 'SIL Open Font License 1.1 (not bundled)',
    description: 'Coding font with tall x-height and optional ligatures.',
  },
  {
    id: 'fira-code',
    label: 'Fira Code',
    probeFamily: 'Fira Code',
    cssStack: `'Fira Code', 'DejaVu Sans Mono', ${FALLBACK_STACK}`,
    license: 'SIL Open Font License 1.1 (not bundled)',
    description: 'Monospace family known for programming ligatures.',
  },
  {
    id: 'cascadia-mono',
    label: 'Cascadia Mono',
    probeFamily: 'Cascadia Mono',
    cssStack: `'Cascadia Mono', 'DejaVu Sans Mono', ${FALLBACK_STACK}`,
    license: 'SIL Open Font License 1.1 (not bundled)',
    description: 'Windows Terminal font without programming ligatures.',
  },
  {
    id: 'dejavu-sans-mono',
    label: 'DejaVu Sans Mono',
    probeFamily: 'DejaVu Sans Mono',
    cssStack: `'DejaVu Sans Mono', ${FALLBACK_STACK}`,
    license: 'Bitstream Vera / DejaVu Fonts license (not bundled)',
    description: 'Widely available Linux desktop monospace with broad Unicode coverage.',
  },
  {
    id: 'liberation-mono',
    label: 'Liberation Mono',
    probeFamily: 'Liberation Mono',
    cssStack: `'Liberation Mono', 'DejaVu Sans Mono', ${FALLBACK_STACK}`,
    license: 'SIL Open Font License 1.1 (not bundled)',
    description: 'Metric-compatible monospace commonly installed on Linux distributions.',
  },
];

export const DEFAULT_TERMINAL_FONT_FAMILY: TerminalFontFamily = 'system';
export const DEFAULT_TERMINAL_FONT_WEIGHT = 400;
export const TERMINAL_FONT_WEIGHTS = [300, 400, 500, 600, 700] as const;
export type TerminalFontWeight = (typeof TERMINAL_FONT_WEIGHTS)[number];

export const MIN_TERMINAL_LINE_HEIGHT = 0.9;
export const MAX_TERMINAL_LINE_HEIGHT = 2.0;
export const TERMINAL_LINE_HEIGHT_STEP = 0.05;
export const DEFAULT_TERMINAL_LINE_HEIGHT = 1.15;
export const DEFAULT_TERMINAL_LIGATURES = true;
export const DEFAULT_SEMANTIC_HIGHLIGHTING = true;

export const LIGATURE_LIMITATION_NOTE =
  'Ligatures are applied through CSS font shaping. xterm.js renders fixed character cells, so most sequences will not merge into ligature glyphs; text and remote bytes are never changed.';

export function isTerminalFontFamily(value: unknown): value is TerminalFontFamily {
  return (
    typeof value === 'string' &&
    (TERMINAL_FONT_FAMILY_IDS as readonly string[]).includes(value)
  );
}

export function isTerminalFontWeight(value: unknown): value is TerminalFontWeight {
  return (
    typeof value === 'number' &&
    (TERMINAL_FONT_WEIGHTS as readonly number[]).includes(value)
  );
}

export function normalizeTerminalFontFamily(value: unknown): TerminalFontFamily {
  return isTerminalFontFamily(value) ? value : DEFAULT_TERMINAL_FONT_FAMILY;
}

export function normalizeTerminalFontWeight(value: unknown): TerminalFontWeight {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return DEFAULT_TERMINAL_FONT_WEIGHT;
  }
  return (TERMINAL_FONT_WEIGHTS as readonly number[]).reduce((closest, weight) =>
    Math.abs(weight - value) < Math.abs(closest - value) ? weight : closest,
  ) as TerminalFontWeight;
}

export function clampTerminalLineHeight(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_TERMINAL_LINE_HEIGHT;
  }
  const clamped = Math.min(
    MAX_TERMINAL_LINE_HEIGHT,
    Math.max(MIN_TERMINAL_LINE_HEIGHT, value),
  );
  return Math.round(clamped / TERMINAL_LINE_HEIGHT_STEP) * TERMINAL_LINE_HEIGHT_STEP;
}

export function terminalFontOption(family: TerminalFontFamily): TerminalFontOption {
  return (
    TERMINAL_FONT_OPTIONS.find((option) => option.id === family) ??
    TERMINAL_FONT_OPTIONS[0]!
  );
}

export function terminalFontStack(family: TerminalFontFamily): string {
  return terminalFontOption(family).cssStack;
}

export function terminalFontCss(family: TerminalFontFamily, weight: number): {
  fontFamily: string;
  fontWeight: number;
  fontVariantLigatures: string;
  fontFeatureSettings: string;
} {
  return {
    fontFamily: terminalFontStack(family),
    fontWeight: weight,
    fontVariantLigatures: 'contextual common-ligatures',
    fontFeatureSettings: '"calt" 1, "liga" 1, "dlig" 0',
  };
}

export function terminalLigatureStyles(enabled: boolean): {
  fontVariantLigatures: string;
  fontFeatureSettings: string;
} {
  return enabled
    ? {
        fontVariantLigatures: 'contextual common-ligatures',
        fontFeatureSettings: '"calt" 1, "liga" 1, "dlig" 0',
      }
    : {
        fontVariantLigatures: 'none',
        fontFeatureSettings: '"calt" 0, "liga" 0, "dlig" 0',
      };
}

/**
 * Best-effort detection of installed system fonts. A private canvas compares
 * text metrics for `"Family", monospace` against plain `monospace` and `serif`
 * baselines. This is a heuristic used for honest UI status only; actual
 * rendering still relies on the CSS fallback stack, which is always valid.
 */
export function detectTerminalFontAvailability(): Record<TerminalFontFamily, boolean> {
  const result = {} as Record<TerminalFontFamily, boolean>;
  const canProbe =
    typeof document !== 'undefined' && typeof document.createElement === 'function';
  let context: CanvasRenderingContext2D | null = null;
  if (canProbe) {
    try {
      const canvas = document.createElement('canvas');
      context = canvas.getContext('2d');
    } catch {
      context = null;
    }
  }
  const sample = 'mmmmmmmmmmlli1O0Ww@#';
  const measure = (font: string): number | null => {
    if (!context) {
      return null;
    }
    context.font = font;
    return context.measureText(sample).width;
  };
  const baselineMono = measure('72px monospace');
  const baselineSerif = measure('72px serif');

  for (const option of TERMINAL_FONT_OPTIONS) {
    if (option.id === 'system') {
      result[option.id] = true;
      continue;
    }
    result[option.id] = false;
    if (!option.probeFamily || baselineMono === null || baselineSerif === null) {
      continue;
    }
    const monoWidth = measure(`72px "${option.probeFamily}", monospace`);
    const serifWidth = measure(`72px "${option.probeFamily}", serif`);
    result[option.id] =
      monoWidth !== null &&
      serifWidth !== null &&
      (Math.abs(monoWidth - baselineMono) > 0.01 ||
        Math.abs(serifWidth - baselineSerif) > 0.01);
  }
  return result;
}
