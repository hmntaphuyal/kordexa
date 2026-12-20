import { useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent, MouseEvent as ReactMouseEvent } from 'react';

import { shortcut } from '../../services/platform';
import type { ButtonIconColor, TacacsCredential } from '../../types/sync';
import { InfoIcon, MinusIcon, PlusIcon, SendIcon } from '../common/icons';

const NOTES_STORAGE_KEY = 'kordexa.notesBar.text';
const NOTES_HEIGHT_KEY = 'kordexa.notesBar.height';
const DEFAULT_NOTES_HEIGHT = 76;
const MIN_NOTES_HEIGHT = 36;
const MAX_NOTES_HEIGHT = 280;

export const BUTTON_COLOR_MAP: Record<ButtonIconColor, string> = {
  green: '#22c55e',
  blue: '#3b82f6',
  red: '#ef4444',
  yellow: '#eab308',
  magenta: '#d946ef',
  cyan: '#06b6d4',
  gray: '#9ca3af',
  black: '#111827',
};

interface BottomBarProps {
  buttons: TacacsCredential[];
  activeConnectionId: string | null;
  feedback?: { text: string; isError: boolean } | null;
  notesOpen: boolean;
  onToggleNotes: () => void;
  onExecuteButton: (button: TacacsCredential) => void;
  onAddButton: () => void;
  onEditButton: (button: TacacsCredential) => void;
  onSendCommandText: (text: string) => void;
  onOpenAbout: () => void;
}

/**
 * SecureCRT-inspired bottom panel combining:
 * 1. A resizable Notes / "Send commands to active session" scratchpad bar.
 * 2. The TACACS color-dot Button Bar with `+` and `i` (About) actions.
 */
