import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  KeyboardEvent as ReactKeyboardEvent,
  MouseEvent as ReactMouseEvent,
  WheelEvent as ReactWheelEvent,
} from 'react';

import {
  clipboardWriteText,
  detectInputType,
  getTacacsSendString,
  type DetectedInput,
} from '../../services/backend';
import { shortcut } from '../../services/platform';
import type { ButtonIconColor, TacacsCredential } from '../../types/sync';
import { ContextMenu } from '../common/ContextMenu';
import {
  ChevronDownIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  EditIcon,
  MinusIcon,
  PlusIcon,
  SearchIcon,
  SendIcon,
  UploadIcon,
} from '../common/icons';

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

function formatSendStringForPreview(raw: string): string {
  return raw
    .replace(/\r\n/g, '\\n')
    .replace(/\n/g, '\\n')
    .replace(/\r/g, '\\r')
    .replace(/\t/g, '\\t');
}

interface HoverPreviewState {
  button: TacacsCredential;
  x: number;
  y: number;
  sendString: string | null | undefined;
}

interface BottomBarProps {
  buttons: TacacsCredential[];
  activeConnectionId: string | null;
  feedback?: { text: string; isError: boolean } | null;
  notesOpen: boolean;
  onToggleNotes: () => void;
  onExecuteButton: (button: TacacsCredential) => void;
  onAddButton: () => void;
  onImportButtons: () => void;
  onEditButton: (button: TacacsCredential) => void;
  onSendCommandText: (text: string) => void;
}

/**
 * Bottom panel combining:
 * 1. A resizable Notes / "Send commands to active session" scratchpad bar with
 *    live Rust-powered input/data-type detection and one-click MAC conversion.
 * 2. A scrollable TACACS color-dot Button Bar with left/right arrows, mouse-wheel
 *    horizontal scroll, hover Send String tooltip, searchable "More" overflow
 *    menu, and `+` / right-click add/import actions.
 */
