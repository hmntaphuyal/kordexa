import { useCallback, useEffect, useRef, useState } from 'react';

import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';

import { getAppSettings, updateAppSettings } from '../services/backend';

export const MIN_TERMINAL_FONT_SIZE = 11;
export const MAX_TERMINAL_FONT_SIZE = 20;
export const DEFAULT_TERMINAL_FONT_SIZE = 13;
export const MIN_UI_SCALE = 75;
export const MAX_UI_SCALE = 175;
export const DEFAULT_UI_SCALE = 100;
export const UI_SCALE_STEP = 5;

const FONT_SIZE_STORAGE_KEY = 'kordexa.terminal.fontSize';
const UI_SCALE_STORAGE_KEY = 'kordexa.display.uiScale';

function clampFontSize(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_TERMINAL_FONT_SIZE;
  }
  return Math.min(MAX_TERMINAL_FONT_SIZE, Math.max(MIN_TERMINAL_FONT_SIZE, Math.round(value)));
}

function clampUiScale(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_UI_SCALE;
  }
  const snapped = Math.round(value / UI_SCALE_STEP) * UI_SCALE_STEP;
  return Math.min(MAX_UI_SCALE, Math.max(MIN_UI_SCALE, snapped));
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

function readStoredUiScale(): number {
  try {
    const stored = window.localStorage.getItem(UI_SCALE_STORAGE_KEY);
    if (stored !== null) {
      const parsed = Number.parseInt(stored, 10);
      if (Number.isFinite(parsed)) {
        return clampUiScale(parsed);
      }
    }
  } catch {
    // Storage can be unavailable in hardened environments; keep the default.
  }
  return DEFAULT_UI_SCALE;
}

/**
 * Applies the interface scale through the native webview zoom API so the
 * chrome, dialogs and terminal all scale together. A CSS zoom fallback keeps
 * browser previews usable outside the desktop shell.
 */
function applyInterfaceScale(uiScale: number): void {
  if (typeof document === 'undefined') {
    return;
  }
  const scale = uiScale / 100;
  if (isTauri()) {
    document.documentElement.style.removeProperty('zoom');
    void getCurrentWebview()
      .setZoom(scale)
      .catch(() => {
        document.documentElement.style.setProperty('zoom', String(scale));
      });
  } else {
    document.documentElement.style.setProperty('zoom', String(scale));
  }
}

export interface UseTerminalSettingsResult {
  fontSize: number;
  setFontSize: (value: number) => void;
  decreaseFontSize: () => void;
  increaseFontSize: () => void;
  canDecrease: boolean;
  canIncrease: boolean;
  uiScale: number;
  setUiScale: (value: number) => void;
  decreaseUiScale: () => void;
  increaseUiScale: () => void;
  resetUiScale: () => void;
  canDecreaseUiScale: boolean;
  canIncreaseUiScale: boolean;
}

export function useTerminalSettings(): UseTerminalSettingsResult {
  const [fontSize, setFontSizeState] = useState(readStoredFontSize);
  const [uiScale, setUiScaleState] = useState(readStoredUiScale);
  const hydratedRef = useRef(false);
  const fontChangedRef = useRef(false);
  const scaleChangedRef = useRef(false);

  useEffect(() => {
    let active = true;
    void getAppSettings().then((settings) => {
      if (!active) {
        return;
      }
      if (
        !fontChangedRef.current &&
        settings.terminalFontSize !== null &&
        Number.isFinite(settings.terminalFontSize)
      ) {
        setFontSizeState(clampFontSize(settings.terminalFontSize));
      }
      if (
        !scaleChangedRef.current &&
        settings.uiScale !== null &&
        Number.isFinite(settings.uiScale)
      ) {
        setUiScaleState(clampUiScale(settings.uiScale));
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

  useEffect(() => {
    try {
      window.localStorage.setItem(UI_SCALE_STORAGE_KEY, String(uiScale));
    } catch {
      // Persistence is best-effort if storage is unavailable.
    }
    applyInterfaceScale(uiScale);
    if (hydratedRef.current) {
      void updateAppSettings({ uiScale });
    }
  }, [uiScale]);

  const setFontSize = useCallback((value: number) => {
    fontChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState(clampFontSize(value));
  }, []);

  const decreaseFontSize = useCallback(() => {
    fontChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current - 1));
  }, []);

  const increaseFontSize = useCallback(() => {
    fontChangedRef.current = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current + 1));
  }, []);

  const setUiScale = useCallback((value: number) => {
    scaleChangedRef.current = true;
    hydratedRef.current = true;
    setUiScaleState(clampUiScale(value));
  }, []);

  const decreaseUiScale = useCallback(() => {
    scaleChangedRef.current = true;
    hydratedRef.current = true;
    setUiScaleState((current) => clampUiScale(current - UI_SCALE_STEP));
  }, []);

  const increaseUiScale = useCallback(() => {
    scaleChangedRef.current = true;
    hydratedRef.current = true;
    setUiScaleState((current) => clampUiScale(current + UI_SCALE_STEP));
  }, []);

  const resetUiScale = useCallback(() => {
    scaleChangedRef.current = true;
    hydratedRef.current = true;
    setUiScaleState(DEFAULT_UI_SCALE);
  }, []);

  return {
    fontSize,
    setFontSize,
    decreaseFontSize,
    increaseFontSize,
    canDecrease: fontSize > MIN_TERMINAL_FONT_SIZE,
    canIncrease: fontSize < MAX_TERMINAL_FONT_SIZE,
    uiScale,
    setUiScale,
    decreaseUiScale,
    increaseUiScale,
    resetUiScale,
    canDecreaseUiScale: uiScale > MIN_UI_SCALE,
    canIncreaseUiScale: uiScale < MAX_UI_SCALE,
  };
}
