/** Supported and imported-but-unsupported protocol identifiers. */
export type SessionProtocol = string;

export interface SavedSession {
  id: string;
  name: string;
  host: string;
  port: number;
  protocol: SessionProtocol;
  supported: boolean;
  isImported: boolean;
  username: string | null;
  hasCredential: boolean;
  terminalType: string;
  timeoutSeconds: number;
  folderId: string | null;
  emulation: string | null;
  encoding: string | null;
  description: string | null;
  scope: string;
  syncGroupId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface SessionFolder {
  id: string;
  name: string;
  parentId: string | null;
  scope: string;
  syncGroupId: string | null;
  createdAt?: string;
  updatedAt?: string;
}

export interface SessionDraft {
  name: string;
  host: string;
  port: number;
  folderId: string | null;
  protocol?: SessionProtocol;
  username?: string | null;
  /** New password sent once to the Rust backend; never persisted in the frontend. */
  password?: string;
  clearCredential?: boolean;
  terminalType?: string;
  timeoutSeconds?: number;
}

/** Temporary in-memory Telnet connection request; never written to SQLite. */
export interface TemporaryConnectionDraft {
  host: string;
  port: number;
  username?: string;
  password?: string;
  terminalType: string;
  timeoutSeconds: number;
}

export interface FolderDraft {
  name: string;
  parentId: string | null;
}

export interface FolderDeleteResult {
  deletedFolderId: string;
  movedFolderIds: string[];
  movedSessionIds: string[];
  newParentId: string | null;
}
