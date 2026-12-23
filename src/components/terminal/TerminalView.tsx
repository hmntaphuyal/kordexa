import { useEffect, useRef } from 'react';

import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { Terminal } from '@xterm/xterm';

import { clipboardReadText, clipboardWriteText } from '../../services/backend';
import { readTerminalTheme } from '../../terminal/terminalTheme';
import type { TerminalHandle, TerminalTab } from '../../types/terminal';
import type { Theme } from '../../types/theme';
import { TerminalBanner } from './TerminalBanner';

interface TerminalViewProps {
  tab: TerminalTab;
  version: string;
  theme: Theme;
  fontSize: number;
  isActive: boolean;
  onReady: (tabId: string, handle: TerminalHandle) => void;
  onDispose: (tabId: string) => void;
  onInput: (tabId: string, data: string) => void;
  onResize: (tabId: string, cols: number, rows: number) => void;
  onReconnect: (tabId: string) => void;
}

export const TERMINAL_FONT_FAMILY =
  "'JetBrains Mono', 'Cascadia Mono', 'Fira Code', 'DejaVu Sans Mono', ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace";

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
  const initialTabRef = useRef(tab);
  const fontSizeRef = useRef(fontSize);
  const callbacksRef = useRef({ onReady, onDispose, onInput, onResize, onReconnect });
  const connectedRef = useRef(false);
  const tabStateRef = useRef({ status: tab.status, supported: tab.supported, isActive });

  fontSizeRef.current = fontSize;
  callbacksRef.current = { onReady, onDispose, onInput, onResize, onReconnect };
  tabStateRef.current = { status: tab.status, supported: tab.supported, isActive };

  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }

    const terminal = new Terminal({
      // Required by @xterm/addon-unicode11 to register/activate Unicode 11.
      allowProposedApi: true,
      convertEol: false,
      cursorBlink: false,
      cursorStyle: 'bar',
      disableStdin: true,
      fontFamily: TERMINAL_FONT_FAMILY,
      fontSize: fontSizeRef.current,
      fontWeight: '400',
      fontWeightBold: '600',
      letterSpacing: 0,
      lineHeight: 1.25,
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
      // Prefer the native OS clipboard so text copied *outside* Kordexa
      // (browser, editor, other apps) always pastes reliably on Linux/Windows/macOS.
      void clipboardReadText()
        .then((text) => {
          if (text) {
            sendPaste(text);
            return;
          }
          if (navigator.clipboard?.readText) {
            return navigator.clipboard
              .readText()
              .then((fallback) => sendPaste(fallback || lastCopied))
              .catch(() => sendPaste(lastCopied));
          }
          sendPaste(lastCopied);
        })
        .catch(() => {
          if (navigator.clipboard?.readText) {
            void navigator.clipboard
              .readText()
              .then((fallback) => sendPaste(fallback || lastCopied))
              .catch(() => sendPaste(lastCopied));
          } else {
            sendPaste(lastCopied);
          }
        });
    };

    // Right-click pastes clipboard instantly into the active connected Telnet session.
    const handleContextMenu = (event: MouseEvent) => {
      event.preventDefault();
      pasteFromSystemClipboard();
    };
    host.addEventListener('contextmenu', handleContextMenu);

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
      host.removeEventListener('contextmenu', handleContextMenu);
      selectionDisposable.dispose();
      inputDisposable.dispose();
      resizeDisposable.dispose();
      fitRef.current = () => undefined;
      terminalRef.current = null;
      callbacksRef.current.onDispose(tabInfo.id);
      terminal.dispose();
    };
  }, []);

  useEffect(() => {
    const terminal = terminalRef.current;
    if (terminal) {
      terminal.options.theme = readTerminalTheme();
    }
  }, [theme]);

  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal) {
      return;
    }
    terminal.options.fontSize = fontSize;
    fitRef.current();
  }, [fontSize]);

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
