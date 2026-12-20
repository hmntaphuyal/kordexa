-- Kordexa schema version 1: persisted folders, sessions and application settings.
--
-- Relations:
--   folders.parent_id -> folders.id (RESTRICT; folder deletion promotes children in a transaction)
--   sessions.folder_id -> folders.id (RESTRICT; folder deletion promotes sessions in a transaction)
--
-- Secrets are never stored in this database. sessions.credential_reference only
-- identifies an entry in the operating system credential manager.

CREATE TABLE folders (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    parent_id TEXT REFERENCES folders(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (parent_id IS NULL OR parent_id <> id)
);

CREATE INDEX idx_folders_parent_id ON folders(parent_id);

CREATE TABLE sessions (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    host TEXT NOT NULL CHECK (length(trim(host)) BETWEEN 1 AND 255),
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    protocol TEXT NOT NULL DEFAULT 'telnet' CHECK (protocol = 'telnet'),
    username TEXT CHECK (username IS NULL OR length(username) <= 128),
    credential_reference TEXT,
    terminal_type TEXT NOT NULL DEFAULT 'xterm-256color'
        CHECK (length(trim(terminal_type)) BETWEEN 1 AND 64),
    timeout_seconds INTEGER NOT NULL DEFAULT 30
        CHECK (timeout_seconds BETWEEN 1 AND 3600),
    folder_id TEXT REFERENCES folders(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_sessions_name_nocase ON sessions(name COLLATE NOCASE);
CREATE INDEX idx_sessions_folder_id ON sessions(folder_id);

CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
