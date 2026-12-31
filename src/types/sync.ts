export type ButtonIconColor =
  | 'green'
  | 'blue'
  | 'red'
  | 'yellow'
  | 'magenta'
  | 'cyan'
  | 'gray'
  | 'black';

export interface TacacsCredential {
  id: string;
  name: string;
  username: string;
  hasPassword: boolean;
  syncEnabled: boolean;
  description: string | null;
  functionType: string;
  iconColor: ButtonIconColor;
  buttonBar: string;
  disableTooltip: boolean;
  sortOrder: number;
  scope: string;
  syncGroupId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface TacacsCredentialInput {
  name: string;
  username?: string;
  /** Secret Send String (e.g. `enable\n<password>\n`). Stored ONLY in OS keyring. */
  password?: string;
  clearPassword?: boolean;
  syncEnabled: boolean;
  description?: string;
  functionType?: string;
  iconColor?: ButtonIconColor;
  buttonBar?: string;
  disableTooltip?: boolean;
  sortOrder?: number;
  scope?: string;
  syncGroupId?: string;
}

export interface TacacsImportPreviewEntry {
  name: string;
  buttonBar: string;
  iconColor: ButtonIconColor;
  hasSecret: boolean;
}

export interface TacacsImportPreview {
  entries: TacacsImportPreviewEntry[];
  warnings: string[];
  skipped: number;
}

export interface TacacsImportResult {
  imported: number;
  skipped: number;
  warnings: string[];
}

export interface SyncGroup {
  id: string;
  name: string;
  ownerMemberId: string;
  ownerDeviceId: string;
  localMemberId: string;
  localDeviceId: string;
  localRole: string;
  currentVersion: number;
  latestKnownVersion: number;
  paused: boolean;
  allowMemberPublish: boolean;
  hostingEnabled: boolean;
  retentionCount: number;
  keyFingerprint: string;
  keyVersion: number;
  memberCount: number;
  lastSyncedAt: string | null;
  lastPublishedAt: string | null;
  lastError: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface GroupInvitation {
  groupId: string;
  groupName: string;
  keyVersion: number;
  keyFingerprint: string;
  groupSecret: string;
}

export interface CreateGroupResult {
  group: SyncGroup;
  invitation: GroupInvitation;
}

export interface JoinGroupResult {
  group: SyncGroup;
  delivered: boolean;
  deliveryMessage: string;
  joinRequestCode: string;
}

export interface SyncPullResult {
  group: SyncGroup;
  synced: boolean;
  versionNumber: number;
  source: string | null;
  message: string;
}

export interface SyncReceiverInfo {
  listening: boolean;
  port: number | null;
  addresses: string[];
  endpoints: string[];
  message: string;
}

export interface SyncMember {
  id: string;
  groupId: string;
  displayName: string;
  deviceId: string;
  deviceName: string;
  role: string;
  permissions: string[];
  status: string;
  hostingEnabled: boolean;
  lastSeen: string | null;
  createdAt: string;
}

export interface SyncVersionSummary {
  versionId: string;
  groupId: string;
  versionNumber: number;
  parentVersionId: string | null;
  publisherMemberId: string;
  publisherDeviceId: string;
  summary: string;
  integrityHash: string;
  isRestore: boolean;
  restoredFromVersionId: string | null;
  createdAt: string;
}

export interface SyncAuditEvent {
  id: string;
  groupId: string;
  actorMemberId: string;
  actorDeviceId: string;
  eventType: string;
  affectedIds: string[];
  relatedVersionId: string | null;
  result: string;
  failureReason: string | null;
  createdAt: string;
}

export interface SyncPeerRecord {
  id: string;
  groupId: string;
  memberId: string | null;
  deviceId: string;
  address: string;
  port: number;
  latestVersion: number;
  status: string;
  lastSeen: string | null;
  lastServedAt: string | null;
  peersServed: number;
}

export interface ImportDiffPreview {
  groupId: string;
  versionNumber: number;
  versionId: string;
  summary: string;
  addedFolders: string[];
  updatedFolders: string[];
  addedSessions: string[];
  updatedSessions: string[];
  addedTacacs: string[];
  deletedRecordIds: string[];
  conflicts: Array<{
    recordId: string;
    recordType: string;
    recordName: string;
    localSummary: string;
    incomingSummary: string;
  }>;
}
