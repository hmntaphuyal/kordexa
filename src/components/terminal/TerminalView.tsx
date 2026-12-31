import { useEffect, useRef } from 'react';

import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { Terminal } from '@xterm/xterm';

import { clipboardReadText, clipboardWriteText } from '../../services/backend';
import {
  attachSemanticHighlighting,
  type SemanticHighlightController,
} from '../../terminal/semanticHighlight';
import {
  readSemanticColors,
  readTerminalTheme,
} from '../../terminal/terminalTheme';
import {
  terminalFontStack,
  terminalLigatureStyles,
  type TerminalFontFamily,
  type TerminalFontWeight,
} from '../../terminal/terminalFonts';
import type { TerminalHandle, TerminalTab } from '../../types/terminal';
import type { Theme } from '../../types/theme';
import { TerminalBanner } from './TerminalBanner';

interface TerminalViewProps {
  tab: TerminalTab;
  version: string;
  theme: Theme;
  fontSize: number;
  fontFamily: TerminalFontFamily;
  fontWeight: TerminalFontWeight;
  lineHeight: number;
  ligatures: boolean;
  semanticHighlighting: boolean;
  isActive: boolean;
  onReady: (tabId: string, handle: TerminalHandle) => void;
  onDispose: (tabId: string) => void;
  onInput: (tabId: string, data: string) => void;
  onResize: (tabId: string, cols: number, rows: number) => void;
  onReconnect: (tabId: string) => void;
}

/**
 * Imperative xterm.js wrapper. Output and buffers stay outside React state;
 * each mounted terminal owns an independent Terminal, Fit, Search and
 * Unicode 11 addon instance and disposes all of them on unmount.
 */
