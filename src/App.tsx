import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent } from 'react';

import { AboutDialog } from './components/common/AboutDialog';
import { BottomBar } from './components/layout/BottomBar';
import { MenuBar } from './components/layout/MenuBar';
import { StatusBar } from './components/layout/StatusBar';
import { SessionManager } from './components/session-manager/SessionManager';
import { TemporaryConnectionDialog } from './components/session-manager/TemporaryConnectionDialog';
import { SettingsPanel } from './components/settings/SettingsPanel';
import type { DataMutationOptions } from './components/settings/DataManagementSections';
import { SyncPanel } from './components/sync/SyncPanel';
import { TacacsDialog } from './components/sync/TacacsDialog';
import { TacacsImportDialog } from './components/sync/TacacsImportDialog';
import { TerminalWorkspace } from './components/terminal/TerminalWorkspace';
import { UpdateConfirmDialog } from './components/updater/UpdateConfirmDialog';
import { UpdaterNotice } from './components/updater/UpdaterNotice';
import { useSessionManager } from './hooks/useSessionManager';
import {
  DEFAULT_TERMINAL_FONT_SIZE,
  useTerminalSettings,
} from './hooks/useTerminalSettings';
import { useTerminalTabs } from './hooks/useTerminalTabs';
import { useTheme } from './hooks/useTheme';
import { useUpdater } from './hooks/useUpdater';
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
import type { TelnetStateEvent } from './types/terminal';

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
  const updater = useUpdater();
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
  const [updateConfirmOpen, setUpdateConfirmOpen] = useState(false);
  const [temporaryDialogOpen, setTemporaryDialogOpen] = useState(false);
  const [tacacsOpen, setTacacsOpen] = useState(false);
  const [tacacsImportOpen, setTacacsImportOpen] = useState(false);
  const [tacacsEditId, setTacacsEditId] = useState<string | null>(null);
  const [tacacsButtons, setTacacsButtons] = useState<TacacsCredential[]>([]);
  const [tacacsFeedback, setTacacsFeedback] = useState<{ text: string; isError: boolean } | null>(
    null,
  );
  const feedbackTimerRef = useRef<number | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [syncOpen, setSyncOpen] = useState(false);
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
    closeTabs,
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
    fontFamily,
    setFontFamily,
    fontWeight,
    setFontWeight,
    lineHeight,
    setLineHeight,
    ligatures,
    setLigatures,
    semanticHighlighting,
    setSemanticHighlighting,
    resetFontSettings,
    fontAvailability,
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
   * Opens a saved session tab and connects immediately. The permanent status
   * bar warning and terminal notice keep the unencrypted Telnet risk visible
   * without blocking the connection behind a confirmation dialog.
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
      const tabId = existing?.id ?? session.id;
      startConnection(
        tabId,
        { kind: 'session', sessionId: session.id },
        session.host,
        session.port,
      );
    },
    [openSessionTab, startConnection],
  );

  /**
   * Connects or reconnects the given tab immediately without another dialog.
   * The status bar, terminal screen and toolbar show the unencrypted-Telnet
   * warning and current connection state.
   */
  const handleConnectTab = useCallback(
    (tabId: string) => {
      const tab = tabsRef.current.find((item) => item.id === tabId);
      if (!tab || !tab.supported) {
        return;
      }
      if (tab.status === 'connected' || tab.status === 'connecting') {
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
        return;
      }
      if (tab.sessionId) {
        startConnection(
          tab.id,
          { kind: 'session', sessionId: tab.sessionId },
          tab.host,
          tab.port,
        );
      }
    },
    [startConnection, updateTab],
  );

  const handleDisconnectTab = useCallback((tabId: string) => {
    const tab = tabsRef.current.find((item) => item.id === tabId);
    if (!tab?.connectionId) {
      return;
    }
    void telnetDisconnect(tab.connectionId).catch(() => undefined);
  }, []);

  const handleCloseTabs = useCallback(
    (tabIds: string[]) => {
      if (tabIds.length === 0) {
        return;
      }
      const closingIds = new Set(tabIds);
      for (const tab of tabsRef.current) {
        if (!closingIds.has(tab.id)) {
          continue;
        }
        if (tab.connectionId) {
          void telnetDisconnect(tab.connectionId).catch(() => undefined);
        }
        temporaryDraftsRef.current.delete(tab.id);
      }
      closeTabs(tabIds);
    },
    [closeTabs],
  );

  const handleCloseTab = useCallback(
    (tabId: string) => {
      handleCloseTabs([tabId]);
    },
    [handleCloseTabs],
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
      startConnection(tab.id, { kind: 'temporary', draft }, draft.host, draft.port);
    },
    [openTemporaryTab, startConnection],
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

  const handleDataMutated = useCallback(
    async (options?: DataMutationOptions) => {
      if (options?.closeAllTabs) {
        const ids = tabsRef.current.map((tab) => tab.id);
        handleCloseTabs(ids);
        temporaryDraftsRef.current.clear();
      } else if (options?.closeSessionIds && options.closeSessionIds.length > 0) {
        const deleted = new Set(options.closeSessionIds);
        const ids = tabsRef.current
          .filter((tab) => tab.sessionId !== null && deleted.has(tab.sessionId))
          .map((tab) => tab.id);
        handleCloseTabs(ids);
      }
      await sessionManager.reload();
      if (options?.reloadTacacs) {
        await loadTacacsButtons();
      }
    },
    [handleCloseTabs, loadTacacsButtons, sessionManager],
  );

  const handleApplicationDataReset = useCallback(() => {
    const ids = tabsRef.current.map((tab) => tab.id);
    handleCloseTabs(ids);
    temporaryDraftsRef.current.clear();
    try {
      const keys: string[] = [];
      for (let index = 0; index < window.localStorage.length; index += 1) {
        const key = window.localStorage.key(index);
        if (key && key.startsWith('kordexa.')) {
          keys.push(key);
        }
      }
      for (const key of keys) {
        window.localStorage.removeItem(key);
      }
    } catch {
      // Webview data may already have been cleared by the backend.
    }
    window.location.reload();
  }, [handleCloseTabs]);

  const version = appInfo?.version ?? import.meta.env.VITE_APP_VERSION;
  const activeSessionCount = tabs.filter(
    (tab) => tab.status === 'connected' || tab.status === 'connecting',
  ).length;
  const updateVersion = updater.snapshot.update?.version ?? '';
  const requestInstallUpdate = useCallback(() => {
    if (!updater.updateAvailable) {
      return;
    }
    setUpdateConfirmOpen(true);
  }, [updater.updateAvailable]);
  const confirmInstallUpdate = useCallback(() => {
    setUpdateConfirmOpen(false);
    // The user explicitly confirmed the restart/active-session warning in the
    // dialog, so the backend may close active sessions and install.
    void updater.installUpdate(true);
  }, [updater]);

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
        onImportTacacs={() => setTacacsImportOpen(true)}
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
          fontFamily={fontFamily}
          fontWeight={fontWeight}
          lineHeight={lineHeight}
          ligatures={ligatures}
          semanticHighlighting={semanticHighlighting}
          uiScale={uiScale}
          version={version}
          tabs={tabs}
          activeTabId={activeTabId}
          findOpen={findOpen}
          onOpenFind={() => setFindOpen(true)}
          onCloseFind={() => setFindOpen(false)}
          onSelectTab={selectTab}
          onCloseTab={handleCloseTab}
          onCloseTabs={handleCloseTabs}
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
        onImportButtons={() => setTacacsImportOpen(true)}
        onEditButton={(btn) => {
          setTacacsEditId(btn.id);
          setTacacsOpen(true);
        }}
        onSendCommandText={handleSendNoteText}
      />

      <StatusBar
        info={appInfo}
        activeTab={activeTab}
        terminalSize={terminalSize}
        onOpenAbout={() => setAboutOpen(true)}
      />

      {temporaryDialogOpen ? (
        <TemporaryConnectionDialog
          onSubmit={handleTemporarySubmit}
          onClose={() => setTemporaryDialogOpen(false)}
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

      {tacacsImportOpen ? (
        <TacacsImportDialog
          onImported={async () => {
            await loadTacacsButtons();
            showTacacsFeedback('TACACS buttons imported');
          }}
          onClose={() => setTacacsImportOpen(false)}
        />
      ) : null}

      <UpdaterNotice
        updater={updater}
        onRequestInstall={requestInstallUpdate}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      {updateConfirmOpen ? (
        <UpdateConfirmDialog
          version={updateVersion}
          activeSessionCount={activeSessionCount}
          onConfirm={confirmInstallUpdate}
          onCancel={() => setUpdateConfirmOpen(false)}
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
          fontFamily={fontFamily}
          onSetFontFamily={setFontFamily}
          fontWeight={fontWeight}
          onSetFontWeight={setFontWeight}
          lineHeight={lineHeight}
          onSetLineHeight={setLineHeight}
          ligatures={ligatures}
          onSetLigatures={setLigatures}
          semanticHighlighting={semanticHighlighting}
          onSetSemanticHighlighting={setSemanticHighlighting}
          onResetFontSettings={resetFontSettings}
          fontAvailability={fontAvailability}
          uiScale={uiScale}
          onSetUiScale={setUiScale}
          onDecreaseUiScale={decreaseUiScale}
          onIncreaseUiScale={increaseUiScale}
          onResetUiScale={resetUiScale}
          canDecreaseUiScale={canDecreaseUiScale}
          canIncreaseUiScale={canIncreaseUiScale}
          updater={updater}
          onRequestInstall={requestInstallUpdate}
          version={version}
          onClose={() => setSettingsOpen(false)}
          onDataMutated={handleDataMutated}
          onApplicationDataReset={handleApplicationDataReset}
        />
      ) : null}
    </div>
  );
}
