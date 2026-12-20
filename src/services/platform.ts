/**
 * Platform helpers for shortcut labels and native interaction hints.
 * These only affect presentation; the same actions are available everywhere.
 */
export const IS_MAC =
  typeof navigator !== 'undefined' &&
  (/Mac|iPhone|iPad|iPod/.test(navigator.platform) ||
    /Mac OS X|Macintosh/.test(navigator.userAgent));

export const MOD_KEY = IS_MAC ? '⌘' : 'Ctrl';
export const ALT_KEY = IS_MAC ? '⌥' : 'Alt';
export const SHIFT_KEY = IS_MAC ? '⇧' : 'Shift';

export function shortcut(...keys: string[]): string {
  return [MOD_KEY, ...keys].join('+');
}

export function shortcutLabel(keys: string): string {
  return keys.replace(/Mod/g, MOD_KEY).replace(/Alt/g, ALT_KEY).replace(/Shift/g, SHIFT_KEY);
}

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return (
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    tag === 'SELECT' ||
    target.isContentEditable ||
    Boolean(target.closest('.xterm'))
  );
}