export function TerminalView({
  tab,
  version,
  theme,
  fontSize,
  fontFamily,
  fontWeight,
  lineHeight,
  ligatures,
  semanticHighlighting,
  isActive,
  onReady,
  onDispose,
  onInput,
  onResize,
  onReconnect,
}: TerminalViewProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const fitRef = useRef<() => void>(() => undefined);
  const semanticRef = useRef<SemanticHighlightController | null>(null);
  const initialTabRef = useRef(tab);
  const initialFontRef = useRef({ fontSize, fontFamily, fontWeight, lineHeight, ligatures });
  const semanticEnabledRef = useRef(semanticHighlighting);
  const callbacksRef = useRef({ onReady, onDispose, onInput, onResize, onReconnect });
  const connectedRef = useRef(false);
  const tabStateRef = useRef({ status: tab.status, supported: tab.supported, isActive });

  semanticEnabledRef.current = semanticHighlighting;
  callbacksRef.current = { onReady, onDispose, onInput, onResize, onReconnect };
  tabStateRef.current = { status: tab.status, supported: tab.supported, isActive };

  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }

    const initialFont = initialFontRef.current;
    const terminal = new Terminal({
      // Required by @xterm/addon-unicode11 and semantic decorations to register.
      allowProposedApi: true,
      convertEol: false,
      cursorBlink: true,
      cursorStyle: 'block',
      disableStdin: true,
      fontFamily: terminalFontStack(initialFont.fontFamily),
      fontSize: initialFont.fontSize,
      fontWeight: initialFont.fontWeight,
      fontWeightBold: Math.min(700, Math.max(600, initialFont.fontWeight)),
      letterSpacing: 0,
      lineHeight: initialFont.lineHeight,
      scrollback: 5000,
      theme: readTerminalTheme(),
    });

    const fitAddon = new FitAddon();
    const unicode11Addon = new Unicode11Addon();
    const searchAddon = new SearchAddon({ highlightLimit: 1000 });
    terminal.loadAddon(fitAddon);
    terminal.loadAddon(unicode11Addon);
    terminal.loadAddon(searchAddon);
    terminal.unicode.activeVersion = '11';

    terminal.open(host);
    terminalRef.current = terminal;
    const applyHostFontStyles = (currentLigatures: boolean) => {
      const styles = terminalLigatureStyles(currentLigatures);
      host.style.fontVariantLigatures = styles.fontVariantLigatures;
      host.style.fontFeatureSettings = styles.fontFeatureSettings;
    };
    applyHostFontStyles(initialFont.ligatures);
    semanticRef.current = attachSemanticHighlighting(
      terminal,
      readSemanticColors,
      () => semanticEnabledRef.current,
    );

    const tabInfo = initialTabRef.current;
    let frameId = 0;
    let disposed = false;

    const scheduleFit = () => {
      if (disposed) {
        return;
      }
      cancelAnimationFrame(frameId);
      frameId = requestAnimationFrame(() => {
        if (disposed || !host.isConnected || host.clientWidth === 0 || host.clientHeight === 0) {
          return;
        }
        try {
          fitAddon.fit();
          callbacksRef.current.onResize(tabInfo.id, terminal.cols, terminal.rows);
        } catch {
          // Layout measurements can be transient during resize; the next
          // ResizeObserver notification will retry.
        }
      });
    };

    fitRef.current = scheduleFit;

    const resizeObserver = new ResizeObserver(scheduleFit);
    resizeObserver.observe(host);
    scheduleFit();

    const inputDisposable = terminal.onData((data) => {
      callbacksRef.current.onInput(tabInfo.id, data);
    });
    const resizeDisposable = terminal.onResize(({ cols, rows }) => {
      callbacksRef.current.onResize(tabInfo.id, cols, rows);
    });

    // Auto-copy selected text to the OS clipboard for quick terminal workflows.
    let lastCopied = '';
    const selectionDisposable = terminal.onSelectionChange(() => {
      const selected = terminal.getSelection();
      if (!selected) {
        return;
      }
      lastCopied = selected;
      void clipboardWriteText(selected).catch(() => {
        if (navigator.clipboard?.writeText) {
          void navigator.clipboard.writeText(selected).catch(() => undefined);
        }
      });
    });

    const pasteFromSystemClipboard = () => {
      if (!connectedRef.current) {
        return;
      }
      const sendPaste = (text: string) => {
        if (!text) return;
        // Go through xterm's paste pipeline so newline normalization and
        // bracketed-paste mode work, and onData forwards the full text.
        terminal.paste(text);
      };
      const readWebviewFallback = () => {
        if (!navigator.clipboard?.readText) {
          sendPaste(lastCopied);
          return;
        }
        void navigator.clipboard
          .readText()
          .then((fallback) => sendPaste(fallback))
          .catch(() => sendPaste(lastCopied));
      };
      // Prefer the native OS clipboard so text copied *outside* Kordexa
      // (browser, editor, Notes or other apps) always pastes reliably on
      // Linux/Windows/macOS. Only fall back to the webview clipboard (and
      // finally the last terminal auto-copy) when native access fails, so an
      // intentionally empty/non-text clipboard never pastes stale text.
      void clipboardReadText()
        .then((text) => sendPaste(text))
        .catch(readWebviewFallback);
    };

    // Right-click pastes clipboard instantly into the active connected Telnet
    // session. Handle it in the capture phase so xterm's own right-click
    // handler cannot alter the selection (or auto-copy it over the clipboard)
    // before we read the current system clipboard.
    const handleContextMenu = (event: MouseEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (!connectedRef.current) {
        return;
      }
      terminal.focus();
      pasteFromSystemClipboard();
    };
    host.addEventListener('contextmenu', handleContextMenu, true);

    // Support Ctrl+Shift+V / Shift+Insert from the system clipboard as well,
    // and Enter to reconnect on disconnected/errored tabs.
    terminal.attachCustomKeyEventHandler((event) => {
      if (event.type === 'keydown') {
        const isPasteShortcut =
          (event.ctrlKey && event.shiftKey && (event.key === 'V' || event.key === 'v')) ||
          (event.shiftKey && event.key === 'Insert');
        if (isPasteShortcut && connectedRef.current) {
          event.preventDefault();
          event.stopPropagation();
          pasteFromSystemClipboard();
          return false;
        }
      }
      if (
        event.key !== 'Enter' ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        event.shiftKey
      ) {
        return true;
      }
      const current = tabStateRef.current;
      if (
        !current.isActive ||
        !current.supported ||
        (current.status !== 'disconnected' && current.status !== 'error')
      ) {
        return true;
      }
      if (event.type === 'keydown' && !event.repeat) {
        event.preventDefault();
        event.stopPropagation();
        callbacksRef.current.onReconnect(tabInfo.id);
      }
      return false;
    });

    callbacksRef.current.onReady(tabInfo.id, {
      terminal,
      search: searchAddon,
      fit: () => {
        try {
          fitAddon.fit();
          return { cols: terminal.cols, rows: terminal.rows };
        } catch {
          return null;
        }
      },
      focus: () => terminal.focus(),
    });

    return () => {
      disposed = true;
      cancelAnimationFrame(frameId);
      resizeObserver.disconnect();
      host.removeEventListener('contextmenu', handleContextMenu, true);
      selectionDisposable.dispose();
      inputDisposable.dispose();
      resizeDisposable.dispose();
      fitRef.current = () => undefined;
      semanticRef.current?.dispose();
      semanticRef.current = null;
      terminalRef.current = null;
      callbacksRef.current.onDispose(tabInfo.id);
      terminal.dispose();
    };
  }, []);

  useEffect(() => {
    const terminal = terminalRef.current;
    if (terminal) {
      terminal.options.theme = readTerminalTheme();
      semanticRef.current?.refresh();
    }
  }, [theme]);

  useEffect(() => {
    const terminal = terminalRef.current;
    const host = hostRef.current;
    if (!terminal || !host) {
      return;
    }
    terminal.options.fontSize = fontSize;
    terminal.options.fontFamily = terminalFontStack(fontFamily);
    terminal.options.fontWeight = fontWeight;
    terminal.options.fontWeightBold = Math.min(700, Math.max(600, fontWeight));
    terminal.options.lineHeight = lineHeight;
    const styles = terminalLigatureStyles(ligatures);
    host.style.fontVariantLigatures = styles.fontVariantLigatures;
    host.style.fontFeatureSettings = styles.fontFeatureSettings;
    fitRef.current();
    semanticRef.current?.refresh();
  }, [fontSize, fontFamily, fontWeight, lineHeight, ligatures]);

  useEffect(() => {
    semanticRef.current?.refresh();
  }, [semanticHighlighting]);

  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal) {
      return;
    }
    const isConnected = tab.supported && tab.status === 'connected';
    terminal.options.disableStdin = !isConnected;
    if (isActive) {
      terminal.focus();
    }
  }, [isActive, tab.status, tab.supported]);

  useEffect(() => {
    if (tab.status === 'connected') {
      fitRef.current();
    }
  }, [tab.status]);

  useEffect(() => {
    connectedRef.current = tab.status === 'connected';
  }, [tab.status]);

  return (
    <div className="terminal-view" role="region" aria-label={`${tab.title} terminal`}>
      <TerminalBanner tab={tab} version={version} />
      <div className="terminal-view__host" ref={hostRef} />
    </div>
  );
}
