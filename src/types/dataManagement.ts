export interface DataManagementOverview {
  dataDirectory: string;
  databasePath: string;
  databaseSizeBytes: number;
  databaseWalSizeBytes: number;
  sessionCount: number;
  folderCount: number;
  tacacsCredentialCount: number;
  lastBackupAt: string | null;
  lastBackupPath: string | null;
  databaseStatus: 'healthy' | 'needsAttention' | string;
  databaseStatusDetail: string;
  schemaVersion: number;
  journalMode: string;
}

export interface BulkOperationResult {
  deletedSessions: number;
  deletedFolders: number;
  movedSessions: number;
  deletedCredentials: number;
  credentialCleanupFailed: number;
  deletedSessionIds: string[];
  warnings: string[];
}

export interface BackupResult {
  path: string;
  fileName: string;
  sizeBytes: number;
  createdAt: string;
  integrityVerified: boolean;
  warnings: string[];
}

export interface RestoreResult {
  restoredFrom: string;
  safetyBackupPath: string;
  sessionCount: number;
  folderCount: number;
  tacacsCredentialCount: number;
  schemaVersion: number;
  warnings: string[];
}

export interface CredentialCleanupReport {
  deleted: number;
  failed: number;
  complete: boolean;
  manualCleanupRequired: boolean;
  message: string | null;
}

export interface ResetResult {
  deletedSessions: number;
  deletedFolders: number;
  deletedTacacsCredentials: number;
  deletedSyncGroups: number;
  clearedSettings: number;
  removedBackupFiles: number;
  databaseReinitialized: boolean;
  webviewDataCleared: boolean;
  credentialCleanup: CredentialCleanupReport;
  warnings: string[];
}

export interface RestoreBackupInput {
  path: string;
  confirmed: boolean;
}

export interface ResetApplicationDataInput {
  confirmation: string;
  secondConfirmed: boolean;
}
