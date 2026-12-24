import { useEffect, useRef } from 'react';

import {
  DEFAULT_TERMINAL_FONT_FAMILY,
  DEFAULT_TERMINAL_FONT_WEIGHT,
  DEFAULT_TERMINAL_LIGATURES,
  DEFAULT_TERMINAL_LINE_HEIGHT,
  LIGATURE_LIMITATION_NOTE,
  MAX_TERMINAL_LINE_HEIGHT,
  MIN_TERMINAL_LINE_HEIGHT,
  TERMINAL_FONT_OPTIONS,
  TERMINAL_FONT_WEIGHTS,
  TERMINAL_LINE_HEIGHT_STEP,
  terminalFontCss,
  terminalFontOption,
  type TerminalFontFamily,
  type TerminalFontWeight,
} from '../../terminal/terminalFonts';
import {
  DEFAULT_TERMINAL_FONT_SIZE,
  DEFAULT_UI_SCALE,
  MAX_TERMINAL_FONT_SIZE,
  MAX_UI_SCALE,
  MIN_TERMINAL_FONT_SIZE,
  MIN_UI_SCALE,
  UI_SCALE_STEP,
} from '../../hooks/useTerminalSettings';
import type { UseUpdaterResult } from '../../hooks/useUpdater';
import type { ThemePreference } from '../../hooks/useTheme';
import { THEME_DEFINITIONS, type Theme } from '../../types/theme';
import { DataManagementSections } from './DataManagementSections';
import type { DataMutationOptions } from './DataManagementSections';
import { UpdaterSection } from '../updater/UpdaterSection';
import {
  InfoIcon,
  MinusIcon,
  MonitorIcon,
  PlusIcon,
  WarningIcon,
  XIcon,
} from '../common/icons';

interface ThemeSwatchStyle {
  background: string;
  accent: string;
  border: string;
}

const THEME_SWATCHES: Record<Theme, ThemeSwatchStyle> = {
  'kordexa-dark': { background: '#121615', accent: '#00d6a3', border: '#36433f' },
  'kordexa-light': { background: '#f4f7f6', accent: '#007a60', border: '#c2d1cc' },
  'classic-terminal': { background: '#050a06', accent: '#33ff66', border: '#1d4a2c' },
  'high-contrast': { background: '#000000', accent: '#00e6b8', border: '#ffffff' },
};

interface SettingsPanelProps {
  preference: ThemePreference;
  onChangePreference: (preference: ThemePreference) => void;
  fontSize: number;
  onSetFontSize: (value: number) => void;
  onDecreaseFontSize: () => void;
  onIncreaseFontSize: () => void;
  canDecreaseFontSize: boolean;
  canIncreaseFontSize: boolean;
  fontFamily: TerminalFontFamily;
  onSetFontFamily: (value: TerminalFontFamily) => void;
  fontWeight: TerminalFontWeight;
  onSetFontWeight: (value: TerminalFontWeight) => void;
  lineHeight: number;
  onSetLineHeight: (value: number) => void;
  ligatures: boolean;
  onSetLigatures: (value: boolean) => void;
  semanticHighlighting: boolean;
  onSetSemanticHighlighting: (value: boolean) => void;
  onResetFontSettings: () => void;
  fontAvailability: Record<TerminalFontFamily, boolean>;
  uiScale: number;
  onSetUiScale: (value: number) => void;
  onDecreaseUiScale: () => void;
  onIncreaseUiScale: () => void;
  onResetUiScale: () => void;
  canDecreaseUiScale: boolean;
  canIncreaseUiScale: boolean;
  updater: UseUpdaterResult;
  onRequestInstall: () => void;
  version: string;
  onClose: () => void;
  onDataMutated: (options?: DataMutationOptions) => Promise<void> | void;
  onApplicationDataReset: () => void;
}

const WEIGHT_LABELS: Record<TerminalFontWeight, string> = {
  300: '300 · Light',
  400: '400 · Regular',
  500: '500 · Medium',
  600: '600 · Semi Bold',
  700: '700 · Bold',
};

