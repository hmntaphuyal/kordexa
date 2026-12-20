import { useState } from 'react';

import { getErrorMessage } from '../../services/backend';
import { Modal } from './Modal';

interface ConfirmDialogProps {
  title: string;
  message: string;
  confirmLabel: string;
  onConfirm: () => void | Promise<void>;
  onCancel: () => void;
}

export function ConfirmDialog({
  title,
  message,
  confirmLabel,
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleConfirm = async () => {
    setBusy(true);
    setError(null);
    try {
      await onConfirm();
      onCancel();
    } catch (operationError) {
      setError(getErrorMessage(operationError));
      setBusy(false);
    }
  };

  return (
    <Modal
      title={title}
      onClose={() => {
        if (!busy) {
          onCancel();
        }
      }}
      footer={
        <>
          <button
            type="button"
            className="button button--ghost"
            onClick={onCancel}
            disabled={busy}
          >
            Cancel
          </button>
          <button
            type="button"
            className="button button--danger"
            onClick={() => void handleConfirm()}
            disabled={busy}
          >
            {busy ? 'Working…' : confirmLabel}
          </button>
        </>
      }
    >
      <p className="modal__message">{message}</p>
      {error ? (
        <p className="form-error form-error--dialog" role="alert">
          {error}
        </p>
      ) : null}
    </Modal>
  );
}
