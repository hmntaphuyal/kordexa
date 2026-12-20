import { useCallback, useEffect, useRef, useState } from 'react';

import { getAppSettings, updateAppSettings } from '../services/backend';

export const MIN_TERMINAL_FONT_SIZE = 11;
export const MAX_TERMINAL_FONT_SIZE = 20;
export const DEFAULT_TERMINAL_FONT_SIZE = 13;
const FONT_SIZE_STORAGE_KEY = 'kordexa.terminal.fontSize';

function clampFontSize(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_TERMINAL_FONT_SIZE;
  }
  return Math.min(MAX_TERMINAL_FONT_SIZE, Math.max(MIN_TERMINAL_FONT_SIZE, Math.round(value)));
}

function readStoredFontSize(): number {
  try {
    const stored = window.localStorage.getItem(FONT_SIZE_STORAGE_KEY);
    if (stored !== null) {
      const parsed = Number.parseInt(stored, 10);
      if (Number.isFinite(parsed)) {
        return clampFontSize(parsed);
      }
    }
  } catch {
    // Storage can be unavailable in hardened environments; keep the default.
  }
  return DEFAULT_TERMINAL_FONT_SIZE;
}

export interface UseTerminalSettingsResult {
  fontSize: number;
  setFontSize: (value: number) => void;
  decreaseFontSize: () => void;
  increaseFontSize: () => void;
  canDecrease: boolean;
  canIncrease: boolean;
}

export function useTerminalSettings(): UseTerminalSettingsResult {
  const [fontSize, setFontSizeState] = useState(readStoredFontSize);
  const hydratedRef = useRef(false);
  const userChangedRef = useRef(false);

  useEffect(() => {
    let active = true;
    void getAppSettings().then((settings) => {
      if (!active) {
        return;
      }
      if (
        !userChangedRef.current &&
        settings.terminalFontSize !== null &&
        Number.isFinite(settings.terminalFontSize)
      ) {
        setFontSizeState(clampFontSize(settings.terminalFontSize));
      }
      hydratedRef.current = true;
    });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    try {
      window.localStorage.setItem(FONT_SIZE_STORAGE_KEY, String(fontSize));
    } catch {
      // Persistence is best-effort if storage is unavailable.
    }
    if (hydratedRef.current) {
      void updateAppSettings({ terminalFontSize: fontSize });
    }
  }, [fontSize]);

  const setFontSize = useCallback((value: number) => {
    userChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState(clampFontSize(value));
  }, []);

  const decreaseFontSize = useCallback(() => {
    userChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current - 1));
  }, []);

  const increaseFontSize = useCallback(() => {
    userChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current + 1));
  }, []);

  return {
    fontSize,
    setFontSize,
    decreaseFontSize,
    increaseFontSize,
    canDecrease: fontSize > MIN_TERMINAL_FONT_SIZE,
    canIncrease: fontSize < MAX_TERMINAL_FONT_SIZE,
  };
}