export function SettingsPanel({
  preference,
  onChangePreference,
  fontSize,
  onSetFontSize,
  onDecreaseFontSize,
  onIncreaseFontSize,
  canDecreaseFontSize,
  canIncreaseFontSize,
  fontFamily,
  onSetFontFamily,
  fontWeight,
  onSetFontWeight,
  lineHeight,
  onSetLineHeight,
  ligatures,
  onSetLigatures,
  semanticHighlighting,
  onSetSemanticHighlighting,
  onResetFontSettings,
  fontAvailability,
  uiScale,
  onSetUiScale,
  onDecreaseUiScale,
  onIncreaseUiScale,
  onResetUiScale,
  canDecreaseUiScale,
  canIncreaseUiScale,
  updater,
  onRequestInstall,
  version,
  onClose,
  onDataMutated,
  onApplicationDataReset,
}: SettingsPanelProps) {
  const closeRef = useRef<HTMLButtonElement>(null);
  const selectedFont = terminalFontOption(fontFamily);
  const previewStyle = terminalFontCss(fontFamily, fontWeight);
  const isDefaultFonts =
    fontSize === DEFAULT_TERMINAL_FONT_SIZE &&
    fontFamily === DEFAULT_TERMINAL_FONT_FAMILY &&
    fontWeight === DEFAULT_TERMINAL_FONT_WEIGHT &&
    lineHeight === DEFAULT_TERMINAL_LINE_HEIGHT &&
    ligatures === DEFAULT_TERMINAL_LIGATURES;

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
              Follows your operating system by default, or choose a named palette. Theme changes
              apply live to the application and every open terminal without interrupting sessions.
            </p>
            <div className="theme-options" role="group" aria-label="Theme">
              <button
                type="button"
                className={`theme-option theme-option--full${preference === 'system' ? ' theme-option--active' : ''}`}
                onClick={() => onChangePreference('system')}
                aria-pressed={preference === 'system'}
              >
                <MonitorIcon size={17} />
                System (match OS)
              </button>
              {THEME_DEFINITIONS.map((theme) => {
                const swatch = THEME_SWATCHES[theme.id];
                return (
                  <button
                    key={theme.id}
                    type="button"
                    className={`theme-option theme-option--tile${
                      preference === theme.id ? ' theme-option--active' : ''
                    }`}
                    onClick={() => onChangePreference(theme.id)}
                    aria-pressed={preference === theme.id}
                    title={theme.description}
                  >
                    <span
                      className="theme-swatch"
                      aria-hidden="true"
                      style={{
                        background: swatch.background,
                        borderColor: swatch.border,
                      }}
                    >
                      <span
                        className="theme-swatch__accent"
                        style={{ background: swatch.accent }}
                      />
                    </span>
                    <span className="theme-option__text">
                      <span className="theme-option__label">{theme.label}</span>
                    </span>
                  </button>
                );
              })}
            </div>
            <p className="settings-row__hint settings-theme-note">
              Brand accent <strong>#00D6A3</strong> is preserved across palettes; every palette
              provides readable terminal and chrome contrast. Light and dark palettes do not
              reconnect active sessions.
            </p>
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
                  {MIN_TERMINAL_FONT_SIZE}–{MAX_TERMINAL_FONT_SIZE}px · applied live to every tab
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

            <div className="settings-field">
              <label className="settings-field__label" htmlFor="terminal-font-family">
                Font family
              </label>
              <select
                id="terminal-font-family"
                className="text-input select-input"
                value={fontFamily}
                onChange={(event) =>
                  onSetFontFamily(event.target.value as TerminalFontFamily)
                }
              >
                {TERMINAL_FONT_OPTIONS.map((option) => (
                  <option key={option.id} value={option.id}>
                    {option.label}
                    {option.probeFamily && !fontAvailability[option.id]
                      ? ' (not detected)'
                      : ''}
                  </option>
                ))}
              </select>
              <p className="settings-row__hint">
                {selectedFont.description}{' '}
                {fontFamily !== 'system'
                  ? fontAvailability[fontFamily]
                    ? 'Detected in this environment (heuristic metric check).'
                    : 'Not detected in this environment — the fallback monospace stack will be used.'
                  : 'Uses the first available family in the system monospace stack.'}
              </p>
              <p className="settings-row__hint">
                {selectedFont.license}. Kordexa does not bundle these fonts; installed fonts
                remain under their own licenses.
              </p>
            </div>

            <div className="settings-grid">
              <div className="settings-field">
                <label className="settings-field__label" htmlFor="terminal-font-weight">
                  Font weight
                </label>
                <select
                  id="terminal-font-weight"
                  className="text-input select-input"
                  value={fontWeight}
                  onChange={(event) =>
                    onSetFontWeight(Number(event.target.value) as TerminalFontWeight)
                  }
                >
                  {TERMINAL_FONT_WEIGHTS.map((weight) => (
                    <option key={weight} value={weight}>
                      {WEIGHT_LABELS[weight]}
                    </option>
                  ))}
                </select>
                <p className="settings-row__hint">
                  Uses the chosen weight if the installed font provides it; otherwise the
                  browser may synthesize or pick the nearest face.
                </p>
              </div>
              <div className="settings-field">
                <label className="settings-field__label" htmlFor="terminal-line-height">
                  Line height · {lineHeight.toFixed(2)}
                </label>
                <input
                  id="terminal-line-height"
                  className="font-slider settings-field__slider"
                  type="range"
                  min={MIN_TERMINAL_LINE_HEIGHT}
                  max={MAX_TERMINAL_LINE_HEIGHT}
                  step={TERMINAL_LINE_HEIGHT_STEP}
                  value={lineHeight}
                  onChange={(event) => onSetLineHeight(Number(event.target.value))}
                  aria-label="Terminal line height"
                />
                <p className="settings-row__hint">
                  {MIN_TERMINAL_LINE_HEIGHT.toFixed(2)}–{MAX_TERMINAL_LINE_HEIGHT.toFixed(2)} ·
                  refits tabs and keeps cursor alignment.
                </p>
              </div>
            </div>

            <div className="settings-field">
              <div
                className="font-preview"
                style={previewStyle}
                aria-label="Terminal font preview"
              >
                <div>KORDEXA# show interfaces Gi0/1</div>
                <div>
                  <span className="semantic-interface">Gi0/1</span> is{' '}
                  <span className="semantic-up">up</span>, line protocol is{' '}
                  <span className="semantic-up">up</span>
                </div>
                <div>
                  Internet address <span className="semantic-address">10.20.30.40/24</span>,{' '}
                  <span className="semantic-mac">00:1a:2b:3c:4d:5e</span>
                </div>
                <div>
                  <span className="semantic-protocol">OSPF</span>{' '}
                  <span className="semantic-up">established</span> ·{' '}
                  <span className="semantic-speed">1000Mbps</span> ·{' '}
                  <span className="semantic-down">DOWN</span>{' '}
                  <span className="semantic-error">error</span>
                </div>
                <div>{"=> != === <= >= -> 0123456789"}</div>
              </div>
              <p className="settings-row__hint">
                Live preview · open terminals update immediately without reconnecting.
              </p>
            </div>

            <label className="form-checkbox settings-checkbox">
              <input
                type="checkbox"
                checked={ligatures}
                onChange={(event) => onSetLigatures(event.target.checked)}
              />
              <span>
                Enable programming ligatures where supported
                <span className="settings-checkbox__hint">{LIGATURE_LIMITATION_NOTE}</span>
              </span>
            </label>

            <label className="form-checkbox settings-checkbox">
              <input
                type="checkbox"
                checked={semanticHighlighting}
                onChange={(event) => onSetSemanticHighlighting(event.target.checked)}
              />
              <span>
                Semantic highlighting for network terms
                <span className="settings-checkbox__hint">
                  Colours interfaces, IP/MAC addresses, protocols, speeds, UP/DOWN states and
                  errors using visual-only xterm decorations. Remote bytes and copied text are
                  never modified, and no ANSI sequences are injected into the device stream.
                </span>
              </span>
            </label>

            <div className="settings-scale-footer">
              <button
                type="button"
                className="button button--ghost button--sm"
                onClick={onResetFontSettings}
                disabled={isDefaultFonts}
              >
                Reset font settings
              </button>
            </div>
          </section>

          <UpdaterSection updater={updater} onRequestInstall={onRequestInstall} />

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