export function BottomBar({
  buttons,
  activeConnectionId,
  feedback = null,
  notesOpen,
  onToggleNotes,
  onExecuteButton,
  onAddButton,
  onImportButtons,
  onEditButton,
  onSendCommandText,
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
  const [detected, setDetected] = useState<DetectedInput | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    button: TacacsCredential | null;
  } | null>(null);
  const [moreOpen, setMoreOpen] = useState(false);
  const [moreFilter, setMoreFilter] = useState('');
  const [canScrollLeft, setCanScrollLeft] = useState(false);
  const [canScrollRight, setCanScrollRight] = useState(false);
  const [hoverPreview, setHoverPreview] = useState<HoverPreviewState | null>(null);

  const listRef = useRef<HTMLDivElement>(null);
  const moreRef = useRef<HTMLDivElement>(null);
  const dragStartRef = useRef<{ y: number; height: number } | null>(null);
  const previewCacheRef = useRef<Map<string, string | null>>(new Map());
  const hoverIdRef = useRef<string | null>(null);

  // Drop cached send strings whenever the button list changes (e.g. after edit/delete).
  useEffect(() => {
    previewCacheRef.current.clear();
  }, [buttons]);

  useEffect(() => {
    try {
      localStorage.setItem(NOTES_STORAGE_KEY, notes);
    } catch {
      // ignore
    }
    if (!notes.trim()) {
      setDetected(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void detectInputType(notes).then((res) => {
        if (!cancelled) {
          setDetected(res);
        }
      });
    }, 60);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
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

  useEffect(() => {
    if (!moreOpen) return;
    const onDown = (event: MouseEvent) => {
      if (moreRef.current && !moreRef.current.contains(event.target as Node)) {
        setMoreOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setMoreOpen(false);
      }
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [moreOpen]);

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

  const filteredMoreButtons = useMemo(() => {
    const query = moreFilter.trim().toLowerCase();
    if (!query) return visibleButtons;
    return visibleButtons.filter(
      (btn) =>
        btn.name.toLowerCase().includes(query) ||
        (btn.description ?? '').toLowerCase().includes(query),
    );
  }, [moreFilter, visibleButtons]);

  const updateScrollState = useCallback(() => {
    const el = listRef.current;
    if (!el) {
      setCanScrollLeft(false);
      setCanScrollRight(false);
      return;
    }
    setCanScrollLeft(el.scrollLeft > 1);
    setCanScrollRight(el.scrollLeft + el.clientWidth < el.scrollWidth - 1);
  }, []);

  useEffect(() => {
    updateScrollState();
    const el = listRef.current;
    if (!el) return;
    const observer = new ResizeObserver(updateScrollState);
    observer.observe(el);
    window.addEventListener('resize', updateScrollState);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', updateScrollState);
    };
  }, [updateScrollState, visibleButtons]);

  const scrollButtons = (direction: -1 | 1) => {
    const el = listRef.current;
    if (!el) return;
    const step = Math.max(160, Math.round(el.clientWidth * 0.65));
    el.scrollBy({ left: direction * step, behavior: 'smooth' });
  };

  const handleListWheel = (event: ReactWheelEvent<HTMLDivElement>) => {
    const el = listRef.current;
    if (!el || el.scrollWidth <= el.clientWidth) return;
    if (Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
      event.preventDefault();
      el.scrollLeft += event.deltaY;
    }
  };

  const handleButtonHoverEnter = (
    event: ReactMouseEvent<HTMLButtonElement>,
    btn: TacacsCredential,
  ) => {
    if (btn.disableTooltip) {
      setHoverPreview(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const centerX = Math.min(window.innerWidth - 180, Math.max(16, rect.left + rect.width / 2));
    const topY = Math.max(16, rect.top - 8);
    hoverIdRef.current = btn.id;

    const cached = previewCacheRef.current.has(btn.id)
      ? previewCacheRef.current.get(btn.id)
      : undefined;
    setHoverPreview({ button: btn, x: centerX, y: topY, sendString: cached });

    if (cached === undefined) {
      void getTacacsSendString(btn.id)
        .then((value) => {
          previewCacheRef.current.set(btn.id, value);
          if (hoverIdRef.current === btn.id) {
            setHoverPreview((prev) =>
              prev && prev.button.id === btn.id ? { ...prev, sendString: value } : prev,
            );
          }
        })
        .catch(() => {
          previewCacheRef.current.set(btn.id, null);
          if (hoverIdRef.current === btn.id) {
            setHoverPreview((prev) =>
              prev && prev.button.id === btn.id ? { ...prev, sendString: null } : prev,
            );
          }
        });
    }
  };

  const handleButtonHoverLeave = () => {
    hoverIdRef.current = null;
    setHoverPreview(null);
  };

  const openBarContextMenu = (event: ReactMouseEvent<HTMLDivElement>) => {
    if ((event.target as HTMLElement).closest('button')) {
      return;
    }
    event.preventDefault();
    setContextMenu({ x: event.clientX, y: event.clientY, button: null });
  };

  const openButtonContextMenu = (
    event: ReactMouseEvent<HTMLButtonElement>,
    button: TacacsCredential,
  ) => {
    event.preventDefault();
    event.stopPropagation();
    handleButtonHoverLeave();
    setContextMenu({ x: event.clientX, y: event.clientY, button });
  };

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

  const hasOverflow = canScrollLeft || canScrollRight;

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
            <div className="notes-bar__meta">
              <span className="notes-bar__title">Notes / Send commands</span>
              {detected ? (
                <span
                  className="meta-chip"
                  title={detected.hint ?? undefined}
                  style={{
                    color: `var(--semantic-${detected.color}, var(--color-accent))`,
                    borderColor: `var(--semantic-${detected.color}, var(--color-border-strong))`,
                  }}
                >
                  {detected.label}
                </span>
              ) : null}
              {detected?.normalized ? (
                <button
                  type="button"
                  className="button button--ghost button--sm notes-bar__convert"
                  onClick={() => {
                    const value = detected.normalized ?? notes;
                    setNotes(value);
                    void clipboardWriteText(value).catch(() => undefined);
                  }}
                  title={`Convert & copy ${detected.normalized}`}
                >
                  → {detected.normalized}
                </button>
              ) : null}
            </div>
            <div className="notes-bar__controls">
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={() => setHeight((h) => Math.max(MIN_NOTES_HEIGHT, h - 24))}
                title="Decrease notes height"
                aria-label="Decrease notes height"
              >
                <MinusIcon size={15} />
              </button>
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={() => setHeight((h) => Math.min(MAX_NOTES_HEIGHT, h + 24))}
                title="Increase notes height"
                aria-label="Increase notes height"
              >
                <PlusIcon size={15} />
              </button>
              <button
                type="button"
                className="button button--primary button--sm notes-bar__send"
                disabled={!activeConnectionId || !notes.trim()}
                onClick={handleSendNotes}
                title={`Send text to active connected Telnet session (${shortcut('Enter')})`}
              >
                <SendIcon size={14} />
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

      <div
        className="tacacs-bar"
        role="toolbar"
        aria-label="TACACS Button Bar"
        onContextMenu={openBarContextMenu}
      >
        <select
          className="tacacs-bar__select"
          value={selectedBar}
          onChange={(e) => {
            setSelectedBar(e.target.value);
            if (listRef.current) {
              listRef.current.scrollLeft = 0;
            }
          }}
          aria-label="Select button bar"
        >
          {bars.map((bar) => (
            <option key={bar} value={bar}>
              {bar}
            </option>
          ))}
        </select>

        {hasOverflow ? (
          <button
            type="button"
            className="icon-button icon-button--sm tacacs-bar__scroll-btn"
            disabled={!canScrollLeft}
            onClick={() => scrollButtons(-1)}
            aria-label="Scroll TACACS buttons left"
            title="Scroll left"
          >
            <ChevronLeftIcon size={14} />
          </button>
        ) : null}

        <div
          ref={listRef}
          className="tacacs-bar__list"
          onScroll={updateScrollState}
          onWheel={handleListWheel}
        >
          {visibleButtons.length === 0 ? (
            <span className="tacacs-bar__empty">
              No TACACS buttons yet — click + or right-click to add/import
            </span>
          ) : (
            visibleButtons.map((btn) => (
              <button
                key={btn.id}
                type="button"
                className="tacacs-bar__button"
                onClick={() => onExecuteButton(btn)}
                onMouseEnter={(event) => handleButtonHoverEnter(event, btn)}
                onMouseLeave={handleButtonHoverLeave}
                onContextMenu={(event) => openButtonContextMenu(event, btn)}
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

        {hasOverflow ? (
          <button
            type="button"
            className="icon-button icon-button--sm tacacs-bar__scroll-btn"
            disabled={!canScrollRight}
            onClick={() => scrollButtons(1)}
            aria-label="Scroll TACACS buttons right"
            title="Scroll right"
          >
            <ChevronRightIcon size={14} />
          </button>
        ) : null}

        <div className="tacacs-bar__actions">
          {feedback ? (
            <span
              className={`tacacs-bar__feedback${feedback.isError ? ' tacacs-bar__feedback--error' : ''}`}
              role="status"
            >
              {feedback.text}
            </span>
          ) : null}
          {visibleButtons.length > 0 ? (
            <div ref={moreRef} className="tacacs-bar__more-wrap">
              <button
                type="button"
                className="icon-button icon-button--sm"
                onClick={() => {
                  setMoreOpen((open) => !open);
                  setMoreFilter('');
                }}
                aria-expanded={moreOpen}
                aria-label="Show all TACACS buttons"
                title={`All buttons (${visibleButtons.length})`}
              >
                <ChevronDownIcon size={15} />
              </button>
              {moreOpen ? (
                <div className="tacacs-bar__overflow-panel" role="menu">
                  <div className="tacacs-bar__overflow-search">
                    <SearchIcon size={13} />
                    <input
                      type="text"
                      value={moreFilter}
                      onChange={(e) => setMoreFilter(e.target.value)}
                      placeholder={`Filter ${visibleButtons.length} buttons…`}
                      autoFocus
                    />
                  </div>
                  <div className="tacacs-bar__overflow-list">
                    {filteredMoreButtons.length === 0 ? (
                      <div className="tacacs-bar__overflow-empty">No matching buttons</div>
                    ) : (
                      filteredMoreButtons.map((btn) => (
                        <button
                          key={btn.id}
                          type="button"
                          className="tacacs-bar__overflow-item"
                          onClick={() => {
                            setMoreOpen(false);
                            onExecuteButton(btn);
                          }}
                          onContextMenu={(event) => {
                            setMoreOpen(false);
                            openButtonContextMenu(event, btn);
                          }}
                        >
                          <span
                            className="tacacs-bar__dot"
                            style={{
                              backgroundColor: BUTTON_COLOR_MAP[btn.iconColor] ?? '#22c55e',
                              border: btn.iconColor === 'black' ? '1px solid #6b7280' : undefined,
                            }}
                          />
                          <span className="tacacs-bar__overflow-name">{btn.name}</span>
                          <span className="tacacs-bar__overflow-badge">
                            {btn.syncEnabled ? 'Sync' : 'Local'}
                          </span>
                        </button>
                      ))
                    )}
                  </div>
                </div>
              ) : null}
            </div>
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
            <PlusIcon size={17} />
          </button>
        </div>
      </div>

      {hoverPreview ? (
        <div
          className="tacacs-bar__tooltip"
          style={{ left: hoverPreview.x, top: hoverPreview.y }}
          role="tooltip"
        >
          <div className="tacacs-bar__tooltip-head">
            <span
              className="tacacs-bar__dot"
              style={{
                backgroundColor: BUTTON_COLOR_MAP[hoverPreview.button.iconColor] ?? '#22c55e',
                border:
                  hoverPreview.button.iconColor === 'black' ? '1px solid #6b7280' : undefined,
              }}
            />
            <strong>{hoverPreview.button.name}</strong>
            <span className="tacacs-bar__overflow-badge">
              {hoverPreview.button.syncEnabled ? 'Sync' : 'Local'}
            </span>
          </div>
          {hoverPreview.button.description ? (
            <div className="tacacs-bar__tooltip-desc">{hoverPreview.button.description}</div>
          ) : null}
          <div className="tacacs-bar__tooltip-string">
            {hoverPreview.sendString === undefined
              ? 'Loading send string…'
              : hoverPreview.sendString
                ? formatSendStringForPreview(hoverPreview.sendString)
                : '(empty send string)'}
          </div>
          <div className="tacacs-bar__tooltip-hint">
            {activeConnectionId ? 'Click to send · Right-click to edit' : 'Connect a session first'}
          </div>
        </div>
      ) : null}

      {contextMenu ? (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
          items={
            contextMenu.button
              ? [
                  {
                    label: 'Edit button',
                    icon: <EditIcon size={15} />,
                    onClick: () => {
                      const button = contextMenu.button;
                      setContextMenu(null);
                      if (button) {
                        onEditButton(button);
                      }
                    },
                  },
                  {
                    label: 'Add TACACS button',
                    icon: <PlusIcon size={15} />,
                    dividerBefore: true,
                    onClick: () => {
                      setContextMenu(null);
                      onAddButton();
                    },
                  },
                  {
                    label: 'Import Buttons (.txt)...',
                    icon: <UploadIcon size={15} />,
                    onClick: () => {
                      setContextMenu(null);
                      onImportButtons();
                    },
                  },
                ]
              : [
                  {
                    label: 'Add TACACS button',
                    icon: <PlusIcon size={15} />,
                    onClick: () => {
                      setContextMenu(null);
                      onAddButton();
                    },
                  },
                  {
                    label: 'Import Buttons (.txt)...',
                    icon: <UploadIcon size={15} />,
                    onClick: () => {
                      setContextMenu(null);
                      onImportButtons();
                    },
                  },
                ]
          }
        />
      ) : null}
    </div>
  );
}
