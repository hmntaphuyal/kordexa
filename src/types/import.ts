export interface ImportSummary {
  totalSessions: number;
  importableSessions: number;
  invalidSessions: number;
  supportedSessions: number;
  unsupportedSessions: number;
  folderCount: number;
  newFolderCount: number;
  existingFolderCount: number;
  conflictCount: number;
  unsupportedPropertyCount: number;
}

export interface ImportSessionPreview {
  name: string;
  folderPath: string;
  host: string;
  port: number;
  protocol: string;
  supported: boolean;
  status: 'ready' | 'conflict' | 'error' | string;
  message: string | null;
  conflictId: string | null;
}

export interface ImportConflict {
  id: string;
  name: string;
  importedCount: number;
  existingInDatabase: boolean;
  folders: string[];
  defaultAction: 'skip' | 'rename' | string;
}

export interface UnsupportedProperty {
  name: string;
  category: string;
  sessionsPresent: number;
  sessionsWithValue: number;
  handling: string;
  note: string;
}

export interface FeatureSummary {
  id: string;
  label: string;
  count: number;
  note: string;
}

export interface ImportPreview {
  sourceVersion: string;
  summary: ImportSummary;
  sessions: ImportSessionPreview[];
  conflicts: ImportConflict[];
  existingFolders: string[];
  unsupportedProperties: UnsupportedProperty[];
  features: FeatureSummary[];
  warnings: string[];
}

export interface ImportOptions {
  conflictResolutions: Record<string, string>;
}

export interface ImportSkippedItem {
  name: string;
  folderPath: string;
  reason: string;
}

export interface ImportReport {
  sourceVersion: string;
  importedSessions: number;
  skippedSessions: number;
  createdFolders: number;
  reusedFolders: number;
  importedByProtocol: Record<string, number>;
  supportedSessionsImported: number;
  unsupportedSessionsImported: number;
  conflictsResolved: number;
  skipped: ImportSkippedItem[];
  errors: string[];
  warnings: string[];
}
