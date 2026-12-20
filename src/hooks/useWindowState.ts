import { useEffect } from 'react';

import { isTauri } from '@tauri-apps/api/core';
import { PhysicalPosition, PhysicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWindow } from '@tauri-apps/api/window';

const WINDOW_STATE_KEY = 'kordexa.window.state';

interface SavedWindowState {
  width: number;
  height: number;
  x: number;
  y: number;
  maximized: boolean;
}

function readSavedState(): SavedWindowState | null {
  try {
    const raw = window.localStorage.getItem(WINDOW_STATE_KEY);
    if (!raw) {
      return null;
    }
    const parsed = JSON.parse(raw) as Partial<SavedWindowState>;
    if (
      typeof parsed.width === 'number' &&
      typeof parsed.height === 'number' &&
      typeof parsed.x === 'number' &&
      typeof parsed.y === 'number' &&
      parsed.width >= 640 &&
      parsed.height >= 400
    ) {
      return {
        width: Math.round(parsed.width),
        height: Math.round(parsed.height),
        x: Math.round(parsed.x),
        y: Math.round(parsed.y),
        maximized: Boolean(parsed.maximized),
      };
    }
  } catch {
    // Corrupt or unavailable storage is ignored; the native default is used.
  }
  return null;
}

/**
 * Persists the native window size, position and maximized state between
 * launches. Uses the OS window manager rather than a custom frame so native
 * minimize/maximize/close controls and HiDPI behavior stay intact.
 */
export function useWindowState(): void {
  useEffect(() => {
    if (!isTauri()) {
      return;
    }

    const win = getCurrentWindow();
    const saved = readSavedState();
    let disposed = false;
    let saveTimer: number | null = null;
    let unlistenResize: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;
    let normalState: Omit<SavedWindowState, 'maximized'> | null = saved
      ? { width: saved.width, height: saved.height, x: saved.x, y: saved.y }
      : null;

    const persist = async () => {
      if (disposed) {
        return;
      }
      try {
        const maximized = await win.isMaximized();
        if (!maximized) {
          const [size, position] = await Promise.all([win.innerSize(), win.outerPosition()]);
          normalState = {
            width: size.width,
            height: size.height,
            x: position.x,
            y: position.y,
          };
        }
        if (!normalState) {
          return;
        }
        const state: SavedWindowState = { ...normalState, maximized };
        window.localStorage.setItem(WINDOW_STATE_KEY, JSON.stringify(state));
      } catch {
        // Missing permissions or a closing window are harmless.
      }
    };

    const schedulePersist = () => {
      if (saveTimer !== null) {
        window.clearTimeout(saveTimer);
      }
      saveTimer = window.setTimeout(() => {
        saveTimer = null;
        void persist();
      }, 250);
    };

    const restore = async () => {
      if (!saved) {
        return;
      }
      try {
        await win.setSize(new PhysicalSize(saved.width, saved.height));
        await win.setPosition(new PhysicalPosition(saved.x, saved.y));
        if (saved.maximized) {
          await win.maximize();
        }
      } catch {
        // Restoring is best-effort; the window still opens at its native default.
      }
    };

    void restore();
    void Promise.all([win.onResized(schedulePersist), win.onMoved(schedulePersist)]).then(
      ([resizeUnlisten, moveUnlisten]) => {
        if (disposed) {
          resizeUnlisten();
          moveUnlisten();
        } else {
          unlistenResize = resizeUnlisten;
          unlistenMove = moveUnlisten;
        }
      },
    );

    return () => {
      disposed = true;
      if (saveTimer !== null) {
        window.clearTimeout(saveTimer);
      }
      unlistenResize?.();
      unlistenMove?.();
    };
  }, []);
}
