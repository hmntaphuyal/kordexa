import { useState } from 'react';
import type { FormEvent } from 'react';

import { getErrorMessage } from '../../services/backend';
import type { FolderDraft, SessionFolder } from '../../types/session';
import { InfoIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface FolderFormDialogProps {
  mode: 'add' | 'edit';
  folder: SessionFolder | null;
  initialParentId: string | null;
  onSave: (draft: FolderDraft) => Promise<void>;
  onClose: () => void;
}

export function FolderFormDialog({
  mode,
  folder,
  initialParentId,
  onSave,
  onClose,
}: FolderFormDialogProps) {
  const [name, setName] = useState(folder?.name ?? '');
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const title = mode === 'add' ? 'New folder' : 'Rename folder';
  const submitLabel = mode === 'add' ? 'Add folder' : 'Save changes';
  const parentId = folder?.parentId ?? initialParentId ?? null;

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmedName = name.trim();
    if (!trimmedName) {
      setError('Folder name is required.');
      return;
    }
    setError(null);
    setSaving(true);
    let saved = false;
    try {
      await onSave({ name: trimmedName, parentId });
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
            form="folder-form"
            className="button button--primary"
            disabled={saving}
          >
            {saving ? 'Saving…' : submitLabel}
          </button>
        </>
      }
    >
      <form
        id="folder-form"
        className="form-grid"
        onSubmit={(event) => void handleSubmit(event)}
        noValidate
      >
        <label className="form-field">
          <span className="form-field__label">Folder name</span>
          <input
            className="text-input"
            type="text"
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="e.g. Distribution Layer"
            autoComplete="off"
            disabled={saving}
          />
        </label>

        {error ? (
          <p className="form-error" role="alert">
            {error}
          </p>
        ) : null}

        <p className="form-note">
          <InfoIcon size={14} />
          <span>Folders are stored in the local Kordexa SQLite database.</span>
        </p>
      </form>
    </Modal>
  );
}
