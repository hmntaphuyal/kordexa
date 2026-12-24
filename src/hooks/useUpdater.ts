import { useCallback, useEffect, useRef, useState } from 'react';

import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import {
  checkForUpdates,
  downloadAndInstallUpdate,
  getAppSettings,
  getErrorMessage,
  getUpdaterStatus,
  updateAppSettings,
} from '../services/backend';
import {
  isNewerVersion,
  type UpdaterSnapshot,
} from '../types/updater';

const DISMISSED_VERSION_KEY = 'kordexa.updater.dismissedVersion';
const LAST_AUTO_CHECK_KEY = 'kordexa.updater.lastAutoCheck';
const AUTO_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;
const AUTO_CHECK_DELAY_MS = 2500;

function readStoredString(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function writeStoredString(key: string, value: string): void {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Storage can be unavailable; updater still works for this session.
  }
}

function createFallbackSnapshot(): UpdaterSnapshot {
  return {
    currentVersion: import.meta.env.VITE_APP_VERSION,
    state: 'idle',
    update: null,
    progress: null,
    error: null,
    lastCheckedAtMs: null,
  };
}

export interface UseUpdaterResult {
  snapshot: UpdaterSnapshot;
  ready: boolean;
  autoChecks: boolean;
  setAutoChecks: (enabled: boolean) => void;
  checkNow: () => Promise<void>;
  installUpdate: (force?: boolean) => Promise<void>;
  dismissNotice: () => void;
  noticeVisible: boolean;
  updateAvailable: boolean;
  busy: boolean;
}

export function useUpdater(): UseUpdaterResult {
  const [snapshot, setSnapshot] = useState<UpdaterSnapshot>(createFallbackSnapshot);
  const [ready, setReady] = useState(false);
  const [autoChecks, setAutoChecksState] = useState(true);
  const [dismissedVersion, setDismissedVersion] = useState<string | null>(() =>
    readStoredString(DISMISSED_VERSION_KEY),
  );
  const snapshotRef = useRef(snapshot);
  const inFlightRef = useRef(false);
  const autoCheckAttemptedRef = useRef(false);
  snapshotRef.current = snapshot;

  const applySnapshot = useCallback((next: UpdaterSnapshot) => {
    snapshotRef.current = next;
    setSnapshot(next);
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    let disposed = false;

    if (isTauri()) {
      void listen<UpdaterSnapshot>('updater:event', (event) => {
        if (!disposed) {
          applySnapshot(event.payload);
        }
      })
        .then((dispose) => {
          if (disposed) {
            dispose();
          } else {
            unlisten = dispose;
          }
        })
        .catch(() => undefined);
    }

    void Promise.all([getAppSettings(), getUpdaterStatus()])
      .then(([settings, status]) => {
        if (!active) {
          return;
        }
        if (typeof settings.automaticUpdateChecks === 'boolean') {
          setAutoChecksState(settings.automaticUpdateChecks);
        }
        applySnapshot(status);
        setReady(true);
      })
      .catch(() => {
        if (active) {
          setReady(true);
        }
      });

    return () => {
      active = false;
      disposed = true;
      unlisten?.();
    };
  }, [applySnapshot]);

  const checkNow = useCallback(async () => {
    if (inFlightRef.current) {
      return;
    }
    inFlightRef.current = true;
    try {
      const next = await checkForUpdates();
      applySnapshot(next);
      writeStoredString(LAST_AUTO_CHECK_KEY, String(Date.now()));
    } catch (error) {
      const previous = snapshotRef.current;
      applySnapshot({
        ...previous,
        state: 'error',
        error: getErrorMessage(error),
        progress: null,
        lastCheckedAtMs: Date.now(),
      });
    } finally {
      inFlightRef.current = false;
    }
  }, [applySnapshot]);

  useEffect(() => {
    if (!ready || !autoChecks || !isTauri() || autoCheckAttemptedRef.current) {
      return;
    }
    const last = Number(readStoredString(LAST_AUTO_CHECK_KEY));
    const now = Date.now();
    if (Number.isFinite(last) && last > 0 && now - last < AUTO_CHECK_INTERVAL_MS) {
      autoCheckAttemptedRef.current = true;
      return;
    }
    autoCheckAttemptedRef.current = true;
    const timer = window.setTimeout(() => {
      void checkNow();
    }, AUTO_CHECK_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [autoChecks, checkNow, ready]);

  const setAutoChecks = useCallback((enabled: boolean) => {
    setAutoChecksState(enabled);
    void updateAppSettings({ automaticUpdateChecks: enabled });
  }, []);

  const installUpdate = useCallback(
    async (force = false) => {
      if (inFlightRef.current) {
        return;
      }
      inFlightRef.current = true;
      try {
        const next = await downloadAndInstallUpdate(force);
        applySnapshot(next);
      } catch (error) {
        const previous = snapshotRef.current;
        applySnapshot({
          ...previous,
          state: 'error',
          error: getErrorMessage(error),
          progress: null,
        });
      } finally {
        inFlightRef.current = false;
      }
    },
    [applySnapshot],
  );

  const dismissNotice = useCallback(() => {
    const version = snapshotRef.current.update?.version;
    if (!version) {
      return;
    }
    setDismissedVersion(version);
    writeStoredString(DISMISSED_VERSION_KEY, version);
  }, []);

  const update = snapshot.update;
  const updateAvailable = Boolean(
    update &&
      snapshot.state === 'available' &&
      isNewerVersion(update.version, snapshot.currentVersion),
  );
  const inProgress =
    snapshot.state === 'downloading' || snapshot.state === 'installing';
  const noticeVisible = Boolean(
    update &&
      isNewerVersion(update.version, snapshot.currentVersion) &&
      (inProgress || (snapshot.state === 'available' && update.version !== dismissedVersion)),
  );
  const busy =
    snapshot.state === 'checking' || inProgress;

  return {
    snapshot,
    ready,
    autoChecks,
    setAutoChecks,
    checkNow,
    installUpdate,
    dismissNotice,
    noticeVisible,
    updateAvailable,
    busy,
  };
}
