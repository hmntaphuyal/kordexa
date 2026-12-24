import type { UseUpdaterResult } from '../../hooks/useUpdater';
import { formatByteCount } from '../../types/updater';
import { WarningIcon } from '../common/icons';
import {
  formatTimestamp,
  latestVersionLabel,
  updaterStatusLabel,
} from './updaterFormat';

interface UpdaterSectionProps {
  updater: UseUpdaterResult;
  onRequestInstall: () => void;
}

function ProgressBlock({ updater }: { updater: UseUpdaterResult }) {
  const { snapshot } = updater;
  if (snapshot.state !== 'downloading' && snapshot.state !== 'installing') {
    return null;
  }
  const progress = snapshot.progress;
  const percent =
    typeof progress?.percent === 'number' && Number.isFinite(progress.percent)
      ? Math.max(0, Math.min(100, progress.percent))
      : null;
  const total = progress?.totalBytes ?? null;
  const downloaded = progress?.downloadedBytes ?? 0;
  return (
    <div className="updater-progress" aria-live="polite">
      <div
        className={`updater-progress__track${percent === null ? ' updater-progress__track--indeterminate' : ''}`}
        role="progressbar"
        aria-label="Update progress"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent === undefined ? undefined : percent ?? undefined}
      >
        <div
          className="updater-progress__bar"
          style={percent === null ? undefined : { width: `${percent}%` }}
        />
      </div>
      <div className="updater-progress__meta">
        {percent !== null ? <span>{percent.toFixed(0)}%</span> : <span>Working…</span>}
        <span>
          {formatByteCount(downloaded)}
          {total !== null ? ` / ${formatByteCount(total)}` : ''}
        </span>
      </div>
    </div>
  );
}

/**
 * Settings-panel updater controls: current/latest versions, timestamps,
 * automatic checks, manual check, conditional install/later actions, release
 * notes, progress and meaningful status/errors.
 */
export function UpdaterSection({ updater, onRequestInstall }: UpdaterSectionProps) {
  const { snapshot, autoChecks, setAutoChecks, checkNow, dismissNotice } = updater;
  const update = snapshot.update;
  const newerAvailable = updater.updateAvailable;
  const latest = latestVersionLabel(
    snapshot.currentVersion,
    snapshot.state,
    update && newerAvailable ? update.version : null,
  );
  const inProgress =
    snapshot.state === 'downloading' || snapshot.state === 'installing';
  const status = updaterStatusLabel(
    snapshot.state,
    update?.version ?? null,
    snapshot.error,
  );

  return (
    <section className="settings-section" aria-labelledby="settings-updates">
      <h3 id="settings-updates" className="settings-section__title">
        Updates
      </h3>
      <p className="settings-section__desc">
        Updates are downloaded over HTTPS and verified with the embedded Tauri updater public
        key before installation. Invalid or unsigned packages are rejected.
      </p>

      <div className="updater-summary" aria-live="polite">
        <div className="updater-version-grid">
          <div>
            <span className="updater-label">Current version</span>
            <span className="updater-value">v{snapshot.currentVersion}</span>
          </div>
          <div>
            <span className="updater-label">Latest version</span>
            <span className="updater-value">{latest}</span>
          </div>
        </div>
        <div className="updater-status-line">
          <span
            className={`updater-status-dot${
              snapshot.state === 'available'
                ? ' updater-status-dot--available'
                : snapshot.state === 'error'
                  ? ' updater-status-dot--error'
                  : snapshot.state === 'up-to-date'
                    ? ' updater-status-dot--ok'
                    : ''
            }`}
            aria-hidden="true"
          />
          <span>{status}</span>
        </div>
        <div className="updater-meta">
          <span>Last checked: {formatTimestamp(snapshot.lastCheckedAtMs)}</span>
          {update?.publishedAtMs && newerAvailable ? (
            <span>Release published: {formatTimestamp(update.publishedAtMs)}</span>
          ) : null}
        </div>
      </div>

      <label className="settings-checkbox">
        <input
          type="checkbox"
          checked={autoChecks}
          onChange={(event) => setAutoChecks(event.target.checked)}
        />
        <span>
          Check for updates automatically
          <span className="settings-checkbox__hint">
            At most once every 24 hours on launch. Manual checks are always available.
          </span>
        </span>
      </label>

      <div className="updater-actions">
        <button
          type="button"
          className="button button--sm"
          onClick={() => void checkNow()}
          disabled={updater.busy}
        >
          {snapshot.state === 'checking' ? 'Checking…' : 'Check for Updates'}
        </button>
        {newerAvailable ? (
          <>
            <button
              type="button"
              className="button button--primary button--sm"
              onClick={onRequestInstall}
              disabled={updater.busy}
            >
              Update Now
            </button>
            <button
              type="button"
              className="button button--ghost button--sm"
              onClick={dismissNotice}
              disabled={updater.busy}
            >
              Later
            </button>
          </>
        ) : null}
      </div>

      <ProgressBlock updater={updater} />

      {snapshot.error && snapshot.state === 'error' ? (
        <div className="settings-warning" role="alert">
          <WarningIcon size={16} />
          <span>{snapshot.error}</span>
        </div>
      ) : null}

      {newerAvailable && update?.notes ? (
        <div className="updater-notes">
          <h4 className="updater-notes__title">Release notes</h4>
          <pre className="updater-notes__body">{update.notes}</pre>
        </div>
      ) : null}

      {newerAvailable ? (
        <p className="settings-row__hint">
          Update Now downloads the package, verifies its signature and restarts Kordexa.
          {inProgress ? ' Keep Kordexa open until installation finishes.' : ''}
        </p>
      ) : null}
    </section>
  );
}