export function BottomBar({
  buttons,
  activeConnectionId,
  feedback = null,
  notesOpen,
  onToggleNotes,
  onExecuteButton,
  onAddButton,
  onEditButton,
  onSendCommandText,
  onOpenAbout,
}: BottomBarProps) {
  const [notes, setNotes] = useState(() => {
    try {
      return localStorage.getItem(NOTES_STORAGE_KEY) ?? '';
    } catch {
      return '';
    }
  });
  const [height, setHeight] = useState(() => {
    try {
      const saved = Number(localStorage.getItem(NOTES_HEIGHT_KEY));
      if (Number.isFinite(saved) && saved >= MIN_NOTES_HEIGHT && saved <= MAX_NOTES_HEIGHT) {
        return saved;
      }
    } catch {
      // ignore storage errors
    }
    return DEFAULT_NOTES_HEIGHT;
  });
  const [selectedBar, setSelectedBar] = useState('Default');
  const dragStartRef = useRef<{ y: number; height: number } | null>(null);

  useEffect(() => {
    try {
      localStorage.setItem(NOTES_STORAGE_KEY, notes);
    } catch {
      // ignore
    }
  }, [notes]);

  useEffect(() => {
    try {
      localStorage.setItem(NOTES_HEIGHT_KEY, String(height));
    } catch {
      // ignore
    }
  }, [height]);

  useEffect(() => {
    const onMove = (event: MouseEvent) => {
      if (!dragStartRef.current) return;
      const delta = dragStartRef.current.y - event.clientY;
      const next = Math.min(
        MAX_NOTES_HEIGHT,
        Math.max(MIN_NOTES_HEIGHT, dragStartRef.current.height + delta),
      );
      setHeight(next);
    };
    const onUp = () => {
      dragStartRef.current = null;
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
    return () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
  }, []);

  const startResize = (event: ReactMouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    dragStartRef.current = { y: event.clientY, height };
  };

  const bars = useMemo(() => {
    const set = new Set<string>(['Default']);
    for (const btn of buttons) {
      if (btn.buttonBar) {
        set.add(btn.buttonBar);
      }
    }
    return Array.from(set);
  }, [buttons]);

  const visibleButtons = useMemo(
    () => buttons.filter((b) => (b.buttonBar || 'Default') === selectedBar),
    [buttons, selectedBar],
  );

  const handleSendNotes = () => {
    if (!activeConnectionId || !notes.trim()) return;
    const normalized = notes.replace(/\r?\n/g, '\r\n');
    onSendCommandText(normalized.endsWith('\r\n') ? normalized : `${normalized}\r\n`);
  };

  const handleNotesKeyDown = (event: ReactKeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      handleSendNotes();
    }
  };

  return (
    <div className="bottom-bar" aria-label="Command notes and TACACS button bar">
      {notesOpen ? (
        <div className="notes-bar">
          <div
            className="notes-bar__resizer"
            onMouseDown={startResize}
            role="separator"
            aria-orientation="horizontal"
            aria-label="Resize notes bar"
            title="Drag up or down to resize notes bar"
          />
          <div className="notes-bar__header">
            <span className="notes-bar__title">Notes / Send commands</span>
            <div className="notes-bar__controls">
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={() => setHeight((h) => Math.max(MIN_NOTES_HEIGHT, h - 24))}
                title="Decrease notes height"
                aria-label="Decrease notes height"
              >
                <MinusIcon size={13} />
              </button>
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={() => setHeight((h) => Math.min(MAX_NOTES_HEIGHT, h + 24))}
                title="Increase notes height"
                aria-label="Increase notes height"
              >
                <PlusIcon size={13} />
              </button>
              <button
                type="button"
                className="button button--primary button--sm notes-bar__send"
                disabled={!activeConnectionId || !notes.trim()}
                onClick={handleSendNotes}
                title={`Send text to active connected Telnet session (${shortcut('Enter')})`}
              >
                <SendIcon size={12} />
                Send
              </button>
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={onToggleNotes}
                title="Collapse notes panel"
                aria-label="Collapse notes panel"
              >
                <span className="notes-bar__collapse" aria-hidden="true">
                  ×
                </span>
              </button>
            </div>
          </div>
          <textarea
            className="notes-bar__input"
            style={{ height }}
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            onKeyDown={handleNotesKeyDown}
            placeholder={`Session notes or commands… ${shortcut('Enter')} sends to the active session`}
            spellCheck={false}
          />
        </div>
      ) : null}

      <div className="tacacs-bar" role="toolbar" aria-label="TACACS Button Bar">
        <select
          className="tacacs-bar__select"
          value={selectedBar}
          onChange={(e) => setSelectedBar(e.target.value)}
          aria-label="Select button bar"
        >
          {bars.map((bar) => (
            <option key={bar} value={bar}>
              {bar}
            </option>
          ))}
        </select>

        <div className="tacacs-bar__list">
          {visibleButtons.length === 0 ? (
            <span className="tacacs-bar__empty">No TACACS buttons yet — click + to add one</span>
          ) : (
            visibleButtons.map((btn) => (
              <button
                key={btn.id}
                type="button"
                className="tacacs-bar__button"
                title={
                  btn.disableTooltip
                    ? undefined
                    : btn.description ||
                      `${btn.name} (${btn.syncEnabled ? 'Synced' : 'Local only'})${
                        activeConnectionId
                          ? ' — Click to send, right-click to edit'
                          : ' — Connect a session first'
                      }`
                }
                onClick={() => onExecuteButton(btn)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  onEditButton(btn);
                }}
              >
                <span
                  className="tacacs-bar__dot"
                  style={{
                    backgroundColor: BUTTON_COLOR_MAP[btn.iconColor] ?? '#22c55e',
                    border: btn.iconColor === 'black' ? '1px solid #6b7280' : undefined,
                  }}
                  aria-hidden="true"
                />
                <span>{btn.name}</span>
              </button>
            ))
          )}
        </div>

        <div className="tacacs-bar__actions">
          {feedback ? (
            <span
              className={`tacacs-bar__feedback${feedback.isError ? ' tacacs-bar__feedback--error' : ''}`}
              role="status"
            >
              {feedback.text}
            </span>
          ) : null}
          {!notesOpen ? (
            <button
              type="button"
              className="button button--ghost button--sm"
              onClick={onToggleNotes}
              title={`Show notes panel (${shortcut('J')})`}
            >
              Notes
            </button>
          ) : null}
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={onAddButton}
            aria-label="Add TACACS button"
            title="Add / manage TACACS Send String buttons"
          >
            <PlusIcon size={15} />
          </button>
          <button
            type="button"
            className="icon-button icon-button--sm"
            onClick={onOpenAbout}
            aria-label="About Kordexa"
            title="About Kordexa & Developer"
          >
            <InfoIcon size={15} />
          </button>
        </div>
      </div>
    </div>
  );
}
