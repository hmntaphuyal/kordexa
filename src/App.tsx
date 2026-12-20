import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent } from 'react';

import { AboutDialog } from './components/common/AboutDialog';
import { BottomBar } from './components/layout/BottomBar';
import { MenuBar } from './components/layout/MenuBar';
import { StatusBar } from './components/layout/StatusBar';
import { SessionManager } from './components/session-manager/SessionManager';
import { TemporaryConnectionDialog } from './components/session-manager/TemporaryConnectionDialog';
import { SettingsPanel } from './components/settings/SettingsPanel';
import { SyncPanel } from './components/sync/SyncPanel';
import { TacacsDialog } from './components/sync/TacacsDialog';
import { TelnetWarningDialog } from './components/terminal/TelnetWarningDialog';
import { TerminalWorkspace } from './components/terminal/TerminalWorkspace';
import { useSessionManager } from './hooks/useSessionManager';
import {
  DEFAULT_TERMINAL_FONT_SIZE,
  useTerminalSettings,
} from './hooks/useTerminalSettings';
import { useTerminalTabs } from './hooks/useTerminalTabs';
import { useTheme } from './hooks/useTheme';
import { useWindowState } from './hooks/useWindowState';
import {
  executeTacacsButton,
  getAppInfo,
  getErrorMessage,
  listTacacs,
  telnetConnect,
  telnetDisconnect,
  telnetSendInput,
} from './services/backend';
import type { AppInfo } from './types/app';
import type { SavedSession, TemporaryConnectionDraft } from './types/session';
import type { TacacsCredential } from './types/sync';
import type { TelnetStateEvent, TerminalTab } from './types/terminal';

const SIDEBAR_WIDTH_KEY = 'kordexa.sidebar.width';
const SIDEBAR_COLLAPSED_KEY = 'kordexa.sidebar.collapsed';
const NOTES_OPEN_KEY = 'kordexa.notesBar.open';
const SIDEBAR_DEFAULT_WIDTH = 256;
const SIDEBAR_MIN_WIDTH = 192;
const SIDEBAR_MAX_WIDTH = 460;

function readNumber(key: string, fallback: number, min: number, max: number): number {
  try {
    const value = Number(localStorage.getItem(key));
    if (Number.isFinite(value) && value >= min && value <= max) {
      return value;
    }
  } catch {
    // Storage can be unavailable; use the default geometry.
  }
  return fallback;
}

function readBoolean(key: string, fallback: boolean): boolean {
  try {
    const value = localStorage.getItem(key);
    if (value === 'true' || value === 'false') {
      return value === 'true';
    }
  } catch {
    // ignore storage errors
  }
  return fallback;
}

function createConnectionId(): string {
  const uuid =
    typeof globalThis.crypto?.randomUUID === 'function'
      ? globalThis.crypto.randomUUID()
      : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
  return `conn-${uuid}`;
}

type ConnectTarget =
  | { kind: 'session'; sessionId: string }
  | { kind: 'temporary'; draft: TemporaryConnectionDraft };

