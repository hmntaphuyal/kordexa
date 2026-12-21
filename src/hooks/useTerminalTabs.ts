import { useCallback, useState } from 'react';

import type { SavedSession, TemporaryConnectionDraft } from '../types/session';
import type { TerminalTab } from '../types/terminal';

interface TerminalTabsState {
  tabs: TerminalTab[];
  activeTabId: string | null;
}

export interface UseTerminalTabsResult {
  tabs: TerminalTab[];
  activeTabId: string | null;
  activeTab: TerminalTab | null;
  openSessionTab: (session: SavedSession) => void;
  openTemporaryTab: (draft: TemporaryConnectionDraft) => TerminalTab;
  updateTab: (tabId: string, updater: (tab: TerminalTab) => TerminalTab) => void;
  syncSessions: (sessions: SavedSession[]) => void;
  selectTab: (tabId: string) => void;
  closeTab: (tabId: string) => void;
  closeTabs: (tabIds: string[]) => void;
  reorderTab: (tabId: string, targetId: string) => void;
}

function createId(prefix: string): string {
  const uuid =
    typeof globalThis.crypto?.randomUUID === 'function'
      ? globalThis.crypto.randomUUID()
      : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
  return `${prefix}-${uuid}`;
}

function sessionTab(session: SavedSession): TerminalTab {
  return {
    id: session.id,
    title: session.name,
    kind: 'session',
    sessionId: session.id,
    host: session.host,
    port: session.port,
    protocol: session.protocol,
    supported: session.supported,
    encoding: session.encoding,
    status: 'disconnected',
    statusMessage: null,
    remoteAddress: null,
    connectionId: null,
  };
}

/**
 * Manages open saved-session and temporary tabs. Tab metadata follows session
 * edits and removes tabs for deleted saved sessions; temporary tabs are never
 * persisted and are identified by unique `temp-...` ids.
 */
export function useTerminalTabs(): UseTerminalTabsResult {
  const [state, setState] = useState<TerminalTabsState>({ tabs: [], activeTabId: null });

  const openSessionTab = useCallback((session: SavedSession) => {
    setState((current) => {
      const existing = current.tabs.find(
        (tab) => tab.kind === 'session' && tab.sessionId === session.id,
      );
      if (existing) {
        return current.activeTabId === existing.id
          ? current
          : { ...current, activeTabId: existing.id };
      }
      const created = sessionTab(session);
      return { tabs: [...current.tabs, created], activeTabId: created.id };
    });
  }, []);

  const openTemporaryTab = useCallback((draft: TemporaryConnectionDraft): TerminalTab => {
    const created: TerminalTab = {
      id: createId('temp'),
      title: `${draft.host}:${draft.port}`,
      kind: 'temporary',
      sessionId: null,
      host: draft.host,
      port: draft.port,
      protocol: 'telnet',
      supported: true,
      encoding: null,
      status: 'disconnected',
      statusMessage: null,
      remoteAddress: null,
      connectionId: null,
    };
    setState((current) => ({ tabs: [...current.tabs, created], activeTabId: created.id }));
    return created;
  }, []);

  const updateTab = useCallback(
    (tabId: string, updater: (tab: TerminalTab) => TerminalTab) => {
      setState((current) => {
        const index = current.tabs.findIndex((tab) => tab.id === tabId);
        if (index === -1) {
          return current;
        }
        const existing = current.tabs[index];
        if (!existing) {
          return current;
        }
        const updated = updater(existing);
        if (updated === existing) {
          return current;
        }
        const tabs = current.tabs.slice();
        tabs[index] = updated;
        return { ...current, tabs };
      });
    },
    [],
  );

  const syncSessions = useCallback((sessions: SavedSession[]) => {
    const byId = new Map(sessions.map((session) => [session.id, session]));
    setState((current) => {
      if (current.tabs.length === 0) {
        return current;
      }
      let changed = false;
      const nextTabs: TerminalTab[] = [];
      for (const tab of current.tabs) {
        if (tab.kind === 'temporary') {
          nextTabs.push(tab);
          continue;
        }
        const session = tab.sessionId ? byId.get(tab.sessionId) : undefined;
        if (!session) {
          changed = true;
          continue;
        }
        if (
          tab.title !== session.name ||
          tab.host !== session.host ||
          tab.port !== session.port ||
          tab.protocol !== session.protocol ||
          tab.supported !== session.supported ||
          tab.encoding !== session.encoding
        ) {
          changed = true;
          nextTabs.push({
            ...tab,
            title: session.name,
            host: session.host,
            port: session.port,
            protocol: session.protocol,
            supported: session.supported,
            encoding: session.encoding,
          });
        } else {
          nextTabs.push(tab);
        }
      }
      if (!changed) {
        return current;
      }
      let activeTabId = current.activeTabId;
      if (!activeTabId || !nextTabs.some((tab) => tab.id === activeTabId)) {
        activeTabId = nextTabs.length > 0 ? nextTabs[nextTabs.length - 1]?.id ?? null : null;
      }
      return { tabs: nextTabs, activeTabId };
    });
  }, []);

  const selectTab = useCallback((tabId: string) => {
    setState((current) =>
      current.tabs.some((tab) => tab.id === tabId) ? { ...current, activeTabId: tabId } : current,
    );
  }, []);

  const closeTabs = useCallback((tabIds: string[]) => {
    if (tabIds.length === 0) {
      return;
    }
    const closingIds = new Set(tabIds);
    setState((current) => {
      if (!current.tabs.some((tab) => closingIds.has(tab.id))) {
        return current;
      }
      const activeIndex = current.tabs.findIndex((tab) => tab.id === current.activeTabId);
      const tabs = current.tabs.filter((tab) => !closingIds.has(tab.id));
      let activeTabId = current.activeTabId;
      if (!activeTabId || closingIds.has(activeTabId)) {
        const after = current.tabs
          .slice(activeIndex + 1)
          .find((tab) => !closingIds.has(tab.id));
        let before: TerminalTab | undefined;
        for (let index = activeIndex - 1; index >= 0; index -= 1) {
          const candidate = current.tabs[index];
          if (candidate && !closingIds.has(candidate.id)) {
            before = candidate;
            break;
          }
        }
        activeTabId = (after ?? before ?? tabs[0])?.id ?? null;
      }
      return { tabs, activeTabId };
    });
  }, []);

  const closeTab = useCallback(
    (tabId: string) => {
      closeTabs([tabId]);
    },
    [closeTabs],
  );

  const reorderTab = useCallback((tabId: string, targetId: string) => {
    if (tabId === targetId) {
      return;
    }
    setState((current) => {
      const from = current.tabs.findIndex((tab) => tab.id === tabId);
      const to = current.tabs.findIndex((tab) => tab.id === targetId);
      if (from === -1 || to === -1) {
        return current;
      }
      const tabs = current.tabs.slice();
      const [moved] = tabs.splice(from, 1);
      if (!moved) {
        return current;
      }
      tabs.splice(to, 0, moved);
      return { ...current, tabs };
    });
  }, []);

  const activeTab = state.tabs.find((tab) => tab.id === state.activeTabId) ?? null;

  return {
    tabs: state.tabs,
    activeTabId: state.activeTabId,
    activeTab,
    openSessionTab,
    openTemporaryTab,
    updateTab,
    syncSessions,
    selectTab,
    closeTab,
    closeTabs,
    reorderTab,
  };
}
