import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { listen } from '@tauri-apps/api/event';

import { telnetResize, telnetSendInput } from '../../services/backend';
import { shortcut } from '../../services/platform';
import type {
  TelnetEvent,
  TelnetStateEvent,
  TerminalHandle,
  TerminalTab,
} from '../../types/terminal';
import type { Theme } from '../../types/theme';
import type {
  TerminalFontFamily,
  TerminalFontWeight,
} from '../../terminal/terminalFonts';
import { TerminalIcon } from '../common/icons';
import { TerminalSearch } from '../search/TerminalSearch';
import { TerminalTabBar } from './TerminalTabBar';
import { TerminalToolbar } from './TerminalToolbar';
import { TerminalView } from './TerminalView';

interface TerminalWorkspaceProps {
  theme: Theme;
  fontSize: number;
  fontFamily: TerminalFontFamily;
  fontWeight: TerminalFontWeight;
  lineHeight: number;
  ligatures: boolean;
  semanticHighlighting: boolean;
  uiScale: number;
  version: string;
  tabs: TerminalTab[];
  activeTabId: string | null;
  findOpen: boolean;
  onOpenFind: () => void;
  onCloseFind: () => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onCloseTabs: (tabIds: string[]) => void;
  onReorderTab: (tabId: string, targetId: string) => void;
  onNewSession: () => void;
  onConnectTab: (tabId: string) => void;
  onDisconnectTab: (tabId: string) => void;
  onConnectionState: (event: TelnetStateEvent) => void;
  onActiveSizeChange: (size: { cols: number; rows: number } | null) => void;
}

function TerminalEmptyState() {
  const hints = useMemo(
    () => [
      { label: 'New session', keys: shortcut('N') },
      { label: 'Quick connect', keys: shortcut('Shift+O') },
      { label: 'Find', keys: shortcut('F') },
    ],
    [],
  );

  return (
    <div className="terminal-empty">
      <TerminalIcon size={22} className="terminal-empty__icon" />
      <p className="terminal-empty__text">No terminal open</p>
      <div className="terminal-empty__hints" aria-label="Keyboard shortcuts">
        {hints.map((hint) => (
          <span key={hint.label} className="terminal-empty__hint">
            <kbd>{hint.keys}</kbd>
            {hint.label}
          </span>
        ))}
      </div>
    </div>
  );
}