export default function App() {
  const { theme, preference, setPreference, toggleTheme } = useTheme();
  useWindowState();

  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(() =>
    readBoolean(SIDEBAR_COLLAPSED_KEY, false),
  );
  const [sidebarWidth, setSidebarWidth] = useState(() =>
    readNumber(SIDEBAR_WIDTH_KEY, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH),
  );
  const [notesOpen, setNotesOpen] = useState(() => readBoolean(NOTES_OPEN_KEY, true));
  const [findOpen, setFindOpen] = useState(false);
  const [terminalSize, setTerminalSize] = useState<{ cols: number; rows: number } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [temporaryDialogOpen, setTemporaryDialogOpen] = useState(false);
  const [tacacsOpen, setTacacsOpen] = useState(false);
  const [tacacsEditId, setTacacsEditId] = useState<string | null>(null);
  const [tacacsButtons, setTacacsButtons] = useState<TacacsCredential[]>([]);
  const [tacacsFeedback, setTacacsFeedback] = useState<{ text: string; isError: boolean } | null>(
    null,
  );
  const feedbackTimerRef = useRef<number | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [syncOpen, setSyncOpen] = useState(false);
  const [pendingWarningTabId, setPendingWarningTabId] = useState<string | null>(null);
  const [newSessionRequest, setNewSessionRequest] = useState(0);

  /**
   * Temporary connection credentials live only in memory for the lifetime of
   * their tab and are deleted immediately when the tab closes.
   */
  const temporaryDraftsRef = useRef<Map<string, TemporaryConnectionDraft>>(new Map());

  const sessionManager = useSessionManager();
  const {
    tabs,
    activeTabId,
    activeTab,
    openSessionTab,
    openTemporaryTab,
    updateTab,
    syncSessions,
    selectTab,
    closeTab,
    reorderTab,
  } = useTerminalTabs();
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;

  const {
    fontSize,
    setFontSize,
    decreaseFontSize,
    increaseFontSize,
    canDecrease,
    canIncrease,
    uiScale,
    setUiScale,
    decreaseUiScale,
    increaseUiScale,
    resetUiScale,
    canDecreaseUiScale,
    canIncreaseUiScale,
  } = useTerminalSettings();

  useEffect(() => {
    try {
      localStorage.setItem(SIDEBAR_WIDTH_KEY, String(sidebarWidth));
    } catch {
      // ignore storage errors
    }
  }, [sidebarWidth]);

  useEffect(() => {
    try {
      localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(sidebarCollapsed));
    } catch {
      // ignore storage errors
    }
  }, [sidebarCollapsed]);

  useEffect(() => {
    try {
      localStorage.setItem(NOTES_OPEN_KEY, String(notesOpen));
    } catch {
      // ignore storage errors
    }
  }, [notesOpen]);

  const requestNewSession = useCallback(() => {
    setSidebarCollapsed(false);
    setNewSessionRequest((current) => current + 1);
  }, []);

  const handleNewSessionHandled = useCallback(() => {
    setNewSessionRequest(0);
  }, []);

  const handleResetLayout = useCallback(() => {
    setSidebarCollapsed(false);
    setSidebarWidth(SIDEBAR_DEFAULT_WIDTH);
    setNotesOpen(true);
    setFindOpen(false);
  }, []);

  useEffect(() => {
    syncSessions(sessionManager.sessions);
  }, [sessionManager.sessions, syncSessions]);

  useEffect(() => {
    let active = true;

    void getAppInfo().then((info) => {
      if (active) {
        setAppInfo(info);
      }
    });

    return () => {
      active = false;
    };
  }, []);

  const showTacacsFeedback = useCallback((text: string, isError = false) => {
    if (feedbackTimerRef.current !== null) {
      window.clearTimeout(feedbackTimerRef.current);
    }
    setTacacsFeedback({ text, isError });
    feedbackTimerRef.current = window.setTimeout(() => {
      setTacacsFeedback(null);
      feedbackTimerRef.current = null;
    }, 2500);
  }, []);

  useEffect(
    () => () => {
      if (feedbackTimerRef.current !== null) {
        window.clearTimeout(feedbackTimerRef.current);
      }
    },
    [],
  );

  const startConnection = useCallback(
    (tabId: string, target: ConnectTarget, host: string, port: number) => {
      const connectionId = createConnectionId();
      updateTab(tabId, (current) => ({
        ...current,
        connectionId,
        status: 'connecting',
        statusMessage: `Connecting to ${host}:${port}...`,
        remoteAddress: null,
      }));

      const run =
        target.kind === 'temporary'
          ? telnetConnect({
              connectionId,
              target: {
                kind: 'temporary',
                host: target.draft.host,
                port: target.draft.port,
                username: target.draft.username,
                password: target.draft.password,
                terminalType: target.draft.terminalType,
                timeoutSeconds: target.draft.timeoutSeconds,
              },
            })
          : telnetConnect({
              connectionId,
              target: { kind: 'session', sessionId: target.sessionId },
            });

      void run.catch((error: unknown) => {
        updateTab(tabId, (current) =>
          current.connectionId === connectionId
            ? {
                ...current,
                status: 'error',
                statusMessage: getErrorMessage(error),
              }
            : current,
        );
      });
    },
    [updateTab],
  );

  /**
   * Opens a saved session tab. Telnet always requires explicit confirmation
   * before any network connection is started.
   */
  const handleOpenSession = useCallback(
    (session: SavedSession) => {
      const existing = tabsRef.current.find(
        (tab) => tab.kind === 'session' && tab.sessionId === session.id,
      );
      openSessionTab(session);
      if (!session.supported) {
        return;
      }
      if (existing && (existing.status === 'connected' || existing.status === 'connecting')) {
        return;
      }
      // Automatically request the mandatory Telnet confirmation as soon as
      // the saved session opens.
      setPendingWarningTabId(session.id);
    },
    [openSessionTab],
  );

  /**
   * Requests a connection for the given tab. Always routes through the
   * unencrypted-Telnet confirmation dialog first.
   */
  const handleConnectTab = useCallback((tabId: string) => {
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab || !tab.supported) {
      return;
    }
    if (tab.status === 'connected' || tab.status === 'connecting') {
      return;
    }
    setPendingWarningTabId(tabId);
  }, []);

  const handleConfirmConnect = useCallback(() => {
    const tabId = pendingWarningTabId;
    setPendingWarningTabId(null);
    if (!tabId) {
      return;
    }
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab || !tab.supported) {
      return;
    }
    if (tab.kind === 'temporary') {
      const draft = temporaryDraftsRef.current.get(tab.id);
      if (!draft) {
        updateTab(tab.id, (current) => ({
          ...current,
          status: 'error',
          statusMessage: 'Temporary connection details are no longer available.',
        }));
        return;
      }
      startConnection(tab.id, { kind: 'temporary', draft }, draft.host, draft.port);
    } else if (tab.sessionId) {
      startConnection(
        tab.id,
        { kind: 'session', sessionId: tab.sessionId },
        tab.host,
        tab.port,
      );
    }
  }, [pendingWarningTabId, startConnection, updateTab]);

  const handleDisconnectTab = useCallback((tabId: string) => {
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab?.connectionId) {
      return;
    }
    void telnetDisconnect(tab.connectionId).catch(() => undefined);
  }, []);

  const handleCloseTab = useCallback(
    (tabId: string) => {
      const tab = tabsRef.current.find((item) => item.id === tabId);
      if (tab?.connectionId) {
        void telnetDisconnect(tab.connectionId).catch(() => undefined);
      }
      temporaryDraftsRef.current.delete(tabId);
      if (pendingWarningTabId === tabId) {
        setPendingWarningTabId(null);
      }
      closeTab(tabId);
    },
    [closeTab, pendingWarningTabId],
  );

  const handleConnectionState = useCallback(
    (event: TelnetStateEvent) => {
      const tab = tabsRef.current.find((item) => item.connectionId === event.connectionId);
      if (!tab) {
        return;
      }
      updateTab(tab.id, (current) => {
        if (current.connectionId !== event.connectionId) {
          return current;
        }
        return {
          ...current,
          status: event.status,
          statusMessage: event.message,
          remoteAddress: event.remoteAddress,
          connectionId:
            event.status === 'disconnected' || event.status === 'error'
              ? null
              : current.connectionId,
        };
      });
    },
    [updateTab],
  );

  const handleTemporarySubmit = useCallback(
    (draft: TemporaryConnectionDraft) => {
      const tab = openTemporaryTab(draft);
      temporaryDraftsRef.current.set(tab.id, draft);
      setTemporaryDialogOpen(false);
      // Automatically request the mandatory Telnet confirmation for the new
      // temporary tab.
      setPendingWarningTabId(tab.id);
    },
    [openTemporaryTab],
  );

  /*
   * Global desktop shortcuts. MenuBar exposes the same commands with
   * platform-appropriate labels.
   */
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      const mod = event.ctrlKey || event.metaKey;
      if (!mod || event.altKey) {
        return;
      }
      const key = event.key.toLowerCase();

      if (key === 'tab') {
        if (tabs.length < 2) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        const index = tabs.findIndex((tab) => tab.id === activeTabId);
        const delta = event.shiftKey ? -1 : 1;
        const nextIndex = (index + delta + tabs.length) % tabs.length;
        const next = tabs[nextIndex];
        if (next) {
          selectTab(next.id);
        }
        return;
      }

      if (
        event.shiftKey &&
        (key === '=' || key === '+' || event.code === 'Equal' || event.code === 'NumpadAdd')
      ) {
        event.preventDefault();
        event.stopPropagation();
        increaseUiScale();
        return;
      }
      if (
        event.shiftKey &&
        (key === '-' || key === '_' || event.code === 'Minus' || event.code === 'NumpadSubtract')
      ) {
        event.preventDefault();
        event.stopPropagation();
        decreaseUiScale();
        return;
      }
      if (
        event.shiftKey &&
        (key === '0' || key === ')' || event.code === 'Digit0' || event.code === 'Numpad0')
      ) {
        event.preventDefault();
        event.stopPropagation();
        resetUiScale();
        return;
      }
      if (key === '=' || key === '+') {
        event.preventDefault();
        event.stopPropagation();
        increaseFontSize();
        return;
      }
      if (key === '-') {
        event.preventDefault();
        event.stopPropagation();
        decreaseFontSize();
        return;
      }
      if (key === '0') {
        event.preventDefault();
        event.stopPropagation();
        setFontSize(DEFAULT_TERMINAL_FONT_SIZE);
        return;
      }
      if (key === 'c' && event.shiftKey) {
        event.preventDefault();
        event.stopPropagation();
        if (activeTabId) {
          handleConnectTab(activeTabId);
        }
        return;
      }
      if (key === 'd' && event.shiftKey) {
        event.preventDefault();
        event.stopPropagation();
        if (activeTabId) {
          handleDisconnectTab(activeTabId);
        }
        return;
      }
      if (key === 'f') {
        event.preventDefault();
        event.stopPropagation();
        setFindOpen(true);
        return;
      }
      if (key === 'w') {
        if (!activeTabId) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        handleCloseTab(activeTabId);
        return;
      }
      if (key === 'b') {
        event.preventDefault();
        event.stopPropagation();
        setSidebarCollapsed((collapsed) => !collapsed);
        return;
      }
      if (key === 'j') {
        event.preventDefault();
        event.stopPropagation();
        setNotesOpen((open) => !open);
        return;
      }
      if (key === 'n') {
        event.preventDefault();
        event.stopPropagation();
        requestNewSession();
        return;
      }
      if (key === ',') {
        event.preventDefault();
        event.stopPropagation();
        setSettingsOpen(true);
        return;
      }
      if (key === 'o' && event.shiftKey) {
        event.preventDefault();
        event.stopPropagation();
        setTemporaryDialogOpen(true);
      }
    };

    // Capture phase keeps application shortcuts working while xterm has focus.
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [
    activeTabId,
    decreaseFontSize,
    decreaseUiScale,
    handleCloseTab,
    handleConnectTab,
    handleDisconnectTab,
    increaseFontSize,
    increaseUiScale,
    requestNewSession,
    resetUiScale,
    selectTab,
    setFontSize,
    tabs,
  ]);

  /*
   * Native-feeling behavior guards: no chrome context menu, no browser zoom
   * gestures, and no dropped files navigating the webview away from the app.
   */
  useEffect(() => {
    const handleContextMenu = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest('input, textarea, .xterm, .selectable')) {
        return;
      }
      event.preventDefault();
    };
    const handleWheel = (event: WheelEvent) => {
      if (event.ctrlKey) {
        event.preventDefault();
      }
    };
    const handleDragOver = (event: DragEvent) => {
      if (event.dataTransfer?.types.includes('Files')) {
        event.preventDefault();
      }
    };
    const handleDrop = (event: DragEvent) => {
      if (event.dataTransfer?.files && event.dataTransfer.files.length > 0) {
        event.preventDefault();
      }
    };

    window.addEventListener('contextmenu', handleContextMenu);
    window.addEventListener('wheel', handleWheel, { passive: false });
    window.addEventListener('dragover', handleDragOver);
    window.addEventListener('drop', handleDrop);
    return () => {
      window.removeEventListener('contextmenu', handleContextMenu);
      window.removeEventListener('wheel', handleWheel);
      window.removeEventListener('dragover', handleDragOver);
      window.removeEventListener('drop', handleDrop);
    };
  }, []);

  const startSidebarResize = useCallback(
    (event: ReactMouseEvent<HTMLDivElement>) => {
      event.preventDefault();
      const startX = event.clientX;
      const startWidth = sidebarWidth;

      const onMove = (moveEvent: MouseEvent) => {
        const next = Math.min(
          SIDEBAR_MAX_WIDTH,
          Math.max(SIDEBAR_MIN_WIDTH, startWidth + (moveEvent.clientX - startX)),
        );
        setSidebarWidth(next);
      };
      const onUp = () => {
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', onUp);
        document.body.classList.remove('is-resizing-col');
      };
      document.body.classList.add('is-resizing-col');
      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', onUp);
    },
    [sidebarWidth],
  );

  const pendingWarningTab: TerminalTab | null = pendingWarningTabId
    ? tabs.find((tab) => tab.id === pendingWarningTabId) ?? null
    : null;
  const pendingWarningSession =
    pendingWarningTab?.kind === 'session' && pendingWarningTab.sessionId
      ? sessionManager.sessions.find((s) => s.id === pendingWarningTab.sessionId) ?? null
      : null;
  const pendingTemporaryDraft =
    pendingWarningTab?.kind === 'temporary'
      ? temporaryDraftsRef.current.get(pendingWarningTab.id) ?? null
      : null;

  const loadTacacsButtons = useCallback(async () => {
    try {
      const items = await listTacacs();
      setTacacsButtons(items);
    } catch {
      // Browser-only preview or backend not ready yet.
    }
  }, []);

  useEffect(() => {
    void loadTacacsButtons();
  }, [loadTacacsButtons]);

  const handleExecuteTacacs = useCallback(
    (btn: TacacsCredential) => {
      const activeConnId = activeTab?.status === 'connected' ? activeTab.connectionId : null;
      if (!activeConnId) {
        showTacacsFeedback('Connect a session first', true);
        return;
      }
      // Execute immediately in ONE click without blocking on WebKitGTK clipboard permissions.
      void executeTacacsButton(activeConnId, btn.id)
        .then(() => {
          showTacacsFeedback(`Sent ${btn.name}`);
        })
        .catch((error: unknown) => {
          showTacacsFeedback(getErrorMessage(error), true);
        });
    },
    [activeTab, showTacacsFeedback],
  );

  const handleSendNoteText = useCallback(
    (text: string) => {
      const activeConnId = activeTab?.status === 'connected' ? activeTab.connectionId : null;
      if (!activeConnId) {
        showTacacsFeedback('Connect a session first', true);
        return;
      }
      void telnetSendInput(activeConnId, text)
        .then(() => {
          showTacacsFeedback('Sent notes command');
        })
        .catch((error: unknown) => {
          showTacacsFeedback(getErrorMessage(error), true);
        });
    },
    [activeTab, showTacacsFeedback],
  );

  const canConnect = Boolean(
    activeTab &&
      activeTab.supported &&
      activeTab.status !== 'connected' &&
      activeTab.status !== 'connecting',
  );
  const canDisconnect = Boolean(
    activeTab &&
      activeTab.connectionId &&
      (activeTab.status === 'connected' || activeTab.status === 'connecting'),
  );

  const selectAdjacentTab = useCallback(
    (direction: 1 | -1) => {
      if (tabs.length < 2) {
        return;
      }
      const index = tabs.findIndex((tab) => tab.id === activeTabId);
      const nextIndex = (index + direction + tabs.length) % tabs.length;
      const next = tabs[nextIndex];
      if (next) {
        selectTab(next.id);
      }
    },
    [activeTabId, selectTab, tabs],
  );

  const version = appInfo?.version ?? '0.1.0';

  return (
    <div className="app-shell">
      <MenuBar
        theme={theme}
        sidebarCollapsed={sidebarCollapsed}
        notesOpen={notesOpen}
        hasActiveTab={Boolean(activeTab)}
        canConnect={canConnect}
        canDisconnect={canDisconnect}
        onToggleSidebar={() => setSidebarCollapsed((collapsed) => !collapsed)}
        onToggleNotes={() => setNotesOpen((open) => !open)}
        onNewSession={requestNewSession}
        onQuickConnect={() => setTemporaryDialogOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenTacacs={() => setTacacsOpen(true)}
        onOpenSync={() => setSyncOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
        onToggleTheme={toggleTheme}
        onFind={() => setFindOpen(true)}
        onConnect={() => {
          if (activeTab) {
            handleConnectTab(activeTab.id);
          }
        }}
        onDisconnect={() => {
          if (activeTab) {
            handleDisconnectTab(activeTab.id);
          }
        }}
        onCloseTab={() => {
          if (activeTabId) {
            handleCloseTab(activeTabId);
          }
        }}
        onNextTab={() => selectAdjacentTab(1)}
        onPreviousTab={() => selectAdjacentTab(-1)}
        onIncreaseFontSize={increaseFontSize}
        onDecreaseFontSize={decreaseFontSize}
        onIncreaseUiScale={increaseUiScale}
        onDecreaseUiScale={decreaseUiScale}
        onResetUiScale={resetUiScale}
        onResetLayout={handleResetLayout}
      />

      <div className="app-body">
        {!sidebarCollapsed ? (
          <>
            <SessionManager
              manager={sessionManager}
              width={sidebarWidth}
              activeSessionId={activeTab?.sessionId ?? null}
              onOpenSession={handleOpenSession}
              onOpenTemporary={() => setTemporaryDialogOpen(true)}
              newSessionRequest={newSessionRequest}
              onNewSessionHandled={handleNewSessionHandled}
            />
            <div
              className="sidebar-splitter"
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize session sidebar"
              title="Drag to resize sidebar"
              onMouseDown={startSidebarResize}
              onDoubleClick={() => setSidebarWidth(SIDEBAR_DEFAULT_WIDTH)}
            />
          </>
        ) : null}

        <TerminalWorkspace
          theme={theme}
          fontSize={fontSize}
          uiScale={uiScale}
          version={version}
          tabs={tabs}
          activeTabId={activeTabId}
          findOpen={findOpen}
          onOpenFind={() => setFindOpen(true)}
          onCloseFind={() => setFindOpen(false)}
          onSelectTab={selectTab}
          onCloseTab={handleCloseTab}
          onReorderTab={reorderTab}
          onNewSession={requestNewSession}
          onConnectTab={handleConnectTab}
          onDisconnectTab={handleDisconnectTab}
          onConnectionState={handleConnectionState}
          onActiveSizeChange={setTerminalSize}
        />
      </div>

      <BottomBar
        buttons={tacacsButtons}
        activeConnectionId={activeTab?.status === 'connected' ? activeTab.connectionId : null}
        feedback={tacacsFeedback}
        notesOpen={notesOpen}
        onToggleNotes={() => setNotesOpen((open) => !open)}
        onExecuteButton={handleExecuteTacacs}
        onAddButton={() => {
          setTacacsEditId(null);
          setTacacsOpen(true);
        }}
        onEditButton={(btn) => {
          setTacacsEditId(btn.id);
          setTacacsOpen(true);
        }}
        onSendCommandText={handleSendNoteText}
        onOpenAbout={() => setAboutOpen(true)}
      />

      <StatusBar info={appInfo} activeTab={activeTab} terminalSize={terminalSize} />

      {temporaryDialogOpen ? (
        <TemporaryConnectionDialog
          onSubmit={handleTemporarySubmit}
          onClose={() => setTemporaryDialogOpen(false)}
        />
      ) : null}

      {pendingWarningTab ? (
        <TelnetWarningDialog
          tab={pendingWarningTab}
          hasSavedCredential={Boolean(pendingWarningSession?.hasCredential)}
          hasTemporaryPassword={Boolean(pendingTemporaryDraft?.password)}
          onConfirm={handleConfirmConnect}
          onCancel={() => setPendingWarningTabId(null)}
        />
      ) : null}

      {tacacsOpen ? (
        <TacacsDialog
          activeConnectionId={activeTab?.status === 'connected' ? activeTab.connectionId : null}
          initialEditId={tacacsEditId}
          onChanged={loadTacacsButtons}
          onClose={() => {
            setTacacsOpen(false);
            setTacacsEditId(null);
          }}
        />
      ) : null}

      {aboutOpen ? (
        <AboutDialog version={version} onClose={() => setAboutOpen(false)} />
      ) : null}

      {syncOpen ? (
        <SyncPanel
          onReloadSessions={() => sessionManager.reload()}
          onClose={() => setSyncOpen(false)}
        />
      ) : null}

      {settingsOpen ? (
        <SettingsPanel
          preference={preference}
          onChangePreference={setPreference}
          fontSize={fontSize}
          onSetFontSize={setFontSize}
          onDecreaseFontSize={decreaseFontSize}
          onIncreaseFontSize={increaseFontSize}
          canDecreaseFontSize={canDecrease}
          canIncreaseFontSize={canIncrease}
          uiScale={uiScale}
          onSetUiScale={setUiScale}
          onDecreaseUiScale={decreaseUiScale}
          onIncreaseUiScale={increaseUiScale}
          onResetUiScale={resetUiScale}
          canDecreaseUiScale={canDecreaseUiScale}
          canIncreaseUiScale={canIncreaseUiScale}
          version={version}
          onClose={() => setSettingsOpen(false)}
        />
      ) : null}
    </div>
  );
}
