import { useEffect, useRef } from 'react';

import {
  MAX_TERMINAL_FONT_SIZE,
  MIN_TERMINAL_FONT_SIZE,
} from '../../hooks/useTerminalSettings';
import type { ThemePreference } from '../../hooks/useTheme';
import {
  InfoIcon,
  MinusIcon,
  MonitorIcon,
  MoonIcon,
  PlusIcon,
  SunIcon,
  WarningIcon,
  XIcon,
} from '../common/icons';

interface SettingsPanelProps {
  preference: ThemePreference;
  onChangePreference: (preference: ThemePreference) => void;
  fontSize: number;
  onSetFontSize: (value: number) => void;
  onDecreaseFontSize: () => void;
  onIncreaseFontSize: () => void;
  canDecreaseFontSize: boolean;
  canIncreaseFontSize: boolean;
  version: string;
  onClose: () => void;
}

export function SettingsPanel({
  preference,
  onChangePreference,
  fontSize,
  onSetFontSize,
  onDecreaseFontSize,
  onIncreaseFontSize,
  canDecreaseFontSize,
  canIncreaseFontSize,
  version,
  onClose,
}: SettingsPanelProps) {
  const closeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    closeRef.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onClose]);

  return (
    <div
      className="settings-overlay"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <aside
        id="settings-panel"
        className="settings-panel"
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
      >
        <div className="settings-panel__header">
          <h2 className="settings-panel__title">Settings</h2>
          <button
            ref={closeRef}
            type="button"
            className="icon-button icon-button--sm"
            onClick={onClose}
            aria-label="Close settings"
            title="Close settings"
          >
            <XIcon size={15} />
          </button>
        </div>

        <div className="settings-panel__body">
          <section className="settings-section" aria-labelledby="settings-appearance">
            <h3 id="settings-appearance" className="settings-section__title">
              Appearance
            </h3>
            <p className="settings-section__desc">
              Follows your operating system by default. An explicit choice is remembered across
              restarts.
            </p>
            <div className="theme-options" role="group" aria-label="Theme">
              <button
                type="button"
                className={`theme-option${preference === 'system' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('system')}
                aria-pressed={preference === 'system'}
              >
                <MonitorIcon size={15} />
                System
              </button>
              <button
                type="button"
                className={`theme-option${preference === 'dark' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('dark')}
                aria-pressed={preference === 'dark'}
              >
                <MoonIcon size={15} />
                Dark
              </button>
              <button
                type="button"
                className={`theme-option${preference === 'light' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('light')}
                aria-pressed={preference === 'light'}
              >
                <SunIcon size={15} />
                Light
              </button>
            </div>
          </section>

          <section className="settings-section" aria-labelledby="settings-terminal">
            <h3 id="settings-terminal" className="settings-section__title">
              Terminal
            </h3>
            <div className="settings-row">
              <div>
                <div className="settings-row__label">Font size</div>
                <p className="settings-row__hint">
                  Monospace · applied immediately to all open tabs
                </p>
              </div>
              <div className="stepper" role="group" aria-label="Terminal font size">
                <button
                  type="button"
                  className="icon-button icon-button--sm"
                  onClick={onDecreaseFontSize}
                  disabled={!canDecreaseFontSize}
                  aria-label="Decrease terminal font size"
                  title={`Decrease font size (min ${MIN_TERMINAL_FONT_SIZE}px)`}
                >
                  <MinusIcon size={14} />
                </button>
                <span className="stepper__value" aria-live="polite">
                  {fontSize}px
                </span>
                <button
                  type="button"
                  className="icon-button icon-button--sm"
                  onClick={onIncreaseFontSize}
                  disabled={!canIncreaseFontSize}
                  aria-label="Increase terminal font size"
                  title={`Increase font size (max ${MAX_TERMINAL_FONT_SIZE}px)`}
                >
                  <PlusIcon size={14} />
                </button>
              </div>
            </div>
            <input
              className="font-slider"
              type="range"
              min={MIN_TERMINAL_FONT_SIZE}
              max={MAX_TERMINAL_FONT_SIZE}
              step={1}
              value={fontSize}
              onChange={(event) => onSetFontSize(Number(event.target.value))}
              aria-label="Terminal font size"
            />
          </section>

          <section className="settings-section" aria-labelledby="settings-workspace">
            <h3 id="settings-workspace" className="settings-section__title">
              Session storage
            </h3>
            <div className="settings-info">
              <InfoIcon size={14} />
              <span>
                Sessions, folders and preferences are stored in the local Kordexa SQLite database
                in your operating-system app data directory. Passwords are kept separately in the
                OS credential manager, never in SQLite.
              </span>
            </div>
          </section>

          <section className="settings-section" aria-labelledby="settings-security">
            <h3 id="settings-security" className="settings-section__title">
              Security
            </h3>
            <div className="settings-warning">
              <WarningIcon size={14} />
              <span>
                <strong>Telnet is unencrypted.</strong> Credentials and terminal traffic are not
                protected. Kordexa will always show this warning for Telnet sessions.
              </span>
            </div>
          </section>
        </div>

        <div className="settings-panel__footer">
          <span>Kordexa v{version}</span>
          <button type="button" className="button button--ghost button--sm" onClick={onClose}>
            Close
          </button>
        </div>
      </aside>
    </div>
  );
}
