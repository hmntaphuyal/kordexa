import { useCallback, useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';

import {
  getErrorMessage,
  listFolders,
  listSessions,
  listTacacs,
  syncAddPeer,
  syncApplyImport,
  syncCreateGroup,
  syncDeleteGroup,
  syncExportPackage,
  syncGroupInvitation,
  syncImportJoinRequestCode,
  syncInvitationCode,
  syncJoinGroup,
  syncJoinGroupByCode,
  syncListAudit,
  syncListGroups,
  syncListMembers,
  syncListPeers,
  syncListVersions,
  syncPreviewImport,
  syncPublishVersion,
  syncPullLatest,
  syncReceiverInfo,
  syncRestoreVersion,
  syncRotateKey,
  syncSetHosting,
  syncSetPaused,
  syncSetSharedScope,
  syncUpdateMember,
} from '../../services/backend';
import type { SavedSession, SessionFolder } from '../../types/session';
import type {
  GroupInvitation,
  ImportDiffPreview,
  SyncAuditEvent,
  SyncGroup,
  SyncMember,
  SyncPeerRecord,
  SyncReceiverInfo,
  SyncVersionSummary,
  TacacsCredential,
} from '../../types/sync';
import { CopyIcon, InfoIcon, KeyIcon, RefreshIcon, TrashIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface SyncPanelProps {
  onReloadSessions: () => Promise<void> | void;
  onClose: () => void;
}

type SyncTab = 'overview' | 'members' | 'versions' | 'transfer' | 'share' | 'peers' | 'audit';

interface CopyValueButtonProps {
  label: string;
  value: string;
  copied: boolean;
  onCopy: (label: string, value: string) => void;
}

function CopyValueButton({ label, value, copied, onCopy }: CopyValueButtonProps) {
  return (
    <button
      type="button"
      className="button button--ghost button--sm"
      onClick={() => onCopy(label, value)}
      aria-label={`Copy ${label}`}
      title={`Copy ${label}`}
      style={{ padding: '2px 7px', fontSize: 11 }}
    >
      <CopyIcon size={12} />
      {copied ? 'Copied' : 'Copy'}
    </button>
  );
}

export function SyncPanel({ onReloadSessions, onClose }: SyncPanelProps) {
  const [groups, setGroups] = useState<SyncGroup[]>([]);
  const [activeGroupId, setActiveGroupId] = useState<string | null>(null);
  const [tab, setTab] = useState<SyncTab>('overview');
  const [members, setMembers] = useState<SyncMember[]>([]);
  const [versions, setVersions] = useState<SyncVersionSummary[]>([]);
  const [audit, setAudit] = useState<SyncAuditEvent[]>([]);
  const [peers, setPeers] = useState<SyncPeerRecord[]>([]);
  const [shareSessions, setShareSessions] = useState<SavedSession[]>([]);
  const [shareFolders, setShareFolders] = useState<SessionFolder[]>([]);
  const [shareTacacs, setShareTacacs] = useState<TacacsCredential[]>([]);
  const [pulling, setPulling] = useState(false);

  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [invitation, setInvitation] = useState<GroupInvitation | null>(null);
  const [invitationCode, setInvitationCode] = useState<string | null>(null);
  const [receiverInfo, setReceiverInfo] = useState<SyncReceiverInfo | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [joinRequestCode, setJoinRequestCode] = useState<string | null>(null);
  const [joinDeliveryMessage, setJoinDeliveryMessage] = useState<string | null>(null);
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  // Create group form
  const [newGroupName, setNewGroupName] = useState('');
  const [ownerName, setOwnerName] = useState('');
  const [deviceName, setDeviceName] = useState('');

  // Join group form (manual fields retained for compatibility)
  const [joinGroupId, setJoinGroupId] = useState('');
  const [joinGroupName, setJoinGroupName] = useState('');
  const [joinSecret, setJoinSecret] = useState('');
  const [joinName, setJoinName] = useState('');
  const [joinDevice, setJoinDevice] = useState('');
  const [joinOwnerAddress, setJoinOwnerAddress] = useState('');

  // One-code join form
  const [joinCode, setJoinCode] = useState('');
  const [joinCodeName, setJoinCodeName] = useState('');
  const [joinCodeDevice, setJoinCodeDevice] = useState('');

  // Owner-side join request import
  const [importJoinCode, setImportJoinCode] = useState('');

  // Publish / Transfer / Peer forms
  const [publishSummary, setPublishSummary] = useState('');
  const [exportJson, setExportJson] = useState('');
  const [importJson, setImportJson] = useState('');
  const [diffPreview, setDiffPreview] = useState<ImportDiffPreview | null>(null);
  const [peerAddr, setPeerAddr] = useState('');
  const [peerPort, setPeerPort] = useState('47120');

  const activeGroup = groups.find((g) => g.id === activeGroupId) ?? null;
  const localMember = activeGroup
    ? members.find((m) => m.id === activeGroup.localMemberId) ?? null
    : null;
  const canManageMembers = Boolean(
    activeGroup &&
      (activeGroup.localRole === 'owner' ||
        localMember?.permissions.includes('manage_members')),
  );
  const canEditShared = Boolean(
    activeGroup &&
      (activeGroup.localRole === 'owner' ||
        activeGroup.localRole === 'admin' ||
        activeGroup.localRole === 'editor' ||
        localMember?.permissions.includes('edit_shared')),
  );
  const localMemberPending = localMember?.status === 'pending';

  const copyValue = useCallback(async (label: string, value: string) => {
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error('Clipboard access is unavailable in this webview.');
      }
      await navigator.clipboard.writeText(value);
      setError(null);
      setCopiedField(label);
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      copyTimerRef.current = window.setTimeout(() => {
        copyTimerRef.current = null;
        setCopiedField(null);
      }, 1800);
    } catch (err) {
      setError(`Unable to copy ${label}: ${getErrorMessage(err)}`);
    }
  }, []);

  useEffect(
    () => () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    },
    [],
  );

  const loadGroups = useCallback(async () => {
    try {
      const list = await syncListGroups();
      setGroups(list);
      setActiveGroupId((current) => {
        if (list.length === 0) {
          return null;
        }
        if (current && list.some((group) => group.id === current)) {
          return current;
        }
        return list[0]?.id ?? null;
      });
      return list;
    } catch (err) {
      setError(getErrorMessage(err));
      return [];
    }
  }, []);

  const loadReceiverInfo = useCallback(async () => {
    try {
      setReceiverInfo(await syncReceiverInfo());
    } catch (err) {
      setError(getErrorMessage(err));
    }
  }, []);

  const loadGroupDetails = useCallback(async (groupId: string) => {
    try {
      const [m, v, a, p] = await Promise.all([
        syncListMembers(groupId),
        syncListVersions(groupId),
        syncListAudit(groupId),
        syncListPeers(groupId),
      ]);
      setMembers(m);
      setVersions(v);
      setAudit(a);
      setPeers(p);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  }, []);

  const loadShareableData = useCallback(async () => {
    try {
      const [sessions, folders, tacacs] = await Promise.all([
        listSessions(),
        listFolders(),
        listTacacs(),
      ]);
      setShareSessions(sessions);
      setShareFolders(folders);
      setShareTacacs(tacacs);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  }, []);

  useEffect(() => {
    void loadGroups();
    void loadReceiverInfo();
  }, [loadGroups, loadReceiverInfo]);

  useEffect(() => {
    if (activeGroupId) {
      void loadGroupDetails(activeGroupId);
    }
  }, [activeGroupId, loadGroupDetails]);

  useEffect(() => {
    if (activeGroupId && tab === 'share') {
      void loadShareableData();
    }
  }, [activeGroupId, tab, loadShareableData]);

  // Poll while viewing members/overview so pending invitations delivered by
  // another device appear without the Owner needing to relaunch the app.
  useEffect(() => {
    if (!activeGroupId || (tab !== 'members' && tab !== 'overview')) {
      return;
    }
    const timer = window.setInterval(() => {
      void loadGroupDetails(activeGroupId);
      void loadGroups();
    }, 5000);
    return () => window.clearInterval(timer);
  }, [activeGroupId, tab, loadGroupDetails, loadGroups]);

  const handleRefresh = async () => {
    setError(null);
    setRefreshing(true);
    try {
      const list = await loadGroups();
      const targetId =
        activeGroupId && list.some((group) => group.id === activeGroupId)
          ? activeGroupId
          : list[0]?.id ?? null;
      if (targetId) {
        await loadGroupDetails(targetId);
        if (tab === 'share') {
          await loadShareableData();
        }
      }
      await loadReceiverInfo();
      setNotice('Refreshed groups, members, pending requests, versions, peers, and receiver status.');
    } finally {
      setRefreshing(false);
    }
  };

  const showInvitationForGroup = useCallback(async (groupId: string) => {
    const [inv, code] = await Promise.all([
      syncGroupInvitation(groupId),
      syncInvitationCode(groupId),
    ]);
    setInvitation(inv);
    setInvitationCode(code);
  }, []);

  const handleCreateGroup = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      const res = await syncCreateGroup({
        name: newGroupName.trim(),
        ownerName: ownerName.trim(),
        deviceName: deviceName.trim(),
      });
      setInvitation(res.invitation);
      setNewGroupName('');
      setOwnerName('');
      setDeviceName('');
      setActiveGroupId(res.group.id);
      setNotice(`Created Sync Group “${res.group.name}”. Save the invitation securely.`);
      await loadGroups();
      await loadGroupDetails(res.group.id);
      try {
        setInvitationCode(await syncInvitationCode(res.group.id));
      } catch {
        setInvitationCode(null);
      }
      await loadReceiverInfo();
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleJoinGroup = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      const result = await syncJoinGroup({
        groupId: joinGroupId.trim(),
        groupName: joinGroupName.trim(),
        groupSecret: joinSecret.trim(),
        displayName: joinName.trim(),
        deviceName: joinDevice.trim(),
        ownerAddress: joinOwnerAddress.trim() || undefined,
      });
      setJoinGroupId('');
      setJoinGroupName('');
      setJoinSecret('');
      setJoinName('');
      setJoinDevice('');
      setJoinOwnerAddress('');
      setActiveGroupId(result.group.id);
      setJoinRequestCode(result.joinRequestCode);
      setJoinDeliveryMessage(result.deliveryMessage);
      setNotice(
        result.delivered
          ? `Joined “${result.group.name}” (pending approval). Join request delivered to the Owner PC.`
          : `Joined “${result.group.name}” (pending approval). ${result.deliveryMessage}`,
      );
      await loadGroups();
      await loadGroupDetails(result.group.id);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleJoinByCode = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      const result = await syncJoinGroupByCode({
        code: joinCode.trim(),
        displayName: joinCodeName.trim(),
        deviceName: joinCodeDevice.trim(),
      });
      setJoinCode('');
      setJoinCodeName('');
      setJoinCodeDevice('');
      setActiveGroupId(result.group.id);
      setJoinRequestCode(result.joinRequestCode);
      setJoinDeliveryMessage(result.deliveryMessage);
      setNotice(
        result.delivered
          ? `Joined “${result.group.name}” (pending approval). Join request delivered to the Owner PC.`
          : `Joined “${result.group.name}” (pending approval). ${result.deliveryMessage}`,
      );
      await loadGroups();
      await loadGroupDetails(result.group.id);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleImportJoinRequestCode = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      const member = await syncImportJoinRequestCode(importJoinCode.trim());
      setImportJoinCode('');
      setTab('members');
      setActiveGroupId(member.groupId);
      setNotice(
        `Received join request from “${member.displayName}” (${member.deviceName}) — status: ${member.status}. Approve it below when ready.`,
      );
      await loadGroups();
      await loadGroupDetails(member.groupId);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handlePublish = async () => {
    if (!activeGroup) return;
    setError(null);
    setNotice(null);
    try {
      await syncPublishVersion(activeGroup.id, publishSummary);
      setPublishSummary('');
      setNotice(`Published official version V${activeGroup.currentVersion + 1}.`);
      await loadGroups();
      await loadGroupDetails(activeGroup.id);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleExport = async (incremental: boolean) => {
    if (!activeGroup) return;
    setError(null);
    setNotice(null);
    try {
      const json = await syncExportPackage(activeGroup.id, undefined, incremental);
      setExportJson(json);
      setNotice(
        `Exported ${incremental ? 'incremental' : 'full'} signed package (no plaintext passwords, sync=false TACACS excluded).`,
      );
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handlePreviewImport = async () => {
    if (!activeGroup) return;
    setError(null);
    setNotice(null);
    try {
      const preview = await syncPreviewImport(activeGroup.id, importJson);
      setDiffPreview(preview);
      setNotice(`Verified package V${preview.versionNumber}. Review changes below before applying.`);
    } catch (err) {
      setDiffPreview(null);
      setError(getErrorMessage(err));
    }
  };

  const handleApplyImport = async () => {
    if (!activeGroup || !diffPreview) return;
    setError(null);
    setNotice(null);
    try {
      await syncApplyImport(activeGroup.id, importJson);
      setDiffPreview(null);
      setImportJson('');
      setNotice('Applied verified configuration package transactionally.');
      await loadGroups();
      await loadGroupDetails(activeGroup.id);
      await onReloadSessions();
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handlePullLatest = async () => {
    if (!activeGroup) return;
    setError(null);
    setNotice(null);
    setPulling(true);
    try {
      const result = await syncPullLatest(activeGroup.id);
      setNotice(result.message);
      await loadGroups();
      await loadGroupDetails(activeGroup.id);
      if (tab === 'share') {
        await loadShareableData();
      }
      if (result.synced) {
        await onReloadSessions();
      }
    } catch (err) {
      setError(getErrorMessage(err));
    } finally {
      setPulling(false);
    }
  };

  const handleToggleShared = async (
    recordType: 'session' | 'folder' | 'tacacs_credential',
    recordId: string,
    shared: boolean,
  ) => {
    if (!activeGroup) return;
    setError(null);
    setNotice(null);
    try {
      await syncSetSharedScope(activeGroup.id, recordType, recordId, shared);
      await loadShareableData();
      setNotice(
        shared
          ? 'Record marked as shared. Publish a new version to distribute it to other devices.'
          : 'Record converted back to personal and excluded from future published versions.',
      );
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleAddPeer = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeGroup) return;
    setError(null);
    try {
      await syncAddPeer(activeGroup.id, peerAddr.trim(), Number.parseInt(peerPort, 10) || 47120);
      setPeerAddr('');
      await loadGroupDetails(activeGroup.id);
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  return (
    <Modal
      title="Global Configuration Sync"
      size="lg"
      onClose={onClose}
      footer={
        <button type="button" className="button button--ghost" onClick={onClose}>
          Close
        </button>
      }
    >
      <div className="form-grid">
        <p className="form-note">
          <InfoIcon size={16} />
          <span>
            Serverless-first peer-to-peer sync with manual publishing by default. Personal sessions
            are never overwritten or deleted. No plaintext passwords are ever exported.
          </span>
        </p>

        {error ? (
          <p className="form-error" role="alert">
            <WarningIcon size={15} /> {error}
          </p>
        ) : null}
        {notice ? (
          <p className="form-note" role="status">
            <InfoIcon size={15} /> {notice}
          </p>
        ) : null}

        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            gap: 8,
            flexWrap: 'wrap',
          }}
        >
          <span style={{ fontSize: 11.5, opacity: 0.78 }}>
            {receiverInfo?.listening
              ? `Join request receiver active: ${receiverInfo.endpoints.join(', ')}`
              : receiverInfo?.message ?? 'Checking join request receiver status…'}
          </span>
          <button
            type="button"
            className="button button--ghost button--sm"
            onClick={() => void handleRefresh()}
            disabled={refreshing}
            aria-label="Refresh sync groups and pending invitations"
            title="Refresh groups, members, pending invitations, versions, peers, and receiver status"
          >
            <RefreshIcon size={15} /> {refreshing ? 'Refreshing…' : 'Refresh'}
          </button>
        </div>

        {joinRequestCode ? (
          <div
            style={{
              padding: 10,
              borderRadius: 4,
              border: '1px solid var(--color-border-strong)',
              background: 'var(--color-bg-surface)',
              fontSize: 12,
            }}
          >
            <strong>Join Request Status:</strong>{' '}
            {joinDeliveryMessage ?? 'Join request created (pending approval).'}
            <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap', marginTop: 6 }}>
              <span style={{ wordBreak: 'break-all' }}>
                Backup Join Request Code (share with the Owner if automatic delivery could not reach their PC):{' '}
                <code>{joinRequestCode}</code>
              </span>
              <CopyValueButton
                label="Join Request Code"
                value={joinRequestCode}
                copied={copiedField === 'Join Request Code'}
                onCopy={(label, value) => void copyValue(label, value)}
              />
            </div>
            <button
              type="button"
              className="button button--ghost button--sm"
              style={{ marginTop: 6 }}
              onClick={() => {
                setJoinRequestCode(null);
                setJoinDeliveryMessage(null);
              }}
            >
              Dismiss join request code
            </button>
          </div>
        ) : null}

        {invitation ? (
          <div
            style={{
              padding: 10,
              borderRadius: 4,
              border: '1px solid var(--color-border-strong)',
              background: 'var(--color-bg-surface)',
              fontSize: 12,
            }}
          >
            <strong>Shareable Invitation (share securely out-of-band):</strong>
            {invitationCode ? (
              <div
                style={{
                  marginTop: 6,
                  padding: 8,
                  borderRadius: 4,
                  border: '1px solid var(--color-border-subtle)',
                }}
              >
                <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                  <strong>One-Code Invitation:</strong>
                  <CopyValueButton
                    label="One-Code Invitation"
                    value={invitationCode}
                    copied={copiedField === 'One-Code Invitation'}
                    onCopy={(label, value) => void copyValue(label, value)}
                  />
                </div>
                <code style={{ display: 'block', wordBreak: 'break-all', fontSize: 11 }}>
                  {invitationCode}
                </code>
                <div style={{ fontSize: 11, opacity: 0.78, marginTop: 4 }}>
                  Paste this single code under “Connect with Invitation Code” to fill Group ID, name,
                  secret, key version, fingerprint, and Owner address automatically. It contains the
                  group secret, so share it only through a secure channel.
                </div>
              </div>
            ) : null}
            <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
              <span>Group Name: <code>{invitation.groupName}</code></span>
              <CopyValueButton
                label="Group Name"
                value={invitation.groupName}
                copied={copiedField === 'Group Name'}
                onCopy={(label, value) => void copyValue(label, value)}
              />
            </div>
            <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
              <span>Group ID: <code>{invitation.groupId}</code></span>
              <CopyValueButton
                label="Group ID"
                value={invitation.groupId}
                copied={copiedField === 'Group ID'}
                onCopy={(label, value) => void copyValue(label, value)}
              />
            </div>
            <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
              <span>Key Fingerprint: <code>{invitation.keyFingerprint}</code></span>
              <CopyValueButton
                label="Key Fingerprint"
                value={invitation.keyFingerprint}
                copied={copiedField === 'Key Fingerprint'}
                onCopy={(label, value) => void copyValue(label, value)}
              />
            </div>
            <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
              <span>Group Secret: <code>{invitation.groupSecret}</code></span>
              <CopyValueButton
                label="Group Secret"
                value={invitation.groupSecret}
                copied={copiedField === 'Group Secret'}
                onCopy={(label, value) => void copyValue(label, value)}
              />
            </div>
            <button
              type="button"
              className="button button--ghost button--sm"
              style={{ marginTop: 6 }}
              onClick={() => {
                setInvitation(null);
                setInvitationCode(null);
              }}
            >
              Dismiss secret
            </button>
          </div>
        ) : null}

        {groups.length === 0 ? (
          <div style={{ display: 'grid', gap: 16 }}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 16 }}>
              <form className="form-grid" onSubmit={(e) => void handleCreateGroup(e)}>
                <h3 style={{ margin: 0, fontSize: 13 }}>Create Sync Group (Owner)</h3>
                <input
                  className="text-input"
                  placeholder="Organization / Group name"
                  value={newGroupName}
                  onChange={(e) => setNewGroupName(e.target.value)}
                  required
                />
                <input
                  className="text-input"
                  placeholder="Your name (Owner)"
                  value={ownerName}
                  onChange={(e) => setOwnerName(e.target.value)}
                  required
                />
                <input
                  className="text-input"
                  placeholder="Device name (e.g. NOC-Desktop-1)"
                  value={deviceName}
                  onChange={(e) => setDeviceName(e.target.value)}
                  required
                />
                <button type="submit" className="button button--primary button--sm">
                  Create group
                </button>
              </form>

              <form className="form-grid" onSubmit={(e) => void handleJoinByCode(e)}>
                <h3 style={{ margin: 0, fontSize: 13 }}>Connect with Invitation Code</h3>
                <textarea
                  className="text-input"
                  rows={3}
                  placeholder="Paste one-code invitation from Owner (KDX-SYNC-1.…)"
                  value={joinCode}
                  onChange={(e) => setJoinCode(e.target.value)}
                  required
                />
                <div className="form-row">
                  <input
                    className="text-input"
                    placeholder="Your name"
                    value={joinCodeName}
                    onChange={(e) => setJoinCodeName(e.target.value)}
                    required
                  />
                  <input
                    className="text-input"
                    placeholder="Device name"
                    value={joinCodeDevice}
                    onChange={(e) => setJoinCodeDevice(e.target.value)}
                    required
                  />
                </div>
                <button type="submit" className="button button--primary button--sm">
                  Join with code
                </button>
              </form>
            </div>

            <form className="form-grid" onSubmit={(e) => void handleJoinGroup(e)}>
              <h3 style={{ margin: 0, fontSize: 13 }}>Connect to Existing Group (Manual Fields)</h3>
              <div className="form-row">
                <input
                  className="text-input form-field--grow"
                  placeholder="Group ID"
                  value={joinGroupId}
                  onChange={(e) => setJoinGroupId(e.target.value)}
                  required
                />
                <input
                  className="text-input form-field--grow"
                  placeholder="Group name"
                  value={joinGroupName}
                  onChange={(e) => setJoinGroupName(e.target.value)}
                  required
                />
              </div>
              <input
                className="text-input"
                type="password"
                placeholder="Group secret from Owner"
                value={joinSecret}
                onChange={(e) => setJoinSecret(e.target.value)}
                required
              />
              <input
                className="text-input"
                placeholder="Owner PC address (host:port, optional — used for delivery and Sync Now)"
                value={joinOwnerAddress}
                onChange={(e) => setJoinOwnerAddress(e.target.value)}
              />
              <div className="form-row">
                <input
                  className="text-input"
                  placeholder="Your name"
                  value={joinName}
                  onChange={(e) => setJoinName(e.target.value)}
                  required
                />
                <input
                  className="text-input"
                  placeholder="Device name"
                  value={joinDevice}
                  onChange={(e) => setJoinDevice(e.target.value)}
                  required
                />
              </div>
              <button type="submit" className="button button--ghost button--sm">
                Submit join request
              </button>
            </form>
          </div>
        ) : activeGroup ? (
          <>
            {receiverInfo ? (
              <p className="form-note">
                <InfoIcon size={15} />
                <span>
                  {receiverInfo.listening
                    ? `Owner PC is listening for signed join requests at ${receiverInfo.endpoints.join(', ')}. Invitation codes include this address. If a firewalled device cannot reach it, ask them to send their Join Request Code and paste it under Members.`
                    : `${receiverInfo.message} Invited devices can still share their Join Request Code for manual import under Members.`}
                </span>
              </p>
            ) : null}
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', borderBottom: '1px solid var(--color-border-subtle)', paddingBottom: 8 }}>
              {(['overview', 'members', 'versions', 'transfer', 'share', 'peers', 'audit'] as SyncTab[]).map((t) => (
                <button
                  key={t}
                  type="button"
                  className={`button button--sm ${tab === t ? 'button--primary' : 'button--ghost'}`}
                  onClick={() => setTab(t)}
                >
                  {t === 'transfer' ? 'Import / Export' : t === 'share' ? 'Shared Data' : t.charAt(0).toUpperCase() + t.slice(1)}
                </button>
              ))}
            </div>

            {tab === 'overview' ? (
              <div className="form-grid" style={{ fontSize: 12.5 }}>
                <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                  <strong>Group:</strong> {activeGroup.name}
                  <CopyValueButton
                    label="Group Name"
                    value={activeGroup.name}
                    copied={copiedField === 'Group Name'}
                    onCopy={(label, value) => void copyValue(label, value)}
                  />
                </div>
                <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                  <strong>Group ID:</strong> <code>{activeGroup.id}</code>
                  <CopyValueButton
                    label="Group ID"
                    value={activeGroup.id}
                    copied={copiedField === 'Group ID'}
                    onCopy={(label, value) => void copyValue(label, value)}
                  />
                </div>
                <div><strong>Role:</strong> {activeGroup.localRole}</div>
                <div><strong>Version:</strong> Local V{activeGroup.currentVersion} / Latest V{activeGroup.latestKnownVersion}</div>
                <div><strong>Status:</strong> {activeGroup.paused ? 'Synchronization paused' : activeGroup.currentVersion === activeGroup.latestKnownVersion ? 'Up to date' : 'Update available'}</div>
                <div style={{ display: 'flex', gap: 6, alignItems: 'center', flexWrap: 'wrap' }}>
                  <strong>Key Fingerprint:</strong> <code>{activeGroup.keyFingerprint}</code> (v{activeGroup.keyVersion})
                  <CopyValueButton
                    label="Key Fingerprint"
                    value={activeGroup.keyFingerprint}
                    copied={copiedField === 'Key Fingerprint'}
                    onCopy={(label, value) => void copyValue(label, value)}
                  />
                </div>
                <div><strong>Active Members:</strong> {activeGroup.memberCount}</div>
                <div><strong>Temporary Hosting:</strong> {activeGroup.hostingEnabled ? 'Enabled' : 'Disabled'}</div>

                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 8 }}>
                  <button
                    type="button"
                    className="button button--primary button--sm"
                    onClick={() => void handlePullLatest()}
                    disabled={pulling}
                    title="Download and apply the latest verified published version from configured peers"
                  >
                    <RefreshIcon size={15} /> {pulling ? 'Syncing…' : 'Sync Now (Download Latest)'}
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() =>
                      void syncSetHosting(activeGroup.id, !activeGroup.hostingEnabled).then(loadGroups)
                    }
                  >
                    {activeGroup.hostingEnabled ? 'Disable Hosting' : 'Enable Hosting'}
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() =>
                      void syncSetPaused(activeGroup.id, !activeGroup.paused).then(loadGroups).catch((e) => setError(getErrorMessage(e)))
                    }
                  >
                    {activeGroup.paused ? 'Resume Sync' : 'Pause Sync'}
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() => {
                      setError(null);
                      void showInvitationForGroup(activeGroup.id).catch((e) =>
                        setError(getErrorMessage(e)),
                      );
                    }}
                  >
                    <KeyIcon size={15} /> Show Invitation / Copy Secret
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() => {
                      setError(null);
                      void syncRotateKey(activeGroup.id)
                        .then(async (inv) => {
                          setInvitation(inv);
                          try {
                            setInvitationCode(await syncInvitationCode(activeGroup.id));
                          } catch {
                            setInvitationCode(null);
                          }
                          await loadGroups();
                        })
                        .catch((e) => setError(getErrorMessage(e)));
                    }}
                  >
                    <RefreshIcon size={15} /> Rotate Key
                  </button>
                  <button
                    type="button"
                    className="button button--danger button--sm"
                    onClick={() => {
                      const removedName = activeGroup.name;
                      void syncDeleteGroup(activeGroup.id)
                        .then(async () => {
                          setInvitation(null);
                          setNotice(`Removed “${removedName}” from this device.`);
                          await loadGroups();
                        })
                        .catch((e) => setError(getErrorMessage(e)));
                    }}
                  >
                    <TrashIcon size={15} /> Delete / Leave Group
                  </button>
                </div>
              </div>
            ) : null}

            {tab === 'members' ? (
              <div className="form-grid">
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                  <h3 style={{ margin: 0, fontSize: 13 }}>
                    Members · {members.filter((m) => m.status === 'pending').length} pending invitation(s)
                  </h3>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() => void handleRefresh()}
                    disabled={refreshing}
                    aria-label="Refresh pending invitations"
                    title="Refresh pending invitations and members"
                  >
                    <RefreshIcon size={14} /> {refreshing ? 'Refreshing…' : 'Refresh pending'}
                  </button>
                </div>
                {canManageMembers ? (
                  <form
                    className="form-grid"
                    style={{
                      padding: 8,
                      border: '1px solid var(--color-border-subtle)',
                      borderRadius: 4,
                    }}
                    onSubmit={(e) => void handleImportJoinRequestCode(e)}
                  >
                    <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                      <input
                        className="text-input form-field--grow"
                        placeholder="Paste Join Request Code from invited device (KDX-JOIN-1.…)"
                        value={importJoinCode}
                        onChange={(e) => setImportJoinCode(e.target.value)}
                        required
                      />
                      <button
                        type="submit"
                        className="button button--primary button--sm"
                        disabled={!importJoinCode.trim()}
                      >
                        Add Join Request Code
                      </button>
                    </div>
                    <div style={{ fontSize: 11, opacity: 0.78 }}>
                      Use this if automatic LAN delivery was blocked or the invited device showed a Join
                      Request Code. The pending device will appear below for approval.
                    </div>
                  </form>
                ) : (
                  <p className="form-note">
                    <InfoIcon size={15} />
                    <span>
                      Only the group Owner (or a member explicitly delegated Manage Members
                      permission) can approve, reject or revoke devices.
                    </span>
                  </p>
                )}
                {localMemberPending ? (
                  <p className="form-note">
                    <InfoIcon size={15} />
                    <span>
                      This device is pending Owner approval. After the Owner approves it, click
                      Overview → Sync Now to confirm approval and download the latest published
                      shared data.
                    </span>
                  </p>
                ) : null}
                <div style={{ maxHeight: 300, overflowY: 'auto', display: 'grid', gap: 6 }}>
                  {members.length === 0 ? (
                    <div style={{ fontSize: 11.5, opacity: 0.78, padding: 8 }}>
                      No members or pending invitations yet. Click Refresh after an invited device
                      sends its request.
                    </div>
                  ) : null}
                  {members.map((m) => (
                    <div key={m.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4, fontSize: 11.5 }}>
                      <div>
                        <strong>{m.displayName}</strong> ({m.deviceName}) — {m.role} · <em>{m.status}</em>
                      </div>
                      <div style={{ display: 'flex', gap: 6 }}>
                        {canManageMembers && m.status === 'pending' ? (
                          <button type="button" className="button button--primary button--sm" onClick={() => void syncUpdateMember(activeGroup.id, m.id, 'active').then(() => loadGroupDetails(activeGroup.id)).catch((e) => setError(getErrorMessage(e)))}>
                            Approve
                          </button>
                        ) : null}
                        {canManageMembers && m.status === 'pending' ? (
                          <button type="button" className="button button--ghost button--sm" onClick={() => void syncUpdateMember(activeGroup.id, m.id, 'revoked').then(() => loadGroupDetails(activeGroup.id)).catch((e) => setError(getErrorMessage(e)))}>
                            Reject
                          </button>
                        ) : null}
                        {canManageMembers && m.role !== 'owner' && m.status === 'active' ? (
                          <button type="button" className="button button--ghost button--sm" onClick={() => void syncUpdateMember(activeGroup.id, m.id, 'revoked').then(() => loadGroupDetails(activeGroup.id)).catch((e) => setError(getErrorMessage(e)))}>
                            Revoke
                          </button>
                        ) : null}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ) : null}

            {tab === 'versions' ? (
              <div className="form-grid">
                <div className="form-row">
                  <input
                    className="text-input form-field--grow"
                    placeholder="Version summary (e.g. Updated core routers)"
                    value={publishSummary}
                    onChange={(e) => setPublishSummary(e.target.value)}
                  />
                  <button type="button" className="button button--primary button--sm" onClick={() => void handlePublish()}>
                    Publish / Sync Now
                  </button>
                </div>
                <div style={{ maxHeight: 260, overflowY: 'auto', display: 'grid', gap: 6 }}>
                  {versions.map((v) => (
                    <div key={v.versionId} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4, fontSize: 11.5 }}>
                      <div>
                        <strong>V{v.versionNumber}</strong> — {v.summary}
                        <div style={{ opacity: 0.72 }}>Hash: {v.integrityHash.slice(0, 12)}… · {v.createdAt}</div>
                      </div>
                      <button
                        type="button"
                        className="button button--ghost button--sm"
                        onClick={() => void syncRestoreVersion(activeGroup.id, v.versionNumber).then(() => Promise.all([loadGroups(), loadGroupDetails(activeGroup.id)])).catch((e) => setError(getErrorMessage(e)))}
                      >
                        Restore as new
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            ) : null}

            {tab === 'transfer' ? (
              <div className="form-grid">
                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  <button
                    type="button"
                    className="button button--primary button--sm"
                    onClick={() => void handlePullLatest()}
                    disabled={pulling}
                  >
                    <RefreshIcon size={14} /> {pulling ? 'Syncing…' : 'Sync Now (Download Latest)'}
                  </button>
                  <button type="button" className="button button--ghost button--sm" onClick={() => void handleExport(false)}>
                    Export Full Package
                  </button>
                  <button type="button" className="button button--ghost button--sm" onClick={() => void handleExport(true)}>
                    Export Incremental
                  </button>
                </div>
                {exportJson ? (
                  <textarea className="text-input" rows={4} readOnly value={exportJson} />
                ) : null}
                <textarea
                  className="text-input"
                  rows={4}
                  placeholder="Paste signed portable configuration package JSON to validate & import…"
                  value={importJson}
                  onChange={(e) => setImportJson(e.target.value)}
                />
                <div style={{ display: 'flex', gap: 8 }}>
                  <button type="button" className="button button--ghost button--sm" disabled={!importJson.trim()} onClick={() => void handlePreviewImport()}>
                    Validate &amp; Preview
                  </button>
                  <button type="button" className="button button--primary button--sm" disabled={!diffPreview} onClick={() => void handleApplyImport()}>
                    Apply Verified Package
                  </button>
                </div>
                {diffPreview ? (
                  <div style={{ fontSize: 11.5, padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4 }}>
                    <strong>Preview V{diffPreview.versionNumber}:</strong> +{diffPreview.addedSessions.length} sessions, +{diffPreview.addedFolders.length} folders, +{diffPreview.addedTacacs.length} TACACS, {diffPreview.deletedRecordIds.length} tombstones, {diffPreview.conflicts.length} conflicts
                  </div>
                ) : null}
              </div>
            ) : null}

            {tab === 'share' ? (
              <div className="form-grid" style={{ fontSize: 12 }}>
                <p className="form-note">
                  <InfoIcon size={15} />
                  <span>
                    Mark local sessions, folders and TACACS entries as shared with this group, then
                    publish a version on the device that owns them. Other devices click Overview →
                    Sync Now (Download Latest) to apply the published version. Personal records are
                    never modified or deleted by sync.
                  </span>
                </p>
                {!canEditShared ? (
                  <p className="form-note">
                    <WarningIcon size={15} />
                    <span>
                      Your role ({activeGroup.localRole}) cannot change shared configuration. Ask
                      the Owner for Editor/Admin access if you need to share records.
                    </span>
                  </p>
                ) : null}
                <h3 style={{ margin: 0, fontSize: 13 }}>Sessions ({shareSessions.length})</h3>
                <div style={{ maxHeight: 180, overflowY: 'auto', display: 'grid', gap: 4 }}>
                  {shareSessions.length === 0 ? (
                    <div style={{ opacity: 0.75 }}>No saved sessions on this device.</div>
                  ) : null}
                  {shareSessions.map((session) => {
                    const sharedWithGroup =
                      session.scope === 'shared' &&
                      (session.syncGroupId === activeGroup.id || session.syncGroupId === null);
                    const sharedElsewhere =
                      session.scope === 'shared' && !sharedWithGroup;
                    return (
                      <label
                        key={session.id}
                        style={{ display: 'flex', gap: 8, alignItems: 'center', padding: '4px 6px', border: '1px solid var(--color-border-subtle)', borderRadius: 4 }}
                      >
                        <input
                          type="checkbox"
                          checked={sharedWithGroup}
                          disabled={!canEditShared || sharedElsewhere}
                          onChange={(e) =>
                            void handleToggleShared('session', session.id, e.target.checked)
                          }
                        />
                        <span>
                          <strong>{session.name}</strong> — {session.host}:{session.port}
                          {sharedElsewhere ? ' (shared with another group)' : ''}
                        </span>
                      </label>
                    );
                  })}
                </div>
                <h3 style={{ margin: 0, fontSize: 13 }}>Folders ({shareFolders.length})</h3>
                <div style={{ maxHeight: 150, overflowY: 'auto', display: 'grid', gap: 4 }}>
                  {shareFolders.length === 0 ? (
                    <div style={{ opacity: 0.75 }}>No saved folders on this device.</div>
                  ) : null}
                  {shareFolders.map((folder) => {
                    const sharedWithGroup =
                      folder.scope === 'shared' &&
                      (folder.syncGroupId === activeGroup.id || folder.syncGroupId === null);
                    const sharedElsewhere =
                      folder.scope === 'shared' && !sharedWithGroup;
                    return (
                      <label
                        key={folder.id}
                        style={{ display: 'flex', gap: 8, alignItems: 'center', padding: '4px 6px', border: '1px solid var(--color-border-subtle)', borderRadius: 4 }}
                      >
                        <input
                          type="checkbox"
                          checked={sharedWithGroup}
                          disabled={!canEditShared || sharedElsewhere}
                          onChange={(e) =>
                            void handleToggleShared('folder', folder.id, e.target.checked)
                          }
                        />
                        <span>
                          <strong>{folder.name}</strong>
                          {sharedElsewhere ? ' (shared with another group)' : ''}
                        </span>
                      </label>
                    );
                  })}
                </div>
                <h3 style={{ margin: 0, fontSize: 13 }}>
                  TACACS Credentials ({shareTacacs.length})
                </h3>
                <div style={{ maxHeight: 150, overflowY: 'auto', display: 'grid', gap: 4 }}>
                  {shareTacacs.length === 0 ? (
                    <div style={{ opacity: 0.75 }}>No TACACS entries on this device.</div>
                  ) : null}
                  {shareTacacs.map((entry) => {
                    const sharedWithGroup =
                      entry.scope === 'shared' &&
                      (entry.syncGroupId === activeGroup.id || entry.syncGroupId === null);
                    const sharedElsewhere =
                      entry.scope === 'shared' && !sharedWithGroup;
                    return (
                      <label
                        key={entry.id}
                        style={{ display: 'flex', gap: 8, alignItems: 'center', padding: '4px 6px', border: '1px solid var(--color-border-subtle)', borderRadius: 4 }}
                      >
                        <input
                          type="checkbox"
                          checked={sharedWithGroup}
                          disabled={!canEditShared || sharedElsewhere || !entry.syncEnabled}
                          onChange={(e) =>
                            void handleToggleShared('tacacs_credential', entry.id, e.target.checked)
                          }
                        />
                        <span>
                          <strong>{entry.name}</strong> — {entry.username}
                          {!entry.syncEnabled
                            ? ' (Sync disabled for this entry)'
                            : sharedElsewhere
                              ? ' (shared with another group)'
                              : ''}
                        </span>
                      </label>
                    );
                  })}
                </div>
              </div>
            ) : null}

            {tab === 'peers' ? (
              <div className="form-grid">
                <form className="form-row" onSubmit={(e) => void handleAddPeer(e)}>
                  <input className="text-input form-field--grow" placeholder="Peer IP or hostname" value={peerAddr} onChange={(e) => setPeerAddr(e.target.value)} required />
                  <input className="text-input form-field--port" placeholder="47120" value={peerPort} onChange={(e) => setPeerPort(e.target.value)} required />
                  <button type="submit" className="button button--primary button--sm">Add peer</button>
                </form>
                <div style={{ maxHeight: 240, overflowY: 'auto', display: 'grid', gap: 6 }}>
                  {peers.map((p) => (
                    <div key={p.id} style={{ padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4, fontSize: 11.5 }}>
                      <strong>{p.address}:{p.port}</strong> · V{p.latestVersion} · {p.status}
                    </div>
                  ))}
                </div>
              </div>
            ) : null}

            {tab === 'audit' ? (
              <div style={{ maxHeight: 300, overflowY: 'auto', display: 'grid', gap: 6 }}>
                {audit.map((ev) => (
                  <div key={ev.id} style={{ padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4, fontSize: 11.5 }}>
                    <strong>{ev.eventType}</strong> ({ev.result}) · {ev.createdAt}
                    {ev.failureReason ? <div style={{ color: 'var(--color-danger)' }}>{ev.failureReason}</div> : null}
                  </div>
                ))}
              </div>
            ) : null}
          </>
        ) : null}
      </div>
    </Modal>
  );
}
