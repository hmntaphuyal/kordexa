import { useState } from 'react';
import type { FormEvent } from 'react';

import type { TemporaryConnectionDraft } from '../../types/session';
import { BoltIcon, InfoIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface TemporaryConnectionDialogProps {
  onSubmit: (draft: TemporaryConnectionDraft) => void;
  onClose: () => void;
}

export function TemporaryConnectionDialog({
  onSubmit,
  onClose,
}: TemporaryConnectionDialogProps) {
  const [host, setHost] = useState('');
  const [port, setPort] = useState('23');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [terminalType, setTerminalType] = useState('xterm-256color');
  const [timeoutSeconds, setTimeoutSeconds] = useState('30');
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmedHost = host.trim();
    const parsedPort = Number.parseInt(port, 10);
    const trimmedTerminalType = terminalType.trim();
    const parsedTimeout = Number.parseInt(timeoutSeconds, 10);

    if (!trimmedHost) {
      setError('Host or IP address is required.');
      return;
    }
    if (/\s/.test(trimmedHost) || /[\u0000-\u001f\u007f]/.test(trimmedHost)) {
      setError('Host must not contain spaces or control characters.');
      return;
    }
    if (trimmedHost.length > 255) {
      setError('Host must be 255 characters or fewer.');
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

    const trimmedUsername = username.trim();
    const draft: TemporaryConnectionDraft = {
      host: trimmedHost,
      port: parsedPort,
      terminalType: trimmedTerminalType,
      timeoutSeconds: parsedTimeout,
    };
    if (trimmedUsername) {
      draft.username = trimmedUsername;
    }
    if (password.length > 0) {
      draft.password = password;
    }
    setError(null);
    onSubmit(draft);
    onClose();
  };

  return (
    <Modal
      title="Temporary Telnet connection"
      size="md"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="button button--ghost" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" form="temporary-connection-form" className="button button--primary">
            <BoltIcon size={15} />
            Review and connect
          </button>
        </>
      }
    >
      <form
        id="temporary-connection-form"
        className="form-grid"
        onSubmit={handleSubmit}
        noValidate
      >
        <p className="form-note">
          <InfoIcon size={16} />
          <span>
            This connection is temporary. It will not create or modify any SQLite session or
            folder, and its password stays in memory only and is discarded when the tab closes.
          </span>
        </p>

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
              autoFocus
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
            />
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
            />
          </label>
          <label className="form-field form-field--grow">
            <span className="form-field__label">Password (optional, memory only)</span>
            <input
              className="text-input"
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              placeholder="Not saved"
              autoComplete="off"
              spellCheck={false}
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
            />
          </label>
        </div>

        {error ? (
          <p className="form-error" role="alert">
            {error}
          </p>
        ) : null}

        <p className="form-warning">
          <WarningIcon size={16} />
          <span>
            Telnet is unencrypted. You will see a security warning to confirm before the connection
            opens.
          </span>
        </p>
      </form>
    </Modal>
  );
}
