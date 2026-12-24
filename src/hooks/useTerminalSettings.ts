import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';

import { getAppSettings, updateAppSettings } from '../services/backend';
import {
  DEFAULT_SEMANTIC_HIGHLIGHTING,
  DEFAULT_TERMINAL_FONT_FAMILY,
  DEFAULT_TERMINAL_FONT_WEIGHT,
  DEFAULT_TERMINAL_LIGATURES,
  DEFAULT_TERMINAL_LINE_HEIGHT,
  detectTerminalFontAvailability,
  isTerminalFontFamily,
  normalizeTerminalFontFamily,
  normalizeTerminalFontWeight,
  clampTerminalLineHeight,
  type TerminalFontFamily,
  type TerminalFontWeight,
} from '../terminal/terminalFonts';

export const MIN_TERMINAL_FONT_SIZE = 11;
export const MAX_TERMINAL_FONT_SIZE = 20;
export const DEFAULT_TERMINAL_FONT_SIZE = 13;
export const MIN_UI_SCALE = 75;
export const MAX_UI_SCALE = 175;
export const DEFAULT_UI_SCALE = 100;
export const UI_SCALE_STEP = 5;

const FONT_SIZE_STORAGE_KEY = 'kordexa.terminal.fontSize';
const UI_SCALE_STORAGE_KEY = 'kordexa.display.uiScale';
const FONT_FAMILY_STORAGE_KEY = 'kordexa.terminal.fontFamily';
const FONT_WEIGHT_STORAGE_KEY = 'kordexa.terminal.fontWeight';
const LINE_HEIGHT_STORAGE_KEY = 'kordexa.terminal.lineHeight';
const LIGATURES_STORAGE_KEY = 'kordexa.terminal.ligatures';
const SEMANTIC_STORAGE_KEY = 'kordexa.terminal.semanticHighlighting';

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

function clampLineHeight(value: number): number {
  return Math.round(clampTerminalLineHeight(value) * 100) / 100;
}

function readStoredNumber(key: string): number | null {
  try {
    const stored = window.localStorage.getItem(key);
    if (stored !== null) {
      const parsed = Number(stored);
      if (Number.isFinite(parsed)) {
        return parsed;
      }
    }
  } catch {
    // Storage can be unavailable in hardened environments; use defaults.
  }
  return null;
}

function readStoredFontSize(): number {
  return clampFontSize(readStoredNumber(FONT_SIZE_STORAGE_KEY) ?? DEFAULT_TERMINAL_FONT_SIZE);
}

function readStoredUiScale(): number {
  return clampUiScale(readStoredNumber(UI_SCALE_STORAGE_KEY) ?? DEFAULT_UI_SCALE);
}

function readStoredFontFamily(): TerminalFontFamily {
  try {
    return normalizeTerminalFontFamily(
      window.localStorage.getItem(FONT_FAMILY_STORAGE_KEY),
    );
  } catch {
    return DEFAULT_TERMINAL_FONT_FAMILY;
  }
}

function readStoredFontWeight(): TerminalFontWeight {
  try {
    const value = window.localStorage.getItem(FONT_WEIGHT_STORAGE_KEY);
    if (value !== null) {
      return normalizeTerminalFontWeight(Number(value));
    }
  } catch {
    // ignore storage errors
  }
  return DEFAULT_TERMINAL_FONT_WEIGHT;
}

function readStoredLineHeight(): number {
  return clampLineHeight(readStoredNumber(LINE_HEIGHT_STORAGE_KEY) ?? DEFAULT_TERMINAL_LINE_HEIGHT);
}

