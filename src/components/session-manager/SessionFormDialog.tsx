import { useState } from 'react';
import type { FormEvent } from 'react';

import { getErrorMessage } from '../../services/backend';
import { buildFolderOptions } from '../../services/sessionTree';
import type { SavedSession, SessionDraft, SessionFolder } from '../../types/session';
import { InfoIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface SessionFormDialogProps {
  mode: 'add' | 'edit';
  session: SavedSession | null;
  initialFolderId: string | null;
  folders: SessionFolder[];
  onSave: (draft: SessionDraft) => Promise<void>;
  onClose: () => void;
}

export function SessionFormDialog({
  mode,
  session,
  initialFolderId,
  folders,
  onSave,
  onClose,
}: SessionFormDialogProps) {
  const [name, setName] = useState(session?.name ?? '');
  const [host, setHost] = useState(session?.host ?? '');
  const [port, setPort] = useState(String(session?.port ?? 23));
  const [username, setUsername] = useState(session?.username ?? '');
  const [password, setPassword] = useState('');
  const [removeCredential, setRemoveCredential] = useState(false);
  const [folderId, setFolderId] = useState(session?.folderId ?? initialFolderId ?? '');
  const [terminalType, setTerminalType] = useState(session?.terminalType ?? 'xterm-256color');
  const [timeoutSeconds, setTimeoutSeconds] = useState(String(session?.timeoutSeconds ?? 30));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const folderOptions = buildFolderOptions(folders);
  const title = mode === 'add' ? 'New session' : 'Edit session';
  const submitLabel = mode === 'add' ? 'Add session' : 'Save changes';
  const hasSavedCredential = Boolean(session?.hasCredential);

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmedName = name.trim();
    const trimmedHost = host.trim();
    const parsedPort = Number.parseInt(port, 10);
    const trimmedTerminalType = terminalType.trim();
    const parsedTimeout = Number.parseInt(timeoutSeconds, 10);

    if (!trimmedName) {
      setError('Session name is required.');
      return;
    }
    if (!trimmedHost) {
      setError('Host or IP address is required.');
      return;
    }
    if (!/^\d+$/.test(port.trim()) || parsedPort < 1 || parsedPort > 65535) {
      setError('Port must be a whole number between 1 and 65535.');
      return;
    }
    if (!trimmedTerminalType) {
      setError('Terminal type is required.');
      return;
    }
    if (!/^\d+$/.test(timeoutSeconds.trim()) || parsedTimeout < 1 || parsedTimeout > 3600) {
      setError('Timeout must be a whole number between 1 and 3600 seconds.');
      return;
    }
    if (removeCredential && password.length > 0) {
      setError('Choose either a new password or remove the saved credential, not both.');
      return;
    }

    const draft: SessionDraft = {
      name: trimmedName,
      host: trimmedHost,
      port: parsedPort,
      folderId: folderId || null,
      username: username.trim() || null,
      terminalType: trimmedTerminalType,
      timeoutSeconds: parsedTimeout,
      protocol: 'telnet',
      ...(password.length > 0 ? { password } : {}),
      ...(removeCredential ? { clearCredential: true } : {}),
    };

    setError(null);
    setSaving(true);
    let saved = false;
    try {
      await onSave(draft);
      saved = true;
      onClose();
    } catch (saveError) {
      setError(getErrorMessage(saveError));
    } finally {
      if (!saved) {
        setSaving(false);
      }
    }
  };

  return (
    <Modal
      title={title}
      onClose={() => {
        if (!saving) {
          onClose();
        }
      }}
      footer={
        <>
          <button
            type="button"
            className="button button--ghost"
            onClick={onClose}
            disabled={saving}
          >
            Cancel
          </button>
          <button
            type="submit"
            form="session-form"
            className="button button--primary"
            disabled={saving}
          >
            {saving ? 'Saving…' : submitLabel}
          </button>
        </>
      }
    >
      <form
        id="session-form"
        className="form-grid"
        onSubmit={(event) => void handleSubmit(event)}
        noValidate
      >
        <label className="form-field">
          <span className="form-field__label">Session name</span>
          <input
            className="text-input"
            type="text"
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="e.g. OLT-03 · North POP"
            autoComplete="off"
            disabled={saving}
          />
        </label>

        <div className="form-row">
          <label className="form-field form-field--grow">
            <span className="form-field__label">Host / IP address</span>
            <input
              className="text-input"
              type="text"
              value={host}
              onChange={(event) => setHost(event.target.value)}
              placeholder="192.168.1.1"
              autoComplete="off"
              spellCheck={false}
              disabled={saving}
            />
          </label>
          <label className="form-field form-field--port">
            <span className="form-field__label">Port</span>
            <input
              className="text-input"
              type="text"
              inputMode="numeric"
              value={port}
              onChange={(event) => setPort(event.target.value)}
              placeholder="23"
              autoComplete="off"
              disabled={saving}
            />
          </label>
        </div>

        <div className="form-row">
          <div className="form-field form-field--grow">
            <span className="form-field__label">Protocol</span>
            <div className="form-static">
              Telnet <span className="form-static__hint">unencrypted</span>
            </div>
          </div>
          <label className="form-field form-field--grow">
            <span className="form-field__label">Folder</span>
            <select
              className="text-input select-input"
              value={folderId}
              onChange={(event) => setFolderId(event.target.value)}
              disabled={saving}
            >
              <option value="">No folder (root)</option>
              {folderOptions.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="form-row">
          <label className="form-field form-field--grow">
            <span className="form-field__label">Username (optional)</span>
            <input
              className="text-input"
              type="text"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
              placeholder="admin"
              autoComplete="off"
              spellCheck={false}
              disabled={saving}
            />
          </label>
          <label className="form-field form-field--grow">
            <span className="form-field__label">Password (optional)</span>
            <input
              className="text-input"
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              placeholder={
                hasSavedCredential ? 'Leave blank to keep saved password' : 'Enter password to store securely'
              }
              autoComplete="new-password"
              spellCheck={false}
              disabled={saving || removeCredential}
            />
          </label>
        </div>

        <div className="form-row">
          <label className="form-field form-field--grow">
            <span className="form-field__label">Terminal type</span>
            <input
              className="text-input"
              type="text"
              value={terminalType}
              onChange={(event) => setTerminalType(event.target.value)}
              placeholder="xterm-256color"
              autoComplete="off"
              spellCheck={false}
              disabled={saving}
            />
          </label>
          <label className="form-field form-field--port">
            <span className="form-field__label">Timeout (s)</span>
            <input
              className="text-input"
              type="text"
              inputMode="numeric"
              value={timeoutSeconds}
              onChange={(event) => setTimeoutSeconds(event.target.value)}
              placeholder="30"
              autoComplete="off"
              disabled={saving}
            />
          </label>
        </div>

        {hasSavedCredential ? (
          <label className="form-checkbox">
            <input
              type="checkbox"
              checked={removeCredential}
              onChange={(event) => {
                const checked = event.target.checked;
                setRemoveCredential(checked);
                if (checked) {
                  setPassword('');
                }
              }}
              disabled={saving}
            />
            <span>Remove saved credential from the OS credential manager</span>
          </label>
        ) : null}

        {error ? (
          <p className="form-error" role="alert">
            {error}
          </p>
        ) : null}

        <p className="form-note">
          <InfoIcon size={16} />
          <span>
            Saved to the local SQLite database. Passwords go only to your operating system
            credential manager and are never written to SQLite or local storage.
          </span>
        </p>
      </form>
    </Modal>
  );
}
