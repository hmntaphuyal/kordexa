import { isNewerVersion } from '../../types/updater';

export function formatTimestamp(ms: number | null | undefined): string {
  if (!ms || !Number.isFinite(ms)) {
    return 'Never';
  }
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) {
    return 'Unknown';
  }
  try {
    return new Intl.DateTimeFormat(undefined, {
      dateStyle: 'medium',
      timeStyle: 'short',
    }).format(date);
  } catch {
    return date.toLocaleString();
  }
}

export function latestVersionLabel(
  currentVersion: string,
  state: string,
  updateVersion: string | null,
): string {
  if (updateVersion && isNewerVersion(updateVersion, currentVersion)) {
    return `v${updateVersion}`;
  }
  if (state === 'up-to-date') {
    return `v${currentVersion}`;
  }
  return '—';
}

export function updaterStatusLabel(
  state: string,
  updateVersion: string | null,
  error: string | null,
): string {
  switch (state) {
    case 'checking':
      return 'Checking the signed release manifest…';
    case 'up-to-date':
      return 'Kordexa is up to date.';
    case 'available':
      return updateVersion
        ? `Kordexa v${updateVersion} is available.`
        : 'A newer release is available.';
    case 'downloading':
      return updateVersion
        ? `Downloading Kordexa v${updateVersion}…`
        : 'Downloading update…';
    case 'installing':
      return updateVersion
        ? `Installing Kordexa v${updateVersion}…`
        : 'Installing update…';
    case 'error':
      return error ?? 'The update check failed.';
    default:
      return 'Not checked yet.';
  }
}
