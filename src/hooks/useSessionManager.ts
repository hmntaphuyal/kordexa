import { useCallback, useEffect, useRef, useState } from 'react';

import {
  createFolder,
  createSession,
  deleteFolder,
  deleteSession,
  getErrorMessage,
  listFolders,
  listSessions,
  moveSession as moveSessionRequest,
  updateFolder,
  updateSession,
} from '../services/backend';
import type {
  FolderDeleteResult,
  FolderDraft,
  SavedSession,
  SessionDraft,
  SessionFolder,
} from '../types/session';

export interface UseSessionManagerResult {
  folders: SessionFolder[];
  sessions: SavedSession[];
  expandedFolderIds: ReadonlySet<string>;
  loading: boolean;
  error: string | null;
  clearError: () => void;
  reload: () => Promise<void>;
  toggleFolder: (folderId: string) => void;
  addFolder: (draft: FolderDraft) => Promise<SessionFolder>;
  updateFolder: (folderId: string, draft: FolderDraft) => Promise<SessionFolder>;
  deleteFolder: (folderId: string) => Promise<FolderDeleteResult>;
  addSession: (draft: SessionDraft) => Promise<SavedSession>;
  updateSession: (sessionId: string, draft: SessionDraft) => Promise<SavedSession>;
  deleteSession: (sessionId: string) => Promise<void>;
  duplicateSession: (sessionId: string) => Promise<SavedSession | null>;
  moveSession: (sessionId: string, folderId: string | null) => Promise<SavedSession>;
}

function uniqueCopyName(baseName: string, existing: SavedSession[]): string {
  const taken = new Set(existing.map((session) => session.name.toLocaleLowerCase()));
  let candidate = `${baseName} (copy)`;
  let index = 2;
  while (taken.has(candidate.toLocaleLowerCase())) {
    candidate = `${baseName} (copy ${index})`;
    index += 1;
  }
  return candidate;
}

/**
 * SQLite-backed session and folder manager. Mutations call typed Tauri
 * commands and update only the affected local records instead of reloading
 * the whole tree.
 */
