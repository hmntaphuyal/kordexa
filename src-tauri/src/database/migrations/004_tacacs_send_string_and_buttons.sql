-- Kordexa schema version 4: SecureCRT-style TACACS / Button Bar metadata.
--
-- Send strings (which often contain OLT/device passwords such as
-- `enable\nP@ssword\n`) are stored ONLY in the OS keyring via
-- `credential_reference`, never in SQLite.

ALTER TABLE tacacs_credentials ADD COLUMN function_type TEXT NOT NULL DEFAULT 'send_string';
ALTER TABLE tacacs_credentials ADD COLUMN icon_color TEXT NOT NULL DEFAULT 'green';
ALTER TABLE tacacs_credentials ADD COLUMN button_bar TEXT NOT NULL DEFAULT 'Default';
ALTER TABLE tacacs_credentials ADD COLUMN disable_tooltip INTEGER NOT NULL DEFAULT 0
    CHECK (disable_tooltip IN (0, 1));
ALTER TABLE tacacs_credentials ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;