function readStoredBoolean(key: string, fallback: boolean): boolean {
  try {
    const value = window.localStorage.getItem(key);
    if (value === 'true' || value === 'false') {
      return value === 'true';
    }
  } catch {
    // ignore storage errors
  }
  return fallback;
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
  fontFamily: TerminalFontFamily;
  setFontFamily: (value: TerminalFontFamily) => void;
  fontWeight: TerminalFontWeight;
  setFontWeight: (value: TerminalFontWeight) => void;
  lineHeight: number;
  setLineHeight: (value: number) => void;
  ligatures: boolean;
  setLigatures: (value: boolean) => void;
  semanticHighlighting: boolean;
  setSemanticHighlighting: (value: boolean) => void;
  resetFontSettings: () => void;
  fontAvailability: Record<TerminalFontFamily, boolean>;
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
  const [fontFamily, setFontFamilyState] = useState<TerminalFontFamily>(readStoredFontFamily);
  const [fontWeight, setFontWeightState] = useState<TerminalFontWeight>(readStoredFontWeight);
  const [lineHeight, setLineHeightState] = useState<number>(readStoredLineHeight);
  const [ligatures, setLigaturesState] = useState<boolean>(() =>
    readStoredBoolean(LIGATURES_STORAGE_KEY, DEFAULT_TERMINAL_LIGATURES),
  );
  const [semanticHighlighting, setSemanticHighlightingState] = useState<boolean>(() =>
    readStoredBoolean(SEMANTIC_STORAGE_KEY, DEFAULT_SEMANTIC_HIGHLIGHTING),
  );
  const fontAvailability = useMemo(() => detectTerminalFontAvailability(), []);

  const hydratedRef = useRef(false);
  const dirtyRef = useRef({
    fontSize: false,
    uiScale: false,
    fontFamily: false,
    fontWeight: false,
    lineHeight: false,
    ligatures: false,
    semanticHighlighting: false,
  });

  useEffect(() => {
    let active = true;
    void getAppSettings().then((settings) => {
      if (!active) {
        return;
      }
      if (
        !dirtyRef.current.fontSize &&
        settings.terminalFontSize !== null &&
        Number.isFinite(settings.terminalFontSize)
      ) {
        setFontSizeState(clampFontSize(settings.terminalFontSize));
      }
      if (
        !dirtyRef.current.uiScale &&
        settings.uiScale !== null &&
        Number.isFinite(settings.uiScale)
      ) {
        setUiScaleState(clampUiScale(settings.uiScale));
      }
      if (!dirtyRef.current.fontFamily && isTerminalFontFamily(settings.terminalFontFamily)) {
        setFontFamilyState(settings.terminalFontFamily);
      }
      if (
        !dirtyRef.current.fontWeight &&
        settings.terminalFontWeight !== null &&
        Number.isFinite(settings.terminalFontWeight)
      ) {
        setFontWeightState(normalizeTerminalFontWeight(settings.terminalFontWeight));
      }
      if (
        !dirtyRef.current.lineHeight &&
        settings.terminalLineHeight !== null &&
        Number.isFinite(settings.terminalLineHeight)
      ) {
        setLineHeightState(clampLineHeight(settings.terminalLineHeight));
      }
      if (
        !dirtyRef.current.ligatures &&
        typeof settings.terminalLigatures === 'boolean'
      ) {
        setLigaturesState(settings.terminalLigatures);
      }
      if (
        !dirtyRef.current.semanticHighlighting &&
        typeof settings.semanticHighlighting === 'boolean'
      ) {
        setSemanticHighlightingState(settings.semanticHighlighting);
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
      // ignore storage errors
    }
    applyInterfaceScale(uiScale);
    if (hydratedRef.current) {
      void updateAppSettings({ uiScale });
    }
  }, [uiScale]);

  useEffect(() => {
    try {
      window.localStorage.setItem(FONT_FAMILY_STORAGE_KEY, fontFamily);
      window.localStorage.setItem(FONT_WEIGHT_STORAGE_KEY, String(fontWeight));
      window.localStorage.setItem(LINE_HEIGHT_STORAGE_KEY, String(lineHeight));
      window.localStorage.setItem(LIGATURES_STORAGE_KEY, String(ligatures));
      window.localStorage.setItem(SEMANTIC_STORAGE_KEY, String(semanticHighlighting));
    } catch {
      // ignore storage errors
    }
    if (hydratedRef.current) {
      void updateAppSettings({
        terminalFontFamily: fontFamily,
        terminalFontWeight: fontWeight,
        terminalLineHeight: lineHeight,
        terminalLigatures: ligatures,
        semanticHighlighting,
      });
    }
  }, [fontFamily, fontWeight, lineHeight, ligatures, semanticHighlighting]);

  const setFontSize = useCallback((value: number) => {
    dirtyRef.current.fontSize = true;
    hydratedRef.current = true;
    setFontSizeState(clampFontSize(value));
  }, []);

  const decreaseFontSize = useCallback(() => {
    dirtyRef.current.fontSize = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current - 1));
  }, []);

  const increaseFontSize = useCallback(() => {
    dirtyRef.current.fontSize = true;
    hydratedRef.current = true;
    setFontSizeState((current) => clampFontSize(current + 1));
  }, []);

  const setFontFamily = useCallback((value: TerminalFontFamily) => {
    dirtyRef.current.fontFamily = true;
    hydratedRef.current = true;
    setFontFamilyState(normalizeTerminalFontFamily(value));
  }, []);

  const setFontWeight = useCallback((value: TerminalFontWeight) => {
    dirtyRef.current.fontWeight = true;
    hydratedRef.current = true;
    setFontWeightState(normalizeTerminalFontWeight(value));
  }, []);

  const setLineHeight = useCallback((value: number) => {
    dirtyRef.current.lineHeight = true;
    hydratedRef.current = true;
    setLineHeightState(clampLineHeight(value));
  }, []);

  const setLigatures = useCallback((value: boolean) => {
    dirtyRef.current.ligatures = true;
    hydratedRef.current = true;
    setLigaturesState(Boolean(value));
  }, []);

  const setSemanticHighlighting = useCallback((value: boolean) => {
    dirtyRef.current.semanticHighlighting = true;
    hydratedRef.current = true;
    setSemanticHighlightingState(Boolean(value));
  }, []);

  const resetFontSettings = useCallback(() => {
    dirtyRef.current.fontSize = true;
    dirtyRef.current.fontFamily = true;
    dirtyRef.current.fontWeight = true;
    dirtyRef.current.lineHeight = true;
    dirtyRef.current.ligatures = true;
    hydratedRef.current = true;
    setFontSizeState(DEFAULT_TERMINAL_FONT_SIZE);
    setFontFamilyState(DEFAULT_TERMINAL_FONT_FAMILY);
    setFontWeightState(DEFAULT_TERMINAL_FONT_WEIGHT);
    setLineHeightState(DEFAULT_TERMINAL_LINE_HEIGHT);
    setLigaturesState(DEFAULT_TERMINAL_LIGATURES);
  }, []);

  const setUiScale = useCallback((value: number) => {
    dirtyRef.current.uiScale = true;
    hydratedRef.current = true;
    setUiScaleState(clampUiScale(value));
  }, []);

  const decreaseUiScale = useCallback(() => {
    dirtyRef.current.uiScale = true;
    hydratedRef.current = true;
    setUiScaleState((current) => clampUiScale(current - UI_SCALE_STEP));
  }, []);

  const increaseUiScale = useCallback(() => {
    dirtyRef.current.uiScale = true;
    hydratedRef.current = true;
    setUiScaleState((current) => clampUiScale(current + UI_SCALE_STEP));
  }, []);

  const resetUiScale = useCallback(() => {
    dirtyRef.current.uiScale = true;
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
    fontFamily,
    setFontFamily,
    fontWeight,
    setFontWeight,
    lineHeight,
    setLineHeight,
    ligatures,
    setLigatures,
    semanticHighlighting,
    setSemanticHighlighting,
    resetFontSettings,
    fontAvailability,
    uiScale,
    setUiScale,
    decreaseUiScale,
    increaseUiScale,
    resetUiScale,
    canDecreaseUiScale: uiScale > MIN_UI_SCALE,
    canIncreaseUiScale: uiScale < MAX_UI_SCALE,
  };
}
