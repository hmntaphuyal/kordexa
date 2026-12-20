-- Kordexa schema version 2: imported SecureCRT metadata and unsupported protocols.
--
-- Kordexa still only connects with Telnet. Imported sessions using SSH2, Serial,
-- Local Shell or other protocols are preserved with their original protocol name
-- and metadata, and are clearly marked unsupported by the application layer.
-- Credentials are never stored here; credential_reference only identifies an
-- entry in the OS credential manager.

ALTER TABLE sessions RENAME TO sessions_v1;

CREATE TABLE sessions (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    host TEXT NOT NULL CHECK (
        length(host) <= 255
        AND (protocol <> 'telnet' OR length(trim(host)) BETWEEN 1 AND 255)
    ),
    port INTEGER NOT NULL CHECK (
        port BETWEEN 0 AND 65535
        AND (protocol <> 'telnet' OR port BETWEEN 1 AND 65535)
    ),
    protocol TEXT NOT NULL DEFAULT 'telnet'
        CHECK (length(trim(protocol)) BETWEEN 1 AND 32),
    username TEXT CHECK (username IS NULL OR length(username) <= 128),
    credential_reference TEXT,
    terminal_type TEXT NOT NULL DEFAULT 'xterm-256color'
        CHECK (length(trim(terminal_type)) BETWEEN 1 AND 64),
    timeout_seconds INTEGER NOT NULL DEFAULT 30
        CHECK (timeout_seconds BETWEEN 1 AND 3600),
    folder_id TEXT REFERENCES folders(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    emulation TEXT CHECK (emulation IS NULL OR length(emulation) <= 64),
    encoding TEXT CHECK (encoding IS NULL OR length(encoding) <= 64),
    description TEXT,
    import_source TEXT CHECK (import_source IS NULL OR length(import_source) <= 32),
    import_metadata TEXT
);

INSERT INTO sessions (
    id, name, host, port, protocol, username, credential_reference,
    terminal_type, timeout_seconds, folder_id, created_at, updated_at
)
SELECT
    id, name, host, port, protocol, username, credential_reference,
    terminal_type, timeout_seconds, folder_id, created_at, updated_at
FROM sessions_v1;

DROP TABLE sessions_v1;

CREATE UNIQUE INDEX idx_sessions_name_nocase ON sessions(name COLLATE NOCASE);
CREATE INDEX idx_sessions_folder_id ON sessions(folder_id);
