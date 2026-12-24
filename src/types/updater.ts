export type UpdaterState =
  | 'idle'
  | 'checking'
  | 'up-to-date'
  | 'available'
  | 'downloading'
  | 'installing'
  | 'error';

export interface AvailableUpdate {
  version: string;
  notes: string | null;
  publishedAtMs: number | null;
  target: string;
}

export interface DownloadProgress {
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number | null;
}

export interface UpdaterSnapshot {
  currentVersion: string;
  state: UpdaterState;
  update: AvailableUpdate | null;
  progress: DownloadProgress | null;
  error: string | null;
  lastCheckedAtMs: number | null;
}

/** True only when `candidate` is strictly newer than `current` by SemVer core. */
export function isNewerVersion(candidate: string, current: string): boolean {
  const parse = (value: string): [number, number, number] | null => {
    const match = /^v?(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/.exec(value.trim());
    if (!match) {
      return null;
    }
    return [Number(match[1]), Number(match[2]), Number(match[3])];
  };
  const next = parse(candidate);
  const now = parse(current);
  if (!next || !now) {
    return false;
  }
  const [nextMajor, nextMinor, nextPatch] = next;
  const [nowMajor, nowMinor, nowPatch] = now;
  if (nextMajor !== nowMajor) {
    return nextMajor > nowMajor;
  }
  if (nextMinor !== nowMinor) {
    return nextMinor > nowMinor;
  }
  return nextPatch > nowPatch;
}

export function formatByteCount(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return '0 B';
  }
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KiB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}