function decodeBase64(data: string): Uint8Array {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

export function TerminalWorkspace({
  theme,
  fontSize,
  fontFamily,
  fontWeight,
  lineHeight,
  ligatures,
  semanticHighlighting,
  uiScale,
  version,
  tabs,
  activeTabId,
  findOpen,
  onOpenFind,
  onCloseFind,
  onSelectTab,
  onCloseTab,
  onCloseTabs,
  onReorderTab,
  onNewSession,
  onConnectTab,
  onDisconnectTab,
  onConnectionState,
  onActiveSizeChange,
}: TerminalWorkspaceProps) {
  const handlesRef = useRef<Map<string, TerminalHandle>>(new Map());
  const pendingOutputRef = useRef<Map<string, Uint8Array[]>>(new Map());
  const activeTabIdRef = useRef<string | null>(activeTabId);
  const tabsRef = useRef(tabs);
  const onConnectionStateRef = useRef(onConnectionState);
  const onActiveSizeChangeRef = useRef(onActiveSizeChange);
  const [activeHandle, setActiveHandle] = useState<TerminalHandle | null>(null);

  activeTabIdRef.current = activeTabId;
  tabsRef.current = tabs;
  onConnectionStateRef.current = onConnectionState;
  onActiveSizeChangeRef.current = onActiveSizeChange;

  const registerHandle = useCallback((tabId: string, handle: TerminalHandle) => {
    handlesRef.current.set(tabId, handle);
    const pending = pendingOutputRef.current.get(tabId);
    if (pending) {
      pendingOutputRef.current.delete(tabId);
      for (const chunk of pending) {
        handle.terminal.write(chunk);
      }
    }
    if (activeTabIdRef.current === tabId) {
      setActiveHandle(handle);
    }
  }, []);

  const unregisterHandle = useCallback((tabId: string) => {
    handlesRef.current.delete(tabId);
    pendingOutputRef.current.delete(tabId);
    if (activeTabIdRef.current === tabId) {
      setActiveHandle(null);
    }
  }, []);

  useEffect(() => {
    if (!activeTabId) {
      setActiveHandle(null);
      return;
    }
    setActiveHandle(handlesRef.current.get(activeTabId) ?? null);
  }, [activeTabId]);

  useEffect(() => {
    if (!activeHandle) {
      onActiveSizeChangeRef.current(null);
      return;
    }
    const size = activeHandle.fit();
    onActiveSizeChangeRef.current(size ?? null);
  }, [activeHandle]);

  // Webview zoom changes the CSS viewport; refit every mounted terminal so the
  // remote PTY/Telnet window size stays in sync after a display-scale change.
  useEffect(() => {
    const frame = window.requestAnimationFrame(() => {
      for (const handle of handlesRef.current.values()) {
        handle.fit();
      }
    });
    return () => window.cancelAnimationFrame(frame);
  }, [uiScale]);

  const handleInput = useCallback((tabId: string, data: string) => {
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab || !tab.supported || tab.status !== 'connected' || !tab.connectionId) {
      return;
    }
    // Never log terminal input: it may contain passwords or device secrets.
    void telnetSendInput(tab.connectionId, data).catch(() => undefined);
  }, []);

  const handleResize = useCallback((tabId: string, cols: number, rows: number) => {
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab) {
      return;
    }
    if (tabId === activeTabIdRef.current) {
      onActiveSizeChangeRef.current({ cols, rows });
    }
    if (tab.status !== 'connected' || !tab.connectionId) {
      return;
    }
    void telnetResize(tab.connectionId, cols, rows).catch(() => undefined);
  }, []);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void listen<TelnetEvent>('telnet:event', (event) => {
      if (disposed) {
        return;
      }
      const payload = event.payload;
      if (payload.type === 'output') {
        const tab = tabsRef.current.find((item) => item.connectionId === payload.connectionId);
        if (!tab) {
          return;
        }
        const bytes = decodeBase64(payload.data);
        const handle = handlesRef.current.get(tab.id);
        if (!handle) {
          // The connection can deliver its first prompt before React mounts
          // the terminal view. Buffer a bounded amount so the initial login
          // output is not lost.
          const pending = pendingOutputRef.current.get(tab.id) ?? [];
          const pendingBytes = pending.reduce((total, chunk) => total + chunk.length, 0);
          if (pendingBytes + bytes.length <= 128 * 1024) {
            pending.push(bytes);
            pendingOutputRef.current.set(tab.id, pending);
          }
          return;
        }
        // Write network bytes straight into xterm without React state updates.
        handle.terminal.write(bytes);
        return;
      }
      onConnectionStateRef.current(payload);
    })
      .then((dispose) => {
        if (disposed) {
          dispose();
        } else {
          unlisten = dispose;
        }
      })
      .catch((error: unknown) => {
        console.warn(
          'Unable to subscribe to Telnet connection events.',
          error instanceof Error ? error.message : 'Unknown error',
        );
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const activeTab = tabs.find((tab) => tab.id === activeTabId) ?? null;

  return (
    <main className="workspace" aria-label="Terminal workspace">
      <TerminalTabBar
        tabs={tabs}
        activeTabId={activeTabId}
        onSelect={onSelectTab}
        onClose={onCloseTab}
        onCloseTabs={onCloseTabs}
        onReorder={onReorderTab}
        onNew={onNewSession}
      />

      <TerminalToolbar
        activeTab={activeTab}
        onConnect={onConnectTab}
        onReconnect={onConnectTab}
        onDisconnect={onDisconnectTab}
        onFind={onOpenFind}
      />

      <div className="workspace__content">
        {tabs.length === 0 ? (
          <TerminalEmptyState />
        ) : (
          tabs.map((tab) => (
            <div
              key={tab.id}
              className="terminal-pane"
              role="tabpanel"
              aria-label={`${tab.title} terminal`}
              hidden={tab.id !== activeTabId}
            >
              <TerminalView
                tab={tab}
                version={version}
                theme={theme}
                fontSize={fontSize}
                fontFamily={fontFamily}
                fontWeight={fontWeight}
                lineHeight={lineHeight}
                ligatures={ligatures}
                semanticHighlighting={semanticHighlighting}
                isActive={tab.id === activeTabId}
                onReady={registerHandle}
                onDispose={unregisterHandle}
                onInput={handleInput}
                onResize={handleResize}
                onReconnect={onConnectTab}
              />
            </div>
          ))
        )}

        <TerminalSearch
          terminal={activeHandle}
          connectionId={activeTab?.connectionId ?? null}
          theme={theme}
          open={findOpen}
          onClose={onCloseFind}
        />
      </div>
    </main>
  );
}
