import { useEffect, useMemo, useRef, useState } from 'react';

import {
  commitSecureCrtImport,
  getErrorMessage,
  previewSecureCrtImport,
} from '../../services/backend';
import type { ImportPreview, ImportReport } from '../../types/import';
import { formatProtocol } from '../../services/sessionFormat';
import { InfoIcon, UploadIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface ImportDialogProps {
  onImported: () => Promise<void> | void;
  onClose: () => void;
}

const MAX_IMPORT_BYTES = 128 * 1024 * 1024;
const SESSION_PAGE_SIZE = 200;

type BusyState = 'idle' | 'reading' | 'previewing' | 'importing';

export function ImportDialog({ onImported, onClose }: ImportDialogProps) {
  const [fileName, setFileName] = useState<string | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [choices, setChoices] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<BusyState>('idle');
  const [error, setError] = useState<string | null>(null);
  const [sessionFilter, setSessionFilter] = useState('');
  const [showAllSessions, setShowAllSessions] = useState(false);
  const xmlRef = useRef<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  useEffect(
    () => () => {
      // Drop the export contents as soon as the dialog closes.
      xmlRef.current = null;
    },
    [],
  );

  const reset = () => {
    xmlRef.current = null;
    setFileName(null);
    setPreview(null);
    setReport(null);
    setChoices({});
    setError(null);
    setSessionFilter('');
    setShowAllSessions(false);
    if (fileInputRef.current) {
      fileInputRef.current.value = '';
    }
  };

  const handleFile = async (file: File | undefined) => {
    if (!file) {
      return;
    }
    reset();
    setFileName(file.name);
    if (file.size > MAX_IMPORT_BYTES) {
      setError('The selected XML file is larger than the 128 MB import limit.');
      return;
    }
    setBusy('reading');
    try {
      const text = await file.text();
      xmlRef.current = text;
      setBusy('previewing');
      const nextPreview = await previewSecureCrtImport(text);
      setPreview(nextPreview);
      const defaults: Record<string, string> = {};
      for (const conflict of nextPreview.conflicts) {
        defaults[conflict.id] = conflict.defaultAction;
      }
      setChoices(defaults);
    } catch (importError) {
      xmlRef.current = null;
      setPreview(null);
      setError(getErrorMessage(importError));
    } finally {
      setBusy('idle');
    }
  };

  const handleCommit = async () => {
    if (!preview || !xmlRef.current) {
      return;
    }
    setBusy('importing');
    setError(null);
    try {
      const result = await commitSecureCrtImport(xmlRef.current, {
        conflictResolutions: choices,
      });
      setReport(result);
      await onImported();
    } catch (importError) {
      setError(getErrorMessage(importError));
    } finally {
      setBusy('idle');
    }
  };

  const filteredSessions = useMemo(() => {
    if (!preview) {
      return [];
    }
    const query = sessionFilter.trim().toLowerCase();
    if (!query) {
      return preview.sessions;
    }
    return preview.sessions.filter((session) => {
      const haystack = `${session.name} ${session.host} ${session.folderPath} ${session.protocol}`.toLowerCase();
      return haystack.includes(query);
    });
  }, [preview, sessionFilter]);

  const visibleSessions = showAllSessions
    ? filteredSessions
    : filteredSessions.slice(0, SESSION_PAGE_SIZE);

  const working = busy !== 'idle';

  const footer = report ? (
    <button type="button" className="button button--primary" onClick={onClose}>
      Done
    </button>
  ) : (
    <>
      <button type="button" className="button button--ghost" onClick={onClose} disabled={busy === 'importing'}>
        Cancel
      </button>
      <button
        type="button"
        className="button button--primary"
        disabled={!preview || working}
        onClick={() => void handleCommit()}
      >
        {busy === 'importing' ? 'Importing…' : 'Import selected sessions'}
      </button>
    </>
  );

  return (
    <Modal title="Import SecureCRT sessions (XML)" size="lg" onClose={onClose} footer={footer}>
      <div className="import-dialog">
        <div className="import-dialog__picker">
          <label className="button button--ghost import-dialog__pick">
            <UploadIcon size={14} />
            <span>{working ? 'Working…' : 'Choose SecureCRT XML export'}</span>
            <input
              ref={fileInputRef}
              type="file"
              accept=".xml,text/xml,application/xml"
              disabled={working}
              onChange={(event) => void handleFile(event.target.files?.[0])}
            />
          </label>
          <span className="import-dialog__file">
            {fileName ?? 'No file selected. Nothing is read until you choose a file.'}
          </span>
        </div>

        <p className="form-note">
          <InfoIcon size={14} />
          <span>
            Only the Sessions tree is read, in memory. SecureCRT encrypted/obfuscated passwords and
            other credential values are discarded and never stored. Nothing is written to SQLite
            until you confirm the import.
          </span>
        </p>

        {busy === 'reading' || busy === 'previewing' ? (
          <p className="import-dialog__status" role="status">
            {busy === 'reading' ? 'Reading XML export…' : 'Analyzing sessions, folders and conflicts…'}
          </p>
        ) : null}

        {error ? (
          <p className="form-error import-dialog__error" role="alert">
            {error}
          </p>
        ) : null}

        {report ? (
          <section className="import-report" aria-label="Import report">
            <h3 className="import-section__title">Import complete</h3>
            <div className="import-stats">
              <div className="import-stat">
                <span className="import-stat__value">{report.importedSessions}</span>
                <span className="import-stat__label">Sessions imported</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{report.createdFolders}</span>
                <span className="import-stat__label">Folders created</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{report.reusedFolders}</span>
                <span className="import-stat__label">Folders reused</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{report.skippedSessions}</span>
                <span className="import-stat__label">Sessions skipped</span>
              </div>
            </div>
            <p className="import-report__line">
              Telnet sessions imported: {report.supportedSessionsImported}. Imported unsupported
              protocol sessions preserved as metadata only: {report.unsupportedSessionsImported}.
              Conflicts resolved: {report.conflictsResolved}.
            </p>
            <p className="import-report__line">
              By protocol:{' '}
              {Object.entries(report.importedByProtocol)
                .map(([protocol, count]) => `${formatProtocol(protocol)}: ${count}`)
                .join(', ') || 'none'}
            </p>
            {report.warnings.length > 0 ? (
              <div className="import-callout import-callout--warning">
                <strong>Warnings</strong>
                <ul>
                  {report.warnings.map((warning) => (
                    <li key={warning}>{warning}</li>
                  ))}
                </ul>
              </div>
            ) : null}
            {report.skipped.length > 0 ? (
              <div className="import-callout">
                <strong>Skipped sessions ({report.skipped.length})</strong>
                <div className="import-scroll import-scroll--short">
                  <ul>
                    {report.skipped.map((item, index) => (
                      <li key={`${item.name}-${index}`}>
                        <strong>{item.name}</strong>
                        {item.folderPath ? ` · ${item.folderPath}` : ' · top level'} — {item.reason}
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            ) : null}
            {report.errors.length > 0 ? (
              <div className="import-callout import-callout--danger">
                <strong>Errors ({report.errors.length})</strong>
                <ul>
                  {report.errors.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
            ) : null}
          </section>
        ) : null}

        {preview && !report ? (
          <>
            <div className="import-stats">
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.totalSessions}</span>
                <span className="import-stat__label">Sessions found</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.importableSessions}</span>
                <span className="import-stat__label">Importable</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.supportedSessions}</span>
                <span className="import-stat__label">Telnet (usable)</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.unsupportedSessions}</span>
                <span className="import-stat__label">Unsupported protocol</span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.folderCount}</span>
                <span className="import-stat__label">
                  Folders ({preview.summary.newFolderCount} new, {preview.summary.existingFolderCount}{' '}
                  existing)
                </span>
              </div>
              <div className="import-stat">
                <span className="import-stat__value">{preview.summary.invalidSessions}</span>
                <span className="import-stat__label">Invalid (skipped)</span>
              </div>
            </div>

            <p className="import-dialog__meta">
              SecureCRT export version {preview.sourceVersion}. {preview.summary.conflictCount}{' '}
              conflict groups; {preview.summary.unsupportedPropertyCount} unsupported/extra property
              types are preserved as metadata or reported below.
            </p>

            {preview.warnings.length > 0 ? (
              <div className="import-callout import-callout--warning" role="status">
                <strong>Important limitations</strong>
                <ul>
                  {preview.warnings.map((warning) => (
                    <li key={warning}>{warning}</li>
                  ))}
                </ul>
              </div>
            ) : null}

            {preview.features.length > 0 ? (
              <section className="import-section">
                <h3 className="import-section__title">Feature summary</h3>
                <ul className="import-features">
                  {preview.features.map((feature) => (
                    <li key={feature.id}>
                      <strong>
                        {feature.label} ({feature.count})
                      </strong>
                      <span>{feature.note}</span>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}

            {preview.conflicts.length > 0 ? (
              <section className="import-section">
                <h3 className="import-section__title">
                  Duplicate names &amp; conflicts ({preview.conflicts.length})
                </h3>
                <p className="import-section__hint">
                  Choose how each conflicting name group should be handled. Existing sessions are
                  not modified or overwritten.
                </p>
                <div className="import-scroll import-conflicts">
                  {preview.conflicts.map((conflict) => (
                    <div className="import-conflict" key={conflict.id}>
                      <div className="import-conflict__info">
                        <strong>{conflict.name}</strong>
                        <span>
                          {conflict.importedCount > 1
                            ? `${conflict.importedCount} sessions share this name`
                            : 'Session name already exists'}
                          {conflict.existingInDatabase ? ' · existing in Kordexa' : ''}
                        </span>
                        {conflict.folders.length > 0 ? (
                          <span className="import-conflict__folders">
                            {conflict.folders.slice(0, 3).join(' · ')}
                            {conflict.folders.length > 3
                              ? ` · +${conflict.folders.length - 3} more`
                              : ''}
                          </span>
                        ) : null}
                      </div>
                      <select
                        className="text-input select-input import-conflict__select"
                        aria-label={`Conflict handling for ${conflict.name}`}
                        value={choices[conflict.id] ?? conflict.defaultAction}
                        disabled={busy === 'importing'}
                        onChange={(event) =>
                          setChoices((current) => ({
                            ...current,
                            [conflict.id]: event.target.value,
                          }))
                        }
                      >
                        <option value="skip">
                          {conflict.existingInDatabase
                            ? 'Skip import'
                            : `Keep first, skip ${Math.max(0, conflict.importedCount - 1)} duplicate${
                                conflict.importedCount - 1 === 1 ? '' : 's'
                              }`}
                        </option>
                        <option value="rename">Import with unique suffix</option>
                      </select>
                    </div>
                  ))}
                </div>
              </section>
            ) : null}

            <section className="import-section">
              <div className="import-section__header">
                <h3 className="import-section__title">Sessions preview ({preview.sessions.length})</h3>
                <input
                  className="text-input import-section__filter"
                  type="text"
                  value={sessionFilter}
                  onChange={(event) => setSessionFilter(event.target.value)}
                  placeholder="Filter preview…"
                  aria-label="Filter session preview"
                  spellCheck={false}
                />
              </div>
              <div className="import-scroll import-sessions">
                <table className="import-table">
                  <thead>
                    <tr>
                      <th scope="col">Name</th>
                      <th scope="col">Folder</th>
                      <th scope="col">Target</th>
                      <th scope="col">Protocol</th>
                      <th scope="col">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {visibleSessions.map((session, index) => (
                      <tr key={`${session.name}-${session.folderPath}-${index}`}>
                        <td>{session.name}</td>
                        <td>{session.folderPath || 'Top level'}</td>
                        <td>
                          {session.host || '—'}
                          {session.port ? `:${session.port}` : ''}
                        </td>
                        <td>
                          {formatProtocol(session.protocol)}
                          {!session.supported ? ' · unsupported' : ''}
                        </td>
                        <td>
                          <span className={`import-status import-status--${session.status}`}>
                            {session.status === 'error'
                              ? `Invalid: ${session.message ?? 'invalid session'}`
                              : session.status === 'conflict'
                                ? 'Name conflict'
                                : session.supported
                                  ? 'Ready'
                                  : 'Metadata only'}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {visibleSessions.length === 0 ? (
                  <p className="import-section__hint">No sessions match the filter.</p>
                ) : null}
              </div>
              {!showAllSessions && filteredSessions.length > SESSION_PAGE_SIZE ? (
                <button
                  type="button"
                  className="button button--ghost button--sm import-section__more"
                  onClick={() => setShowAllSessions(true)}
                >
                  Show all {filteredSessions.length} sessions
                </button>
              ) : null}
            </section>

            {preview.unsupportedProperties.length > 0 ? (
              <section className="import-section">
                <details>
                  <summary className="import-section__summary">
                    Unsupported / extra SecureCRT properties ({preview.unsupportedProperties.length})
                  </summary>
                  <p className="import-section__hint">
                    These properties are listed for transparency. Most are stored in each session's
                    metadata (never as runnable functionality); unsupported protocol settings are
                    clearly labelled and are not converted to Telnet.
                  </p>
                  <div className="import-scroll import-properties">
                    <table className="import-table">
                      <thead>
                        <tr>
                          <th scope="col">Property</th>
                          <th scope="col">Category</th>
                          <th scope="col">Present</th>
                          <th scope="col">Non-empty</th>
                          <th scope="col">Handling</th>
                        </tr>
                      </thead>
                      <tbody>
                        {preview.unsupportedProperties.map((property) => (
                          <tr key={property.name} title={property.note}>
                            <td>{property.name}</td>
                            <td>{property.category}</td>
                            <td>{property.sessionsPresent}</td>
                            <td>{property.sessionsWithValue}</td>
                            <td>{property.handling}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </details>
              </section>
            ) : null}
          </>
        ) : null}

        {!report && !preview && !error && busy === 'idle' ? (
          <p className="import-dialog__hint">
            <WarningIcon size={14} />
            Corrupted or non-SecureCRT files are rejected before any database change. Supported
            transfer: session names, nested folders, host/port, Telnet terminal settings, username,
            timeout defaults and metadata. Unsupported protocols, login scripts and credentials are
            never silently converted or stored as usable features.
          </p>
        ) : null}
      </div>
    </Modal>
  );
}
