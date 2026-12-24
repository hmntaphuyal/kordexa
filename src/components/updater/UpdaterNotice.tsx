import type { UseUpdaterResult } from '../../hooks/useUpdater';
import { formatByteCount, isNewerVersion } from '../../types/updater';
import { RefreshIcon, UploadIcon } from '../common/icons';

interface UpdaterNoticeProps {
  updater: UseUpdaterResult;
  onRequestInstall: () => void;
  onOpenSettings: () => void;
}

/**
 * Floating, dismissible update notification. Shown once per discovered version
 * until the user chooses Later; progress remains visible while an install the
 * user started is in flight.
 */
export function UpdaterNotice({
  updater,
  onRequestInstall,
  onOpenSettings,
}: UpdaterNoticeProps) {
  const { snapshot, noticeVisible, dismissNotice, busy } = updater;
  const update = snapshot.update;
  if (!noticeVisible || !update) {
    return null;
  }
  const inProgress =
    snapshot.state === 'downloading' || snapshot.state === 'installing';
  const progress = snapshot.progress;
  const percent =
    typeof progress?.percent === 'number' && Number.isFinite(progress.percent)
      ? Math.max(0, Math.min(100, progress.percent))
      : null;
  const newer = isNewerVersion(update.version, snapshot.currentVersion);

  return (
    <aside className="updater-notice" role="status" aria-live="polite">
      <div className="updater-notice__icon" aria-hidden="true">
        {inProgress ? <RefreshIcon size={17} /> : <UploadIcon size={17} />}
      </div>
      <div className="updater-notice__content">
        <div className="updater-notice__title">
          {snapshot.state === 'installing'
            ? `Installing Kordexa v${update.version}`
            : snapshot.state === 'downloading'
              ? `Downloading Kordexa v${update.version}`
              : `Kordexa v${update.version} is available`}
        </div>
        <div className="updater-notice__meta">
          {inProgress ? (
            <>
              {percent !== null ? `${percent.toFixed(0)}% · ` : ''}
              {formatByteCount(progress?.downloadedBytes ?? 0)}
              {progress?.totalBytes ? ` / ${formatByteCount(progress.totalBytes)}` : ''}
              {' · '}signature verified before install
            </>
          ) : (
            <>You are running v{snapshot.currentVersion}. Signed update · HTTPS manifest</>
          )}
        </div>
        {inProgress ? (
          <div
            className={`updater-progress__track${percent === null ? ' updater-progress__track--indeterminate' : ''}`}
            role="progressbar"
            aria-label="Update install progress"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent ?? undefined}
          >
            <div
              className="updater-progress__bar"
              style={percent === null ? undefined : { width: `${percent}%` }}
            />
          </div>
        ) : null}
        {!inProgress && newer ? (
          <div className="updater-notice__actions">
            <button
              type="button"
              className="button button--primary button--sm"
              onClick={onRequestInstall}
              disabled={busy}
            >
              Update Now
            </button>
            <button
              type="button"
              className="button button--ghost button--sm"
              onClick={dismissNotice}
            >
              Later
            </button>
            <button
              type="button"
              className="button button--ghost button--sm"
              onClick={onOpenSettings}
            >
              Details
            </button>
          </div>
        ) : null}
      </div>
    </aside>
  );
}
