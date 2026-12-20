import { useRef, useState } from 'react';
import type { ChangeEvent, DragEvent } from 'react';

import { getErrorMessage, importTacacs, previewTacacsImport } from '../../services/backend';
import type { ButtonIconColor, TacacsImportPreview } from '../../types/sync';
import { BUTTON_COLOR_MAP } from '../layout/BottomBar';
import { InfoIcon, KeyIcon, UploadIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

const MAX_IMPORT_BYTES = 5 * 1024 * 1024;

interface TacacsImportDialogProps {
  onImported: () => Promise<void> | void;
  onClose: () => void;
}

/**
 * Imports TACACS button-bar text files. File contents may be
 * chosen, dropped or pasted. Send strings are parsed in Rust and stored only
 * in the OS keyring; the preview intentionally never displays them.
 */
export function TacacsImportDialog({ onImported, onClose }: TacacsImportDialogProps) {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const previewRequestRef = useRef(0);

  const [content, setContent] = useState('');
  const [fileName, setFileName] = useState<string | null>(null);
  const [preview, setPreview] = useState<TacacsImportPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [resultWarnings, setResultWarnings] = useState<string[]>([]);
  const [dragActive, setDragActive] = useState(false);
  const [loadingPreview, setLoadingPreview] = useState(false);
  const [importing, setImporting] = useState(false);

  const requestPreview = async (text: string) => {
    const requestId = previewRequestRef.current + 1;
    previewRequestRef.current = requestId;
    setLoadingPreview(true);
    setError(null);
    setNotice(null);
    setResultWarnings([]);
    try {
      const next = await previewTacacsImport(text);
      if (previewRequestRef.current === requestId) {
        setPreview(next);
      }
    } catch (err) {
      if (previewRequestRef.current === requestId) {
        setPreview(null);
        setError(getErrorMessage(err));
      }
    } finally {
      if (previewRequestRef.current === requestId) {
        setLoadingPreview(false);
      }
    }
  };

  const loadFile = async (file: File) => {
    setError(null);
    setNotice(null);
    setResultWarnings([]);
    if (file.size > MAX_IMPORT_BYTES) {
      setPreview(null);
      setError('The TACACS file is larger than the 5 MB import limit.');
      return;
    }
    try {
      const text = await file.text();
      setFileName(file.name);
      setContent(text);
      setPreview(null);
      await requestPreview(text);
    } catch {
      setPreview(null);
      setError('Unable to read the selected TACACS file.');
    }
  };

  const handleFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (file) {
      void loadFile(file);
    }
  };

  const handleDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
    setDragActive(false);
    const file = event.dataTransfer.files?.[0];
    if (file) {
      void loadFile(file);
    }
  };

  const handleContentChange = (value: string) => {
    previewRequestRef.current += 1;
    setContent(value);
    setFileName(null);
    setPreview(null);
    setError(null);
    setNotice(null);
    setResultWarnings([]);
    setLoadingPreview(false);
  };

  const handlePreview = () => {
    if (!content.trim()) {
      setError('Choose a TACACS file or paste its contents first.');
      return;
    }
    void requestPreview(content);
  };

  const handleImport = async () => {
    if (!preview) {
      return;
    }
    setImporting(true);
    setError(null);
    setNotice(null);
    setResultWarnings([]);
    try {
      const result = await importTacacs(content);
      setResultWarnings(result.warnings);
      const skippedText = result.skipped > 0 ? ` Skipped ${result.skipped}.` : '';
      setNotice(
        `Imported ${result.imported} TACACS button${result.imported === 1 ? '' : 's'}.${skippedText}`,
      );
      setPreview(null);
      setContent('');
      setFileName(null);
      await onImported();
    } catch (err) {
      setError(getErrorMessage(err));
    } finally {
      setImporting(false);
    }
  };

  const handleClose = () => {
    if (!importing) {
      onClose();
    }
  };

  const handleColor = (color: ButtonIconColor | string): string =>
    BUTTON_COLOR_MAP[color as ButtonIconColor] ?? '#22c55e';

  return (
    <Modal
      title="Import TACACS Buttons"
      size="lg"
      onClose={handleClose}
      footer={
        <>
          <button
            type="button"
            className="button button--ghost"
            onClick={handleClose}
            disabled={importing}
          >
            Close
          </button>
          <button
            type="button"
            className="button button--ghost"
            onClick={handlePreview}
            disabled={!content.trim() || loadingPreview || importing}
          >
            <UploadIcon size={15} />
            {loadingPreview ? 'Checking…' : 'Preview'}
          </button>
          <button
            type="button"
            className="button button--primary"
            onClick={() => void handleImport()}
            disabled={!preview || preview.entries.length === 0 || importing}
          >
            <KeyIcon size={15} />
            {importing
              ? 'Importing…'
              : preview
                ? `Import ${preview.entries.length} button${preview.entries.length === 1 ? '' : 's'}`
                : 'Import'}
          </button>
        </>
      }
    >
      <div className="form-grid tacacs-import">
        {error ? (
          <p className="form-error" role="alert">
            <WarningIcon size={15} /> {error}
          </p>
        ) : null}
        {notice ? (
          <p className="form-note" role="status">
            <InfoIcon size={15} /> {notice}
          </p>
        ) : null}

        <div
          className={`tacacs-import__drop${dragActive ? ' tacacs-import__drop--active' : ''}`}
          onDragOver={(event) => {
            event.preventDefault();
            event.stopPropagation();
            setDragActive(true);
          }}
          onDragLeave={() => setDragActive(false)}
          onDrop={handleDrop}
        >
          <UploadIcon size={22} />
          <div>
            <strong>Drop a TACACS / button-bar text file here</strong>
            <p className="tacacs-import__hint">
              Supports files containing <code>Z:"Section"=…</code> headers and <code>SEND,</code>{' '}
              entries, including quoted fields and <code>\n</code> escapes.
            </p>
          </div>
          <input
            ref={fileInputRef}
            className="tacacs-import__file-input"
            type="file"
            accept=".ini,.txt,.cfg,.conf,text/plain"
            onChange={handleFileChange}
          />
          <button
            type="button"
            className="button button--sm"
            onClick={() => fileInputRef.current?.click()}
            disabled={loadingPreview || importing}
          >
            Choose file…
          </button>
        </div>

        {fileName ? (
          <p className="tacacs-import__file">
            Selected: <strong>{fileName}</strong>
          </p>
        ) : null}

        <label className="form-field">
          <span className="form-field__label">Or paste TACACS file contents</span>
          <textarea
            className="text-input"
            rows={5}
            value={content}
            onChange={(event) => handleContentChange(event.target.value)}
            placeholder={'Z:"Default"=00000001\n SEND,enable\\n<password>\\n,My Button,,,0,1,'}
            spellCheck={false}
            autoComplete="off"
            style={{ fontFamily: 'monospace' }}
            disabled={importing}
          />
        </label>

        <p className="tacacs-import__security">
          <KeyIcon size={14} />
          Send strings are stored only in the OS keyring. Previews never display secret values.
          Duplicate labels already present on this computer are skipped.
        </p>

        {preview ? (
          <div className="tacacs-import__preview">
            <div className="tacacs-import__summary">
              <strong>
                {preview.entries.length} button{preview.entries.length === 1 ? '' : 's'} ready to
                import
              </strong>
              {preview.skipped > 0 ? (
                <span className="meta-chip">{preview.skipped} skipped</span>
              ) : null}
            </div>
            <div className="tacacs-import__rows">
              {preview.entries.map((entry, index) => (
                <div key={`${entry.name}-${index}`} className="tacacs-import__row">
                  <span
                    className="tacacs-bar__dot"
                    style={{ backgroundColor: handleColor(entry.iconColor) }}
                    aria-hidden="true"
                  />
                  <span className="tacacs-import__name">{entry.name}</span>
                  <span className="meta-chip">{entry.buttonBar}</span>
                  <span className="tacacs-import__secret">
                    {entry.hasSecret ? 'Send string stored on import' : 'No send string'}
                  </span>
                </div>
              ))}
            </div>
          </div>
        ) : null}

        {preview && preview.warnings.length > 0 ? (
          <div className="tacacs-import__warnings" role="status">
            <strong>Warnings</strong>
            <ul>
              {preview.warnings.map((warning, index) => (
                <li key={`${warning}-${index}`}>{warning}</li>
              ))}
            </ul>
          </div>
        ) : null}

        {resultWarnings.length > 0 ? (
          <div className="tacacs-import__warnings" role="status">
            <strong>Import notes</strong>
            <ul>
              {resultWarnings.map((warning, index) => (
                <li key={`${warning}-${index}`}>{warning}</li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>
    </Modal>
  );
}
