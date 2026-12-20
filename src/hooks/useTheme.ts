import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from '@tauri-apps/api/core';

import { getAppSettings, updateAppSettings } from '../services/backend';
import type { Theme } from '../types/theme';

export type ThemePreference = 'system' | 'dark' | 'light';

const THEME_PREFERENCE_KEY = 'kordexa.theme.preference';

function systemTheme(): Theme {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return 'dark';
  }
  return window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
}

function readStoredPreference(): ThemePreference | null {
  try {
    const stored = window.localStorage.getItem(THEME_PREFERENCE_KEY);
    if (stored === 'system' || stored === 'dark' || stored === 'light') {
      return stored;
    }
  } catch {
    // Storage can be unavailable in hardened environments; follow the OS.
  }
  return null;
}

export interface UseThemeResult {
  /** Resolved theme used by components and the terminal palette. */
  theme: Theme;
  /** User preference: system (default), dark or light. */
  preference: ThemePreference;
  setPreference: (preference: ThemePreference) => void;
  toggleTheme: () => void;
}

export function useTheme(): UseThemeResult {
  const storedPreference = useRef<ThemePreference | null>(readStoredPreference());
  const [preference, setPreferenceState] = useState<ThemePreference>(
    storedPreference.current ?? 'system',
  );
  const [osTheme, setOsTheme] = useState<Theme>(systemTheme);
  const hydratedRef = useRef(false);
  const userChangedRef = useRef(false);

  const theme: Theme = preference === 'system' ? osTheme : preference;

  useEffect(() => {
    if (typeof window.matchMedia !== 'function') {
      return;
    }
    const media = window.matchMedia('(prefers-color-scheme: light)');
    const update = () => setOsTheme(media.matches ? 'light' : 'dark');
    update();
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, []);

  useEffect(() => {
    let active = true;
    void getAppSettings().then((settings) => {
      if (!active) {
        return;
      }
      // A local preference (including "system") always wins. The SQLite value
      // is only used to migrate an existing explicit theme on first launch.
      if (
        !userChangedRef.current &&
        storedPreference.current === null &&
        (settings.theme === 'dark' || settings.theme === 'light')
      ) {
        storedPreference.current = settings.theme;
        setPreferenceState(settings.theme);
      }
      hydratedRef.current = true;
    });
    return () => {
      active = false;
    };
  }, []);

  // Layout effect so data-theme is on <html> before child effects (notably the
  // terminal palette sync) read the CSS variables.
  useLayoutEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.style.colorScheme = theme;

    try {
      window.localStorage.setItem(THEME_PREFERENCE_KEY, preference);
    } catch {
      // Persistence is best-effort if storage is unavailable.
    }

    if (isTauri()) {
      // Keep the native title bar in sync with the resolved app theme.
      void getCurrentWindow()
        .setTheme(theme)
        .catch(() => undefined);
    }
    if (hydratedRef.current) {
      void updateAppSettings({ theme });
    }
  }, [theme, preference]);

  const setPreference = useCallback((next: ThemePreference) => {
    userChangedRef.current = true;
    hydratedRef.current = true;
    storedPreference.current = next;
    setPreferenceState(next);
  }, []);

  const toggleTheme = useCallback(() => {
    userChangedRef.current = true;
    hydratedRef.current = true;
    const next: Theme = theme === 'dark' ? 'light' : 'dark';
    storedPreference.current = next;
    setPreferenceState(next);
  }, [theme]);

  return { theme, preference, setPreference, toggleTheme };
}
