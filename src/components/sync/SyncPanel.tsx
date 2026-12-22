import { useCallback, useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';

import {
  getErrorMessage,
  syncAddPeer,
  syncApplyImport,
  syncCreateGroup,
  syncDeleteGroup,
  syncExportPackage,
  syncGroupInvitation,
  syncJoinGroup,
  syncListAudit,
  syncListGroups,
  syncListMembers,
  syncListPeers,
  syncListVersions,
  syncPreviewImport,
  syncPublishVersion,
  syncRestoreVersion,
  syncRotateKey,
  syncSetHosting,
  syncSetPaused,
  syncUpdateMember,
} from '../../services/backend';
import type {
  GroupInvitation,
  ImportDiffPreview,
  SyncAuditEvent,
  SyncGroup,
  SyncMember,
  SyncPeerRecord,
  SyncVersionSummary,
} from '../../types/sync';
import { CopyIcon, InfoIcon, KeyIcon, RefreshIcon, TrashIcon, WarningIcon } from '../common/icons';
import { Modal } from '../common/Modal';

interface SyncPanelProps {
  onReloadSessions: () => Promise<void> | void;
  onClose: () => void;
}

type SyncTab = 'overview' | 'members' | 'versions' | 'transfer' | 'peers' | 'audit';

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

  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [invitation, setInvitation] = useState<GroupInvitation | null>(null);
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  // Create group form
  const [newGroupName, setNewGroupName] = useState('');
  const [ownerName, setOwnerName] = useState('');
  const [deviceName, setDeviceName] = useState('');

  // Join group form
  const [joinGroupId, setJoinGroupId] = useState('');
  const [joinGroupName, setJoinGroupName] = useState('');
  const [joinSecret, setJoinSecret] = useState('');
  const [joinName, setJoinName] = useState('');
  const [joinDevice, setJoinDevice] = useState('');

  // Publish / Transfer / Peer forms
  const [publishSummary, setPublishSummary] = useState('');
  const [exportJson, setExportJson] = useState('');
  const [importJson, setImportJson] = useState('');
  const [diffPreview, setDiffPreview] = useState<ImportDiffPreview | null>(null);
  const [peerAddr, setPeerAddr] = useState('');
  const [peerPort, setPeerPort] = useState('47120');

  const activeGroup = groups.find((g) => g.id === activeGroupId) ?? null;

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

  useEffect(() => {
    void loadGroups();
  }, [loadGroups]);

  useEffect(() => {
    if (activeGroupId) {
      void loadGroupDetails(activeGroupId);
    }
  }, [activeGroupId, loadGroupDetails]);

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
    } catch (err) {
      setError(getErrorMessage(err));
    }
  };

  const handleJoinGroup = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      const g = await syncJoinGroup({
        groupId: joinGroupId.trim(),
        groupName: joinGroupName.trim(),
        groupSecret: joinSecret.trim(),
        displayName: joinName.trim(),
        deviceName: joinDevice.trim(),
      });
      setJoinGroupId('');
      setJoinGroupName('');
      setJoinSecret('');
      setJoinName('');
      setJoinDevice('');
      setActiveGroupId(g.id);
      setNotice(`Joined “${g.name}” (pending approval).`);
      await loadGroups();
      await loadGroupDetails(g.id);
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
              onClick={() => setInvitation(null)}
            >
              Dismiss secret
            </button>
          </div>
        ) : null}

        {groups.length === 0 ? (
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

            <form className="form-grid" onSubmit={(e) => void handleJoinGroup(e)}>
              <h3 style={{ margin: 0, fontSize: 13 }}>Connect to Existing Group</h3>
              <input
                className="text-input"
                placeholder="Group ID"
                value={joinGroupId}
                onChange={(e) => setJoinGroupId(e.target.value)}
                required
              />
              <input
                className="text-input"
                placeholder="Group name"
                value={joinGroupName}
                onChange={(e) => setJoinGroupName(e.target.value)}
                required
              />
              <input
                className="text-input"
                type="password"
                placeholder="Group secret from Owner"
                value={joinSecret}
                onChange={(e) => setJoinSecret(e.target.value)}
                required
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
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', borderBottom: '1px solid var(--color-border-subtle)', paddingBottom: 8 }}>
              {(['overview', 'members', 'versions', 'transfer', 'peers', 'audit'] as SyncTab[]).map((t) => (
                <button
                  key={t}
                  type="button"
                  className={`button button--sm ${tab === t ? 'button--primary' : 'button--ghost'}`}
                  onClick={() => setTab(t)}
                >
                  {t === 'transfer' ? 'Import / Export' : t.charAt(0).toUpperCase() + t.slice(1)}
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
                    onClick={() =>
                      void syncGroupInvitation(activeGroup.id)
                        .then(setInvitation)
                        .catch((e) => setError(getErrorMessage(e)))
                    }
                  >
                    <KeyIcon size={15} /> Show Invitation / Copy Secret
                  </button>
                  <button
                    type="button"
                    className="button button--ghost button--sm"
                    onClick={() =>
                      void syncRotateKey(activeGroup.id).then((inv) => {
                        setInvitation(inv);
                        void loadGroups();
                      }).catch((e) => setError(getErrorMessage(e)))
                    }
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
              <div className="form-grid" style={{ maxHeight: 300, overflowY: 'auto' }}>
                {members.map((m) => (
                  <div key={m.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: 8, border: '1px solid var(--color-border-subtle)', borderRadius: 4, fontSize: 11.5 }}>
                    <div>
                      <strong>{m.displayName}</strong> ({m.deviceName}) — {m.role} · <em>{m.status}</em>
                    </div>
                    <div style={{ display: 'flex', gap: 6 }}>
                      {m.status === 'pending' ? (
                        <button type="button" className="button button--primary button--sm" onClick={() => void syncUpdateMember(activeGroup.id, m.id, 'active').then(() => loadGroupDetails(activeGroup.id)).catch((e) => setError(getErrorMessage(e)))}>
                          Approve
                        </button>
                      ) : null}
                      {m.role !== 'owner' && m.status === 'active' ? (
                        <button type="button" className="button button--ghost button--sm" onClick={() => void syncUpdateMember(activeGroup.id, m.id, 'revoked').then(() => loadGroupDetails(activeGroup.id)).catch((e) => setError(getErrorMessage(e)))}>
                          Revoke
                        </button>
                      ) : null}
                    </div>
                  </div>
                ))}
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
                <div style={{ display: 'flex', gap: 8 }}>
                  <button type="button" className="button button--primary button--sm" onClick={() => void handleExport(false)}>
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
