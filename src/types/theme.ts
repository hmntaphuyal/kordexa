export type Theme = 'kordexa-dark' | 'kordexa-light' | 'classic-terminal' | 'high-contrast';

export type ThemePreference = 'system' | Theme;

export interface ThemeDefinition {
  id: Theme;
  label: string;
  description: string;
  tone: 'dark' | 'light';
}

export const THEME_DEFINITIONS: ThemeDefinition[] = [
  {
    id: 'kordexa-dark',
    label: 'Kordexa Dark',
    description: 'Neutral dark chrome with the Kordexa teal accent.',
    tone: 'dark',
  },
  {
    id: 'kordexa-light',
    label: 'Kordexa Light',
    description: 'Bright neutral surfaces for daylight environments.',
    tone: 'light',
  },
  {
    id: 'classic-terminal',
    label: 'Classic Terminal',
    description: 'Phosphor-green terminal palette with high-contrast mono text.',
    tone: 'dark',
  },
  {
    id: 'high-contrast',
    label: 'High Contrast',
    description: 'Maximum-contrast black palette with vivid semantic colours.',
    tone: 'dark',
  },
];

/** Maps legacy v0.3.x theme identifiers and current IDs to a known theme. */
export function normalizeThemeId(value: unknown): Theme | null {
  if (typeof value !== 'string') {
    return null;
  }
  switch (value.trim()) {
    case 'dark':
    case 'kordexa-dark':
      return 'kordexa-dark';
    case 'light':
    case 'kordexa-light':
      return 'kordexa-light';
    case 'classic-terminal':
      return 'classic-terminal';
    case 'high-contrast':
      return 'high-contrast';
    default:
      return null;
  }
}

export function isDarkTheme(theme: Theme): boolean {
  return theme !== 'kordexa-light';
}

export function themeDefinition(theme: Theme): ThemeDefinition {
  return THEME_DEFINITIONS.find((item) => item.id === theme) ?? THEME_DEFINITIONS[0]!;
}