export function useSessionManager(): UseSessionManagerResult {
  const [folders, setFolders] = useState<SessionFolder[]>([]);
  const [sessions, setSessions] = useState<SavedSession[]>([]);
  const [expandedFolderIds, setExpandedFolderIds] = useState<Set<string>>(() => new Set());
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const initialExpansionAppliedRef = useRef(false);

  const reload = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [nextFolders, nextSessions] = await Promise.all([listFolders(), listSessions()]);
      setFolders(nextFolders);
      setSessions(nextSessions);
      if (!initialExpansionAppliedRef.current) {
        initialExpansionAppliedRef.current = true;
        setExpandedFolderIds(
          new Set(
            nextFolders
              .filter((folder) => folder.parentId === null)
              .map((folder) => folder.id),
          ),
        );
      } else {
        const validIds = new Set(nextFolders.map((folder) => folder.id));
        setExpandedFolderIds(
          (previous) => new Set(Array.from(previous).filter((id) => validIds.has(id))),
        );
      }
      setError(null);
    } catch (loadError) {
      setError(getErrorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  const clearError = useCallback(() => setError(null), []);

  const toggleFolder = useCallback((folderId: string) => {
    setExpandedFolderIds((previous) => {
      const next = new Set(previous);
      if (next.has(folderId)) {
        next.delete(folderId);
      } else {
        next.add(folderId);
      }
      return next;
    });
  }, []);

  const fail = useCallback((operationError: unknown): never => {
    setError(getErrorMessage(operationError));
    throw operationError;
  }, []);

  const addFolder = useCallback(
    async (draft: FolderDraft): Promise<SessionFolder> => {
      try {
        const folder = await createFolder(draft);
        setFolders((previous) => [...previous, folder]);
        if (folder.parentId) {
          const parentId = folder.parentId;
          setExpandedFolderIds((previous) => new Set(previous).add(parentId));
        }
        setError(null);
        return folder;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  const updateFolderRecord = useCallback(
    async (folderId: string, draft: FolderDraft): Promise<SessionFolder> => {
      try {
        const folder = await updateFolder(folderId, draft);
        setFolders((previous) =>
          previous.map((item) => (item.id === folderId ? folder : item)),
        );
        if (folder.parentId) {
          const parentId = folder.parentId;
          setExpandedFolderIds((previous) => new Set(previous).add(parentId));
        }
        setError(null);
        return folder;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  const deleteFolderRecord = useCallback(
    async (folderId: string): Promise<FolderDeleteResult> => {
      try {
        const result = await deleteFolder(folderId);
        const movedFolders = new Set(result.movedFolderIds);
        const movedSessions = new Set(result.movedSessionIds);
        setFolders((previous) =>
          previous
            .filter((folder) => folder.id !== result.deletedFolderId)
            .map((folder) =>
              movedFolders.has(folder.id)
                ? { ...folder, parentId: result.newParentId }
                : folder,
            ),
        );
        setSessions((previous) =>
          previous.map((session) =>
            movedSessions.has(session.id)
              ? { ...session, folderId: result.newParentId }
              : session,
          ),
        );
        setExpandedFolderIds((previous) => {
          const next = new Set(previous);
          next.delete(result.deletedFolderId);
          if (result.newParentId) {
            next.add(result.newParentId);
          }
          return next;
        });
        setError(null);
        return result;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  const addSession = useCallback(
    async (draft: SessionDraft): Promise<SavedSession> => {
      try {
        const session = await createSession(draft);
        setSessions((previous) => [...previous, session]);
        if (session.folderId) {
          const folderId = session.folderId;
          setExpandedFolderIds((previous) => new Set(previous).add(folderId));
        }
        setError(null);
        return session;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  const updateSessionRecord = useCallback(
    async (sessionId: string, draft: SessionDraft): Promise<SavedSession> => {
      try {
        const session = await updateSession(sessionId, draft);
        setSessions((previous) =>
          previous.map((item) => (item.id === sessionId ? session : item)),
        );
        if (session.folderId) {
          const folderId = session.folderId;
          setExpandedFolderIds((previous) => new Set(previous).add(folderId));
        }
        setError(null);
        return session;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  const deleteSessionRecord = useCallback(
    async (sessionId: string): Promise<void> => {
      try {
        await deleteSession(sessionId);
        setSessions((previous) => previous.filter((session) => session.id !== sessionId));
        setError(null);
      } catch (operationError) {
        fail(operationError);
      }
    },
    [fail],
  );

  const duplicateSession = useCallback(
    async (sessionId: string): Promise<SavedSession | null> => {
      const source = sessions.find((session) => session.id === sessionId);
      if (!source) {
        return null;
      }
      try {
        const copy = await createSession({
          name: uniqueCopyName(source.name, sessions),
          host: source.host,
          port: source.port,
          folderId: source.folderId,
          username: source.username,
          protocol: source.protocol,
          terminalType: source.terminalType,
          timeoutSeconds: source.timeoutSeconds,
        });
        setSessions((previous) => [...previous, copy]);
        if (copy.folderId) {
          const folderId = copy.folderId;
          setExpandedFolderIds((previous) => new Set(previous).add(folderId));
        }
        setError(null);
        return copy;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail, sessions],
  );

  const moveSessionRecord = useCallback(
    async (sessionId: string, folderId: string | null): Promise<SavedSession> => {
      try {
        const session = await moveSessionRequest(sessionId, folderId);
        setSessions((previous) =>
          previous.map((item) => (item.id === sessionId ? session : item)),
        );
        if (session.folderId) {
          const destination = session.folderId;
          setExpandedFolderIds((previous) => new Set(previous).add(destination));
        }
        setError(null);
        return session;
      } catch (operationError) {
        return fail(operationError);
      }
    },
    [fail],
  );

  return {
    folders,
    sessions,
    expandedFolderIds,
    loading,
    error,
    clearError,
    reload,
    toggleFolder,
    addFolder,
    updateFolder: updateFolderRecord,
    deleteFolder: deleteFolderRecord,
    addSession,
    updateSession: updateSessionRecord,
    deleteSession: deleteSessionRecord,
    duplicateSession,
    moveSession: moveSessionRecord,
  };
}
