-- Kordexa schema version 3: per-TACACS credential sync control & Global Configuration Sync.
--
-- Security guarantees:
--   * Passwords, private keys, API tokens and group signing secrets are NEVER stored in SQLite.
--   * tacacs_credentials.credential_reference and sync_groups.key_fingerprint contain only
--     non-secret references/fingerprints. Actual secrets live in the OS keyring.
--   * Personal sessions (scope = 'personal') are isolated from shared group sessions
--     (scope = 'shared', sync_group_id = <group>).

CREATE TABLE tacacs_credentials (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    username TEXT NOT NULL CHECK (length(trim(username)) BETWEEN 1 AND 128),
    credential_reference TEXT,
    sync_enabled INTEGER NOT NULL DEFAULT 1 CHECK (sync_enabled IN (0, 1)),
    description TEXT,
    scope TEXT NOT NULL DEFAULT 'personal' CHECK (scope IN ('personal', 'shared')),
    sync_group_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_tacacs_credentials_name_nocase
    ON tacacs_credentials(name COLLATE NOCASE);

ALTER TABLE folders ADD COLUMN scope TEXT NOT NULL DEFAULT 'personal'
    CHECK (scope IN ('personal', 'shared'));
ALTER TABLE folders ADD COLUMN sync_group_id TEXT;

ALTER TABLE sessions ADD COLUMN scope TEXT NOT NULL DEFAULT 'personal'
    CHECK (scope IN ('personal', 'shared'));
ALTER TABLE sessions ADD COLUMN sync_group_id TEXT;
ALTER TABLE sessions ADD COLUMN tacacs_credential_id TEXT
    REFERENCES tacacs_credentials(id) ON DELETE SET NULL;

CREATE INDEX idx_folders_scope ON folders(scope, sync_group_id);
CREATE INDEX idx_sessions_scope ON sessions(scope, sync_group_id);
CREATE INDEX idx_sessions_tacacs ON sessions(tacacs_credential_id);

CREATE TABLE sync_groups (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    owner_member_id TEXT NOT NULL,
    owner_device_id TEXT NOT NULL,
    local_member_id TEXT NOT NULL,
    local_device_id TEXT NOT NULL,
    current_version INTEGER NOT NULL DEFAULT 0,
    latest_known_version INTEGER NOT NULL DEFAULT 0,
    paused INTEGER NOT NULL DEFAULT 0 CHECK (paused IN (0, 1)),
    allow_member_publish INTEGER NOT NULL DEFAULT 0 CHECK (allow_member_publish IN (0, 1)),
    hosting_enabled INTEGER NOT NULL DEFAULT 1 CHECK (hosting_enabled IN (0, 1)),
    retention_count INTEGER NOT NULL DEFAULT 20 CHECK (retention_count BETWEEN 1 AND 1000),
    key_fingerprint TEXT NOT NULL,
    key_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE sync_members (
    id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) BETWEEN 1 AND 120),
    device_id TEXT NOT NULL,
    device_name TEXT NOT NULL CHECK (length(trim(device_name)) BETWEEN 1 AND 120),
    role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'editor', 'viewer', 'temp_host')),
    permissions_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL CHECK (status IN ('pending', 'active', 'revoked', 'removed')),
    hosting_enabled INTEGER NOT NULL DEFAULT 0 CHECK (hosting_enabled IN (0, 1)),
    last_seen TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_sync_members_group_device ON sync_members(group_id, device_id);
CREATE INDEX idx_sync_members_group_status ON sync_members(group_id, status);

CREATE TABLE sync_versions (
    version_id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    version_number INTEGER NOT NULL CHECK (version_number >= 1),
    parent_version_id TEXT,
    publisher_member_id TEXT NOT NULL,
    publisher_device_id TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    summary TEXT NOT NULL,
    package_json TEXT NOT NULL,
    integrity_hash TEXT NOT NULL,
    signature_hex TEXT NOT NULL,
    key_version INTEGER NOT NULL DEFAULT 1,
    is_restore INTEGER NOT NULL DEFAULT 0 CHECK (is_restore IN (0, 1)),
    restored_from_version_id TEXT,
    created_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_sync_versions_group_number
    ON sync_versions(group_id, version_number);

CREATE TABLE sync_tombstones (
    id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    record_id TEXT NOT NULL,
    record_type TEXT NOT NULL CHECK (record_type IN ('session', 'folder', 'tacacs_credential')),
    parent_id TEXT,
    deletion_version INTEGER NOT NULL,
    authorizing_member_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_sync_tombstones_group_record
    ON sync_tombstones(group_id, record_id);

CREATE TABLE sync_peers (
    id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    member_id TEXT,
    device_id TEXT NOT NULL,
    address TEXT NOT NULL,
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    latest_version INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'unknown',
    last_seen TEXT,
    last_served_at TEXT,
    peers_served INTEGER NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX idx_sync_peers_group_endpoint
    ON sync_peers(group_id, address, port);

CREATE TABLE sync_audit_events (
    id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    actor_member_id TEXT NOT NULL,
    actor_device_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    affected_ids_json TEXT NOT NULL DEFAULT '[]',
    related_version_id TEXT,
    result TEXT NOT NULL CHECK (result IN ('ok', 'error', 'denied')),
    failure_reason TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_sync_audit_group_time
    ON sync_audit_events(group_id, created_at DESC);

CREATE TABLE sync_state (
    group_id TEXT PRIMARY KEY NOT NULL REFERENCES sync_groups(id) ON DELETE CASCADE,
    local_applied_version INTEGER NOT NULL DEFAULT 0,
    last_synced_at TEXT,
    last_published_at TEXT,
    last_error TEXT
);
