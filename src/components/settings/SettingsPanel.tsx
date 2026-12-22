import { useEffect, useRef } from 'react';

import {
  MAX_TERMINAL_FONT_SIZE,
  MAX_UI_SCALE,
  MIN_TERMINAL_FONT_SIZE,
  MIN_UI_SCALE,
  UI_SCALE_STEP,
  DEFAULT_UI_SCALE,
} from '../../hooks/useTerminalSettings';
import type { ThemePreference } from '../../hooks/useTheme';
import { DataManagementSections } from './DataManagementSections';
import type { DataMutationOptions } from './DataManagementSections';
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
  uiScale: number;
  onSetUiScale: (value: number) => void;
  onDecreaseUiScale: () => void;
  onIncreaseUiScale: () => void;
  onResetUiScale: () => void;
  canDecreaseUiScale: boolean;
  canIncreaseUiScale: boolean;
  version: string;
  onClose: () => void;
  onDataMutated: (options?: DataMutationOptions) => Promise<void> | void;
  onApplicationDataReset: () => void;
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
  uiScale,
  onSetUiScale,
  onDecreaseUiScale,
  onIncreaseUiScale,
  onResetUiScale,
  canDecreaseUiScale,
  canIncreaseUiScale,
  version,
  onClose,
  onDataMutated,
  onApplicationDataReset,
}: SettingsPanelProps) {
  const closeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    closeRef.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        if (document.querySelector('.modal-backdrop')) {
          return;
        }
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
            <XIcon size={17} />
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
                <MonitorIcon size={17} />
                System
              </button>
              <button
                type="button"
                className={`theme-option${preference === 'dark' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('dark')}
                aria-pressed={preference === 'dark'}
              >
                <MoonIcon size={17} />
                Dark
              </button>
              <button
                type="button"
                className={`theme-option${preference === 'light' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('light')}
                aria-pressed={preference === 'light'}
              >
                <SunIcon size={17} />
                Light
              </button>
            </div>
          </section>

          <section className="settings-section" aria-labelledby="settings-display">
            <h3 id="settings-display" className="settings-section__title">
              Display scale
            </h3>
            <p className="settings-section__desc">
              Zoom the entire interface, including the terminal, for large or high-DPI displays.
            </p>
            <div className="settings-row">
              <div>
                <div className="settings-row__label">Interface scale</div>
                <p className="settings-row__hint">
                  {MIN_UI_SCALE}%–{MAX_UI_SCALE}% · applied immediately and remembered
                </p>
              </div>
              <div className="stepper" role="group" aria-label="Interface display scale">
                <button
                  type="button"
                  className="icon-button icon-button--sm"
                  onClick={onDecreaseUiScale}
                  disabled={!canDecreaseUiScale}
                  aria-label="Decrease interface scale"
                  title={`Decrease display scale (min ${MIN_UI_SCALE}%)`}
                >
                  <MinusIcon />
                </button>
                <span className="stepper__value" aria-live="polite">
                  {uiScale}%
                </span>
                <button
                  type="button"
                  className="icon-button icon-button--sm"
                  onClick={onIncreaseUiScale}
                  disabled={!canIncreaseUiScale}
                  aria-label="Increase interface scale"
                  title={`Increase display scale (max ${MAX_UI_SCALE}%)`}
                >
                  <PlusIcon />
                </button>
              </div>
            </div>
            <input
              className="font-slider"
              type="range"
              min={MIN_UI_SCALE}
              max={MAX_UI_SCALE}
              step={UI_SCALE_STEP}
              value={uiScale}
              onChange={(event) => onSetUiScale(Number(event.target.value))}
              aria-label="Interface display scale"
            />
            <div className="settings-scale-footer">
              <button
                type="button"
                className="button button--ghost button--sm"
                onClick={onResetUiScale}
                disabled={uiScale === DEFAULT_UI_SCALE}
              >
                Reset to 100%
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
                  <MinusIcon size={16} />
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
                  <PlusIcon size={16} />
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
              <InfoIcon size={16} />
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
              <WarningIcon size={16} />
              <span>
                <strong>Telnet is unencrypted.</strong> Credentials and terminal traffic are not
                protected. Kordexa will always show this warning for Telnet sessions.
              </span>
            </div>
          </section>

          <DataManagementSections
            onDataMutated={onDataMutated}
            onApplicationDataReset={onApplicationDataReset}
          />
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
