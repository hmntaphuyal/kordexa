import { useCallback, useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';

import {
  createTacacs,
  deleteTacacs,
  executeTacacsButton,
  getErrorMessage,
  getTacacsSendString,
  listTacacs,
  updateTacacs,
} from '../../services/backend';
import type { ButtonIconColor, TacacsCredential } from '../../types/sync';
import { BUTTON_COLOR_MAP } from '../layout/BottomBar';
import { EditIcon, InfoIcon, KeyIcon, TrashIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface TacacsDialogProps {
  activeConnectionId: string | null;
  initialEditId?: string | null;
  onChanged?: () => Promise<void> | void;
  onClose: () => void;
}

const COLOR_OPTIONS: Array<{ value: ButtonIconColor; label: string }> = [
  { value: 'green', label: 'Green' },
  { value: 'blue', label: 'Blue' },
  { value: 'red', label: 'Red' },
  { value: 'yellow', label: 'Yellow' },
  { value: 'magenta', label: 'Magenta' },
  { value: 'cyan', label: 'Cyan' },
  { value: 'gray', label: 'Gray' },
  { value: 'black', label: 'Black' },
];

/**
 * TACACS / OLT CLI Send String button dialog.
 *
 * Send Strings (e.g. `enable\n<password>\n`) are
 * stored ONLY in the OS keyring — never in SQLite or logs.
 *
 * The `Sync` checkbox belongs to each entry and is checked by default on create.
 */
export function TacacsDialog({
  activeConnectionId,
  initialEditId = null,
  onChanged,
  onClose,
}: TacacsDialogProps) {
  const [entries, setEntries] = useState<TacacsCredential[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const editRequestRef = useRef(0);

  const [label, setLabel] = useState('');
  const [sendString, setSendString] = useState('');
  const [loadingSendString, setLoadingSendString] = useState(false);
  const [iconColor, setIconColor] = useState<ButtonIconColor>('green');
  const [buttonBar, setButtonBar] = useState('Default');
  const [description, setDescription] = useState('');
  const [disableTooltip, setDisableTooltip] = useState(false);
  const [syncEnabled, setSyncEnabled] = useState(true);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await listTacacs();
      setEntries(data);
      return data;
    } catch (err) {
      setError(getErrorMessage(err));
      return [];
    } finally {
      setLoading(false);
    }
  }, []);

  const startEdit = useCallback((entry: TacacsCredential) => {
    const requestId = editRequestRef.current + 1;
    editRequestRef.current = requestId;
    setEditingId(entry.id);
    setLabel(entry.name);
    setSendString('');
    setIconColor(entry.iconColor ?? 'green');
    setButtonBar(entry.buttonBar || 'Default');
    setDescription(entry.description ?? '');
    setDisableTooltip(entry.disableTooltip);
    setSyncEnabled(entry.syncEnabled);
    setNotice(null);
    setError(null);
    if (!entry.hasPassword) {
      setLoadingSendString(false);
      return;
    }
    setLoadingSendString(true);
    void getTacacsSendString(entry.id)
      .then((secret) => {
        if (editRequestRef.current === requestId) {
          setSendString(secret ?? '');
        }
      })
      .catch((err) => {
        if (editRequestRef.current === requestId) {
          setError(getErrorMessage(err));
        }
      })
      .finally(() => {
        if (editRequestRef.current === requestId) {
          setLoadingSendString(false);
        }
      });
  }, []);

  useEffect(() => {
    void load().then((data) => {
      if (initialEditId) {
        const match = data.find((entry) => entry.id === initialEditId);
        if (match) {
          startEdit(match);
        }
      }
    });
  }, [initialEditId, load, startEdit]);

  const resetForm = () => {
    editRequestRef.current += 1;
    setLoadingSendString(false);
    setEditingId(null);
    setLabel('');
    setSendString('');
    setIconColor('green');
    setButtonBar('Default');
    setDescription('');
    setDisableTooltip(false);
    setSyncEnabled(true);
  };

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const payload = {
        name: label.trim(),
        password: sendString.length > 0 ? sendString : undefined,
        functionType: 'send_string',
        iconColor,
        buttonBar: buttonBar.trim() || 'Default',
        description: description.trim() || undefined,
        disableTooltip,
        syncEnabled,
      };
      if (editingId) {
        await updateTacacs(editingId, payload);
        setNotice('Button updated.');
      } else {
        await createTacacs(payload);
        setNotice('TACACS Send String button added to bottom bar.');
      }
      resetForm();
      await load();
      await onChanged?.();
    } catch (err) {
      setError(getErrorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (entry: TacacsCredential) => {
    setError(null);
    setNotice(null);
    try {
      await deleteTacacs(entry.id);
      if (editingId === entry.id) {
        resetForm();
      }
      setNotice(`Removed “${entry.name}”.`);
      await load();
      await onChanged?.();
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleRun = async (entry: TacacsCredential) => {
    if (!activeConnectionId) return;
    setError(null);
    setNotice(null);
    try {
      let clip: string | undefined;
      try {
        clip = await navigator.clipboard.readText();
      } catch {
        clip = undefined;
      }
      await executeTacacsButton(activeConnectionId, entry.id, clip);
      setNotice(`Sent “${entry.name}” to the active Telnet session.`);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  return (
    <Modal
      title={editingId ? 'Map Button — Edit TACACS Entry' : 'Map Button — Add TACACS Entry'}
      size="lg"
      onClose={onClose}
      footer={
        <button type="button" className="button button--ghost" onClick={onClose}>
          Close
        </button>
      }
    >
      <div className="form-grid">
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

        <form className="form-grid" onSubmit={(e) => void handleSubmit(e)}>
          <div className="form-row">
            <label className="form-field form-field--grow">
              <span className="form-field__label">Function</span>
              <input className="text-input" value="Send String" readOnly />
            </label>
            <label className="form-field form-field--grow">
              <span className="form-field__label">Button bar</span>
              <input
                className="text-input"
                type="text"
                value={buttonBar}
                onChange={(e) => setButtonBar(e.target.value)}
                placeholder="Default"
              />
            </label>
          </div>

          <label className="form-field">
            <span className="form-field__label">
              {loadingSendString
                ? 'Send String (loading stored value…)'
                : editingId
                  ? 'Send String (leave blank to keep stored secret in OS keyring)'
                  : 'Send String (stored securely in OS keyring)'}
            </span>
            <textarea
              className="text-input"
              rows={3}
              value={sendString}
              onChange={(e) => setSendString(e.target.value)}
              placeholder={'enable\\n<password>\\n'}
              spellCheck={false}
              autoComplete="off"
              disabled={loadingSendString}
              style={{ fontFamily: 'monospace' }}
            />
          </label>

          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(3, minmax(0, 1fr))',
              gap: '4px 12px',
              fontSize: 11,
              padding: '8px 10px',
              borderRadius: 4,
              border: '1px solid var(--color-border-subtle)',
              background: 'var(--color-bg-surface)',
              opacity: 0.88,
            }}
          >
            <div><code>\r</code> — carriage return (CR)</div>
            <div><code>\p</code> — pause 1 second</div>
            <div><code>\e</code> — escape</div>
            <div><code>\n</code> — newline / Enter</div>
            <div><code>\t</code> — tab</div>
            <div><code>\b</code> — backspace</div>
            <div><code>\\</code> — backslash</div>
            <div style={{ gridColumn: 'span 2' }}><code>\v</code> — paste clipboard to active session</div>
          </div>

          <div className="form-row">
            <label className="form-field form-field--grow">
              <span className="form-field__label">Label</span>
              <input
                className="text-input"
                type="text"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                placeholder="Core Router Login"
                required
              />
            </label>
            <label className="form-field form-field--grow">
              <span className="form-field__label">Icon color</span>
              <select
                className="text-input"
                value={iconColor}
                onChange={(e) => setIconColor(e.target.value as ButtonIconColor)}
              >
                {COLOR_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <label className="form-field">
            <span className="form-field__label">Description</span>
            <input
              className="text-input"
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional tooltip description"
            />
          </label>

          <div className="form-row" style={{ alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
            <div style={{ display: 'flex', gap: 16, flexWrap: 'wrap' }}>
              <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, cursor: 'pointer', fontSize: 12 }}>
                <input
                  type="checkbox"
                  checked={syncEnabled}
                  onChange={(e) => setSyncEnabled(e.target.checked)}
                />
                <span>
                  <strong>Sync</strong> (eligible for sync &amp; export)
                </span>
              </label>
              <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6, cursor: 'pointer', fontSize: 12 }}>
                <input
                  type="checkbox"
                  checked={disableTooltip}
                  onChange={(e) => setDisableTooltip(e.target.checked)}
                />
                <span>Disable Tooltip</span>
              </label>
            </div>

            <div style={{ display: 'inline-flex', gap: 8 }}>
              {editingId ? (
                <button type="button" className="button button--ghost button--sm" onClick={resetForm}>
                  Clear
                </button>
              ) : null}
              <button type="submit" className="button button--primary button--sm" disabled={saving}>
                <KeyIcon size={15} />
                {saving ? 'Saving…' : editingId ? 'Save button' : 'OK — Add button'}
              </button>
            </div>
          </div>
        </form>

        <div style={{ borderTop: '1px solid var(--color-border-subtle)', paddingTop: 10 }}>
          <h3 style={{ margin: '0 0 8px', fontSize: 13 }}>Mapped buttons ({entries.length})</h3>
          {loading ? (
            <p className="form-note">Loading buttons…</p>
          ) : entries.length === 0 ? (
            <p className="form-note">No TACACS buttons yet. Add one above to show it on the bottom bar.</p>
          ) : (
            <div style={{ display: 'grid', gap: 6, maxHeight: 200, overflowY: 'auto' }}>
              {entries.map((entry) => (
                <div
                  key={entry.id}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                    padding: '6px 10px',
                    borderRadius: 4,
                    border: '1px solid var(--color-border-subtle)',
                    background: 'var(--color-bg-surface)',
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <span
                      style={{
                        width: 12,
                        height: 12,
                        borderRadius: '50%',
                        backgroundColor: BUTTON_COLOR_MAP[entry.iconColor] ?? '#22c55e',
                        border: entry.iconColor === 'black' ? '1px solid #6b7280' : undefined,
                        display: 'inline-block',
                      }}
                    />
                    <div>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13 }}>
                        <strong>{entry.name}</strong>
                        <span className="meta-chip">{entry.syncEnabled ? 'Sync' : 'Local only'}</span>
                        <span style={{ fontSize: 11, opacity: 0.7 }}>{entry.buttonBar}</span>
                      </div>
                    </div>
                  </div>
                  <div style={{ display: 'inline-flex', gap: 6 }}>
                    {activeConnectionId ? (
                      <button
                        type="button"
                        className="button button--primary button--sm"
                        onClick={() => void handleRun(entry)}
                      >
                        Send
                      </button>
                    ) : null}
                    <button
                      type="button"
                      className="icon-button icon-button--sm"
                      onClick={() => startEdit(entry)}
                      title="Edit"
                    >
                      <EditIcon size={16} />
                    </button>
                    <button
                      type="button"
                      className="icon-button icon-button--sm"
                      onClick={() => void handleDelete(entry)}
                      title="Delete"
                    >
                      <TrashIcon size={16} />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </Modal>
  );
}
