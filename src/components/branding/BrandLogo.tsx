import type { Theme } from '../../types/theme';

interface BrandLogoProps {
  theme: Theme;
}

/**
 * Renders the official Kordexa logo for the active background theme.
 * Height is fixed and width stays auto so the original aspect ratio is preserved.
 */
export function BrandLogo({ theme }: BrandLogoProps) {
  const file = theme === 'dark' ? 'kordexa-dark-bg.svg' : 'kordexa-light-bg.svg';
  const src = `${import.meta.env.BASE_URL}assets/branding/${file}`;

  return (
    <img
      className="brand-logo"
      src={src}
      alt="Kordexa — Connect. Control. Command."
      draggable={false}
    />
  );
}
