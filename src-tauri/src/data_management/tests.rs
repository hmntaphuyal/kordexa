use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tempfile::tempdir;

use super::*;
use crate::credentials::{BulkCredentialCleanup, CredentialStore, MemoryCredentialStore};
use crate::database::configure_connection;
use crate::database::migrations::{run_migrations_with, MIGRATIONS};
use crate::models::{AppSettingsPatch, FolderInput, SessionInput};
use crate::services::KordexaService;
use crate::sync::{create_group, CreateGroupInput};
use crate::tacacs::{create_tacacs_credential, TacacsCredentialInput};

fn file_service(path: &Path, store: Arc<dyn CredentialStore>) -> KordexaService {
    let db = Database::open(path).expect("file database should open");
    KordexaService::new(db, store)
}

fn memory_store() -> Arc<MemoryCredentialStore> {
    Arc::new(MemoryCredentialStore::default())
}

fn folder_input(name: &str, parent_id: Option<&str>) -> FolderInput {
    FolderInput {
        name: name.to_string(),
        parent_id: parent_id.map(str::to_string),
    }
}

fn session_input(name: &str, host: &str, folder_id: Option<&str>) -> SessionInput {
    SessionInput {
        name: name.to_string(),
        host: host.to_string(),
        port: 23,
        protocol: None,
        username: None,
        password: None,
        clear_credential: None,
        terminal_type: None,
        timeout_seconds: None,
        folder_id: folder_id.map(str::to_string),
    }
}

fn create_tacacs(
    service: &KordexaService,
    name: &str,
    password: &str,
) -> crate::tacacs::TacacsCredential {
    service
        .with_db_and_credentials(|connection, credentials| {
            create_tacacs_credential(
                connection,
                credentials,
                &TacacsCredentialInput {
                    name: name.to_string(),
                    username: Some("tacacs".to_string()),
                    password: Some(password.to_string()),
                    clear_password: None,
                    sync_enabled: Some(true),
                    description: None,
                    function_type: None,
                    icon_color: None,
                    button_bar: None,
                    disable_tooltip: None,
                    sort_order: None,
                    scope: None,
                    sync_group_id: None,
                },
            )
        })
        .expect("TACACS credential should be created")
}

fn create_sync_group(service: &KordexaService) -> String {
    service
        .with_db_and_credentials(|connection, credentials| {
            create_group(
                connection,
                credentials,
                &CreateGroupInput {
                    name: "Test Group".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Test Device".to_string(),
                },
            )
        })
        .expect("sync group should be created")
        .group
        .id
}

fn count(service: &KordexaService, table: &str, where_clause: &str) -> u64 {
    service
        .with_db_and_credentials(|connection, _| {
            let sql = format!("SELECT COUNT(*) FROM {table} {where_clause}");
            let value: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
            Ok(value.max(0) as u64)
        })
        .expect("count query should succeed")
}

fn mark_shared(service: &KordexaService, record_table: &str, record_id: &str, group_id: &str) {
    assert!(matches!(record_table, "sessions" | "folders"));
    service
        .with_db_and_credentials(|connection, _| {
            let sql = format!(
                "UPDATE {record_table} SET scope = 'shared', sync_group_id = ?1 WHERE id = ?2"
            );
            connection.execute(&sql, rusqlite::params![group_id, record_id])?;
            Ok(())
        })
        .expect("record should be marked shared");
}

#[test]
fn delete_all_sessions_preserves_folders_settings_tacacs_sync_and_marks_shared_tombstones() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let path = dir.path().join("kordexa.db");
    let service = file_service(&path, store.clone());

    let folder = service
        .create_folder(folder_input("Production", None))
        .expect("folder");
    let mut input = session_input("Router A", "192.0.2.10", Some(&folder.id));
    input.password = Some("session-secret".to_string());
    let session = service.create_session(input).expect("session");
    let session_ref = session
        .credential_reference
        .clone()
        .expect("session should have a credential reference");
    let tacacs = create_tacacs(&service, "Enable", "tacacs-secret");
    let tacacs_ref = tacacs
        .credential_reference
        .clone()
        .expect("tacacs should have a credential reference");
    service
        .update_app_settings(AppSettingsPatch {
            theme: Some("dark".to_string()),
            terminal_font_size: Some(15),
            ui_scale: None,
            ..Default::default()
        })
        .expect("settings");
    let group_id = create_sync_group(&service);
    mark_shared(&service, "sessions", &session.id, &group_id);

    let result = service
        .delete_all_sessions_bulk()
        .expect("bulk delete should succeed");
    assert_eq!(result.deleted_sessions, 1);
    assert_eq!(result.deleted_session_ids, vec![session.id.clone()]);
    assert_eq!(result.deleted_credentials, 1);
    assert_eq!(result.credential_cleanup_failed, 0);
    assert!(result.warnings.is_empty());

    let snapshot = store.snapshot();
    assert!(!snapshot.contains_key(&session_ref));
    assert_eq!(
        snapshot.get(&tacacs_ref).map(String::as_str),
        Some("tacacs-secret")
    );

    assert_eq!(count(&service, "sessions", ""), 0);
    assert_eq!(count(&service, "folders", ""), 1);
    assert_eq!(
        count(
            &service,
            "settings",
            "WHERE key = 'theme' AND value = 'kordexa-dark'"
        ),
        1
    );
    assert_eq!(count(&service, "tacacs_credentials", ""), 1);
    assert_eq!(count(&service, "sync_groups", ""), 1);
    assert_eq!(count(&service, "sync_members", ""), 1);
    assert_eq!(count(&service, "sync_tombstones", ""), 1);
    assert_eq!(
        count(
            &service,
            "sync_tombstones",
            &format!(
                "WHERE group_id = '{group_id}' AND record_id = '{}' AND record_type = 'session'",
                session.id
            ),
        ),
        1
    );
}

#[test]
fn delete_empty_folders_prunes_nested_empty_leaves_and_keeps_non_empty_parents() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store);

    let a = service.create_folder(folder_input("A", None)).expect("A");
    let b = service
        .create_folder(folder_input("B", Some(&a.id)))
        .expect("B");
    let c = service.create_folder(folder_input("C", None)).expect("C");
    let d = service
        .create_folder(folder_input("D", Some(&c.id)))
        .expect("D");
    let e = service
        .create_folder(folder_input("E", Some(&c.id)))
        .expect("E");
    let session = service
        .create_session(session_input("Inside E", "192.0.2.20", Some(&e.id)))
        .expect("session");

    let result = service
        .delete_empty_folders_bulk()
        .expect("delete empty folders");
    assert_eq!(result.deleted_sessions, 0);
    assert_eq!(result.deleted_folders, 3);

    let folders = service.list_folders().expect("folders");
    let ids: Vec<String> = folders.into_iter().map(|folder| folder.id).collect();
    assert!(!ids.contains(&a.id));
    assert!(!ids.contains(&b.id));
    assert!(!ids.contains(&d.id));
    assert!(ids.contains(&c.id));
    assert!(ids.contains(&e.id));
    assert_eq!(count(&service, "sessions", ""), 1);
    let stored = service.list_sessions().expect("sessions");
    assert_eq!(stored[0].id, session.id);
    assert_eq!(stored[0].folder_id.as_deref(), Some(e.id.as_str()));
}

#[test]
fn delete_empty_folders_records_sync_tombstones_for_shared_folders() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store);

    let group_id = create_sync_group(&service);
    let folder = service
        .create_folder(folder_input("Shared", None))
        .expect("folder");
    mark_shared(&service, "folders", &folder.id, &group_id);

    let result = service
        .delete_empty_folders_bulk()
        .expect("delete empty folders");
    assert_eq!(result.deleted_folders, 1);
    assert_eq!(count(&service, "sync_groups", ""), 1);
    assert_eq!(
        count(
            &service,
            "sync_tombstones",
            &format!(
                "WHERE group_id = '{group_id}' AND record_id = '{}' AND record_type = 'folder'",
                folder.id
            ),
        ),
        1
    );
}

#[test]
fn delete_all_folders_moves_sessions_to_unfiled_and_preserves_data() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store.clone());

    let parent = service
        .create_folder(folder_input("Parent", None))
        .expect("parent");
    let child = service
        .create_folder(folder_input("Child", Some(&parent.id)))
        .expect("child");
    let mut input = session_input("Stored", "192.0.2.30", Some(&child.id));
    input.password = Some("keep-secret".to_string());
    let session = service.create_session(input).expect("session");
    let session_ref = session.credential_reference.clone().expect("ref");
    let unfiled = service
        .create_session(session_input("Root session", "192.0.2.31", None))
        .expect("root session");
    let tacacs = create_tacacs(&service, "TACACS", "tacacs-secret");
    service
        .update_app_settings(AppSettingsPatch {
            theme: Some("light".to_string()),
            terminal_font_size: None,
            ui_scale: Some(110),
            ..Default::default()
        })
        .expect("settings");

    let result = service
        .delete_all_folders_bulk()
        .expect("delete all folders");
    assert_eq!(result.deleted_folders, 2);
    assert_eq!(result.moved_sessions, 1);
    assert_eq!(result.deleted_sessions, 0);
    assert_eq!(result.deleted_credentials, 0);

    assert_eq!(count(&service, "folders", ""), 0);
    let sessions = service.list_sessions().expect("sessions");
    assert_eq!(sessions.len(), 2);
    for stored in &sessions {
        assert_eq!(stored.folder_id, None);
    }
    assert!(sessions.iter().any(|item| item.id == session.id));
    assert!(sessions.iter().any(|item| item.id == unfiled.id));
    assert_eq!(
        service
            .get_app_settings()
            .expect("settings")
            .theme
            .as_deref(),
        Some("kordexa-light")
    );
    assert_eq!(count(&service, "tacacs_credentials", ""), 1);
    assert!(store.snapshot().contains_key(&session_ref));
    assert!(store
        .snapshot()
        .contains_key(tacacs.credential_reference.as_ref().expect("tacacs ref")));
}

#[test]
fn clear_sessions_and_folders_preserves_tacacs_settings_sync_and_records_tombstones() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let path = dir.path().join("kordexa.db");
    let service = file_service(&path, store.clone());

    let group_id = create_sync_group(&service);
    let folder = service
        .create_folder(folder_input("Shared Folder", None))
        .expect("folder");
    mark_shared(&service, "folders", &folder.id, &group_id);
    let mut input = session_input("Shared Router", "192.0.2.40", Some(&folder.id));
    input.password = Some("session-secret".to_string());
    let session = service.create_session(input).expect("session");
    let session_ref = session.credential_reference.clone().expect("session ref");
    mark_shared(&service, "sessions", &session.id, &group_id);
    let tacacs = create_tacacs(&service, "Preserved", "tacacs-secret");
    let tacacs_ref = tacacs.credential_reference.clone().expect("tacacs ref");
    service
        .update_app_settings(AppSettingsPatch {
            theme: Some("dark".to_string()),
            terminal_font_size: None,
            ui_scale: None,
            ..Default::default()
        })
        .expect("settings");

    let result = service
        .clear_sessions_and_folders_bulk()
        .expect("clear sessions and folders");
    assert_eq!(result.deleted_sessions, 1);
    assert_eq!(result.deleted_folders, 1);
    assert_eq!(result.deleted_credentials, 1);
    assert_eq!(result.credential_cleanup_failed, 0);

    assert_eq!(count(&service, "sessions", ""), 0);
    assert_eq!(count(&service, "folders", ""), 0);
    assert_eq!(count(&service, "tacacs_credentials", ""), 1);
    assert_eq!(count(&service, "sync_groups", ""), 1);
    assert_eq!(count(&service, "sync_members", ""), 1);
    assert_eq!(count(&service, "settings", "WHERE key = 'theme'"), 1);
    assert_eq!(
        count(
            &service,
            "sync_tombstones",
            &format!(
                "WHERE record_type = 'session' AND record_id = '{}'",
                session.id
            ),
        ),
        1
    );
    assert_eq!(
        count(
            &service,
            "sync_tombstones",
            &format!(
                "WHERE record_type = 'folder' AND record_id = '{}'",
                folder.id
            ),
        ),
        1
    );

    let snapshot = store.snapshot();
    assert!(!snapshot.contains_key(&session_ref));
    assert_eq!(
        snapshot.get(&tacacs_ref).map(String::as_str),
        Some("tacacs-secret")
    );
}

#[test]
fn credential_reference_cleanup_respects_remaining_references() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store.clone());

    let mut input = session_input("Router", "192.0.2.50", None);
    input.password = Some("session-secret".to_string());
    let session = service.create_session(input).expect("session");
    let session_ref = session.credential_reference.clone().expect("session ref");
    let tacacs = create_tacacs(&service, "Shared ref", "tacacs-secret");
    let tacacs_ref = tacacs.credential_reference.clone().expect("tacacs ref");

    store
        .delete_secret(&session_ref)
        .expect("remove original session reference");
    service
        .with_db_and_credentials(|connection, _| {
            connection.execute(
                "UPDATE sessions SET credential_reference = ?1 WHERE id = ?2",
                rusqlite::params![tacacs_ref, session.id],
            )?;
            Ok(())
        })
        .expect("share reference with TACACS row");

    let result = service
        .delete_all_sessions_bulk()
        .expect("delete all sessions");
    assert_eq!(result.deleted_credentials, 0);
    assert_eq!(result.credential_cleanup_failed, 0);
    assert_eq!(
        store.get_secret(&tacacs_ref).expect("read").as_deref(),
        Some("tacacs-secret")
    );
}

#[test]
fn export_backup_captures_wal_state_prevents_overwrite_and_records_metadata() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let db_path = dir.path().join("data").join("kordexa.db");
    let service = file_service(&db_path, store);

    service
        .with_db_and_credentials(|connection, _| {
            connection.execute_batch("PRAGMA wal_autocheckpoint = 0;")?;
            Ok(())
        })
        .expect("disable autocheckpoint");
    let folder = service
        .create_folder(folder_input("WAL Folder", None))
        .expect("folder");
    let session = service
        .create_session(session_input("WAL Router", "192.0.2.60", Some(&folder.id)))
        .expect("session");
    create_tacacs(&service, "WAL TACACS", "tacacs-secret");

    let wal_path = db_path.with_file_name("kordexa.db-wal");
    assert!(
        fs::metadata(&wal_path)
            .map(|metadata| metadata.len() > 0)
            .unwrap_or(false),
        "WAL file should contain uncheckpointed pages"
    );

    let backup_dir = dir.path().join("exports");
    fs::create_dir_all(&backup_dir).expect("export dir");
    let backup_path = backup_dir.join("Kordexa-Backup-20261221-120000.db");
    let result = service
        .export_data_backup(&backup_path)
        .expect("export should succeed");
    assert!(result.integrity_verified);
    assert!(result.size_bytes > 0);
    assert_eq!(result.file_name, "Kordexa-Backup-20261221-120000.db");
    assert!(result.warnings.is_empty());
    assert_eq!(validate_backup_file(&backup_path).expect("valid backup"), 4);

    let backup_connection =
        Connection::open_with_flags(&backup_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("backup should open read-only");
    let integrity: String = backup_connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .expect("integrity");
    assert_eq!(integrity.to_ascii_lowercase(), "ok");
    let session_name: String = backup_connection
        .query_row(
            "SELECT name FROM sessions WHERE id = ?1",
            rusqlite::params![session.id],
            |row| row.get(0),
        )
        .expect("session should be in backup");
    assert_eq!(session_name, "WAL Router");
    let journal_mode: String = backup_connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("journal mode");
    assert_eq!(journal_mode.to_ascii_lowercase(), "delete");

    let overview = service.data_management_overview().expect("overview");
    assert_eq!(
        overview.last_backup_path.as_deref(),
        Some(backup_path.to_string_lossy().as_ref())
    );
    assert!(overview.last_backup_at.is_some());

    let original_bytes = fs::read(&backup_path).expect("read backup");
    let conflict = service
        .export_data_backup(&backup_path)
        .expect_err("existing file must not be overwritten");
    assert!(matches!(conflict, AppError::Conflict(_)));
    assert_eq!(fs::read(&backup_path).expect("read backup"), original_bytes);
}

#[test]
fn restore_backup_replaces_data_and_creates_validated_safety_backup() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let db_path = dir.path().join("data").join("kordexa.db");
    let service = file_service(&db_path, store);

    let folder = service
        .create_folder(folder_input("Original", None))
        .expect("folder");
    let first = service
        .create_session(session_input("First", "192.0.2.70", Some(&folder.id)))
        .expect("first");
    create_tacacs(&service, "TACACS", "tacacs-secret");
    let backup_path = dir.path().join("Kordexa-Backup.db");
    service
        .export_data_backup(&backup_path)
        .expect("backup should succeed");

    let second = service
        .create_session(session_input("Second", "192.0.2.71", None))
        .expect("second");
    assert_eq!(service.list_sessions().expect("sessions").len(), 2);

    let restore = service
        .restore_data_backup(&backup_path, true)
        .expect("restore should succeed");
    assert_eq!(restore.session_count, 1);
    assert_eq!(restore.folder_count, 1);
    assert_eq!(restore.tacacs_credential_count, 1);
    assert_eq!(restore.schema_version, 4);
    assert!(!restore.warnings.is_empty());
    assert!(Path::new(&restore.safety_backup_path).is_file());
    assert_eq!(
        validate_backup_file(Path::new(&restore.safety_backup_path)).expect("valid safety"),
        4
    );

    let sessions = service.list_sessions().expect("restored sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, first.id);
    assert!(sessions.iter().all(|session| session.id != second.id));

    let safety = Connection::open_with_flags(
        Path::new(&restore.safety_backup_path),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .expect("safety backup opens");
    let safety_count: i64 = safety
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .expect("safety sessions count");
    assert_eq!(safety_count, 2);

    let unconfirmed = service
        .restore_data_backup(&backup_path, false)
        .expect_err("restore requires confirmation");
    assert!(matches!(unconfirmed, AppError::Validation(_)));
    assert_eq!(service.list_sessions().expect("sessions").len(), 1);

    let self_restore = service.restore_data_backup(&db_path, true);
    assert!(matches!(self_restore, Err(AppError::Validation(_))));
}

#[test]
fn restore_rejects_invalid_foreign_corrupt_newer_and_broken_backups() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let db_path = dir.path().join("data").join("kordexa.db");
    let service = file_service(&db_path, store);

    let original = service
        .create_session(session_input("Keep me", "192.0.2.80", None))
        .expect("session");
    let valid_backup = dir.path().join("valid.db");
    service
        .export_data_backup(&valid_backup)
        .expect("valid backup");

    let foreign = dir.path().join("foreign.db");
    {
        let connection = Connection::open(&foreign).expect("foreign sqlite");
        connection
            .execute("CREATE TABLE unrelated (id INTEGER PRIMARY KEY)", [])
            .expect("foreign table");
    }
    let text = dir.path().join("not-sqlite.txt");
    fs::write(&text, "not a database").expect("text file");
    let corrupt = dir.path().join("corrupt.db");
    let mut bytes = fs::read(&valid_backup).expect("read valid");
    let middle = bytes.len() / 2;
    for byte in &mut bytes[middle.saturating_sub(128)..middle + 128] {
        *byte ^= 0xFF;
    }
    fs::write(&corrupt, bytes).expect("write corrupt backup");

    let missing_table = dir.path().join("missing-table.db");
    fs::copy(&valid_backup, &missing_table).expect("copy");
    {
        let connection = Connection::open(&missing_table).expect("open copy");
        connection
            .execute_batch("PRAGMA foreign_keys = OFF; DROP TABLE sessions;")
            .expect("drop sessions");
    }

    let newer = dir.path().join("newer.db");
    fs::copy(&valid_backup, &newer).expect("copy");
    {
        let connection = Connection::open(&newer).expect("open copy");
        connection
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at)
                 VALUES (99, 'future_schema', '2026-01-01T00:00:00.000Z')",
                [],
            )
            .expect("insert future migration");
    }

    let broken_refs = dir.path().join("broken-refs.db");
    fs::copy(&valid_backup, &broken_refs).expect("copy");
    {
        let connection = Connection::open(&broken_refs).expect("open copy");
        connection
            .execute_batch("PRAGMA foreign_keys = OFF;")
            .expect("disable fk");
        connection
            .execute(
                "UPDATE sessions SET folder_id = 'missing-folder' WHERE name = 'Keep me'",
                [],
            )
            .expect("break reference");
    }

    for (path, expected) in [
        (foreign, "not a compatible Kordexa backup"),
        (text, "not a valid Kordexa backup"),
        (corrupt, "not a valid Kordexa backup"),
        (missing_table, "compatible Kordexa backup"),
        (newer, "newer version of Kordexa"),
        (broken_refs, "broken references"),
    ] {
        let error = validate_backup_file(&path).expect_err("backup should be rejected");
        let message = error.to_string();
        assert!(
            message
                .to_ascii_lowercase()
                .contains(&expected.to_ascii_lowercase()),
            "unexpected error for {}: {message}",
            path.display()
        );
        let restore = service
            .restore_data_backup(&path, true)
            .expect_err("restore should reject invalid backup");
        assert!(matches!(
            restore,
            AppError::Validation(_) | AppError::Database(_)
        ));
        assert_eq!(service.list_sessions().expect("sessions").len(), 1);
        assert_eq!(
            service.list_sessions().expect("sessions")[0].id,
            original.id
        );
    }

    let missing = dir.path().join("does-not-exist.db");
    let error = validate_backup_file(&missing).expect_err("missing backup");
    assert!(matches!(error, AppError::Validation(_)));
}

#[test]
fn restore_accepts_older_schema_backup_and_upgrades_it_safely() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let db_path = dir.path().join("data").join("kordexa.db");
    let service = file_service(&db_path, store);

    let current = service
        .create_session(session_input("Current", "192.0.2.90", None))
        .expect("current session");

    let older_path = dir.path().join("kordexa-v3.db");
    {
        let mut connection = Connection::open(&older_path).expect("older db");
        crate::database::configure_connection(&connection, true).expect("pragmas");
        run_migrations_with(&mut connection, &MIGRATIONS[..3]).expect("v3 migrations");
        connection
            .execute(
                "INSERT INTO folders (id, name, parent_id, created_at, updated_at)
                 VALUES ('old-folder', 'Old Folder', NULL, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
                [],
            )
            .expect("old folder");
        connection
            .execute(
                "INSERT INTO sessions (
                    id, name, host, port, protocol, folder_id, created_at, updated_at
                 ) VALUES ('old-session', 'Old Session', '192.0.2.91', 23, 'telnet', 'old-folder',
                    '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
                [],
            )
            .expect("old session");
    }
    assert_eq!(validate_backup_file(&older_path).expect("v3 valid"), 3);

    let result = service
        .restore_data_backup(&older_path, true)
        .expect("older backup restores");
    assert_eq!(result.schema_version, 4);
    assert_eq!(result.session_count, 1);
    assert_eq!(result.folder_count, 1);
    let restored = service.list_sessions().expect("sessions");
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].name, "Old Session");
    assert!(restored.iter().all(|session| session.id != current.id));
    assert_eq!(
        count(
            &service,
            "schema_migrations",
            "WHERE version = 4 AND name = 'tacacs_send_string_and_buttons'"
        ),
        1
    );
    assert_eq!(count(&service, "tacacs_credentials", ""), 0);
}

#[test]
fn reset_application_data_clears_scope_requires_confirmation_and_reinitializes_database() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let data_dir = dir.path().join("data");
    let db_path = data_dir.join("kordexa.db");
    let service = file_service(&db_path, store.clone());

    let folder = service
        .create_folder(folder_input("Folder", None))
        .expect("folder");
    let mut input = session_input("Session", "192.0.2.100", Some(&folder.id));
    input.password = Some("session-secret".to_string());
    service.create_session(input).expect("session");
    create_tacacs(&service, "TACACS", "tacacs-secret");
    create_sync_group(&service);
    service
        .update_app_settings(AppSettingsPatch {
            theme: Some("dark".to_string()),
            terminal_font_size: Some(16),
            ui_scale: Some(120),
            ..Default::default()
        })
        .expect("settings");
    let backups_dir = data_dir.join("backups");
    fs::create_dir_all(&backups_dir).expect("backup dir");
    fs::write(backups_dir.join("Kordexa-PreRestore-old.db"), b"backup").expect("backup file");

    let invalid_word = ResetApplicationDataInput {
        confirmation: "delete".to_string(),
        second_confirmed: true,
    };
    assert!(matches!(
        service.reset_application_data_bulk(&invalid_word),
        Err(AppError::Validation(_))
    ));
    let missing_second = ResetApplicationDataInput {
        confirmation: "DELETE".to_string(),
        second_confirmed: false,
    };
    assert!(matches!(
        service.reset_application_data_bulk(&missing_second),
        Err(AppError::Validation(_))
    ));
    assert_eq!(count(&service, "sessions", ""), 1);
    assert_eq!(store.snapshot().len(), 3);

    let result = service
        .reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        })
        .expect("reset should succeed");
    assert_eq!(result.deleted_sessions, 1);
    assert_eq!(result.deleted_folders, 1);
    assert_eq!(result.deleted_tacacs_credentials, 1);
    assert_eq!(result.deleted_sync_groups, 1);
    assert_eq!(result.cleared_settings, 3);
    assert_eq!(result.removed_backup_files, 1);
    assert!(result.database_reinitialized);
    assert!(result.credential_cleanup.complete);
    assert!(!result.credential_cleanup.manual_cleanup_required);
    assert_eq!(result.credential_cleanup.deleted, 3);
    assert_eq!(result.credential_cleanup.failed, 0);
    assert!(result.warnings.is_empty());
    assert!(!backups_dir.exists());
    assert!(store.snapshot().is_empty());

    for table in [
        "sessions",
        "folders",
        "tacacs_credentials",
        "settings",
        "sync_groups",
        "sync_members",
        "sync_versions",
        "sync_tombstones",
        "sync_peers",
        "sync_audit_events",
        "sync_state",
    ] {
        assert_eq!(
            count(&service, table, ""),
            0,
            "table {table} should be empty"
        );
    }
    assert_eq!(count(&service, "schema_migrations", ""), 4);
    let settings = service.get_app_settings().expect("default settings");
    assert_eq!(settings.theme, None);
    assert_eq!(settings.terminal_font_size, None);
    assert_eq!(settings.ui_scale, None);

    let overview = service.data_management_overview().expect("overview");
    assert_eq!(overview.database_status, "healthy");
    assert_eq!(overview.session_count, 0);
    assert_eq!(overview.folder_count, 0);
    assert_eq!(overview.tacacs_credential_count, 0);
    assert_eq!(overview.schema_version, 4);

    let fresh = service
        .create_session(session_input("Fresh", "192.0.2.101", None))
        .expect("database should be reusable after reset");
    assert_eq!(fresh.name, "Fresh");
}

struct UnsupportedBulkStore {
    secrets: Mutex<HashMap<String, String>>,
    fail_delete: bool,
}

impl UnsupportedBulkStore {
    fn new(entries: &[(&str, &str)], fail_delete: bool) -> Self {
        Self {
            secrets: Mutex::new(
                entries
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect(),
            ),
            fail_delete,
        }
    }
}

impl CredentialStore for UnsupportedBulkStore {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), AppError> {
        self.secrets
            .lock()
            .expect("lock")
            .insert(reference.to_string(), secret.to_string());
        Ok(())
    }

    fn get_secret(&self, reference: &str) -> Result<Option<String>, AppError> {
        Ok(self.secrets.lock().expect("lock").get(reference).cloned())
    }

    fn delete_secret(&self, reference: &str) -> Result<(), AppError> {
        if self.fail_delete {
            return Err(AppError::Credential(
                "Credential manager is unavailable.".to_string(),
            ));
        }
        self.secrets.lock().expect("lock").remove(reference);
        Ok(())
    }
}

struct PartialBulkStore;

impl CredentialStore for PartialBulkStore {
    fn set_secret(&self, _reference: &str, _secret: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn get_secret(&self, _reference: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    fn delete_secret(&self, _reference: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn delete_all_owned_secrets(&self) -> Result<BulkCredentialCleanup, AppError> {
        Ok(BulkCredentialCleanup {
            deleted: 2,
            failed: 1,
        })
    }
}

fn seed_rows_with_credential_references(service: &KordexaService) {
    service
        .with_db_and_credentials(|connection, _| {
            connection.execute_batch(
                "INSERT INTO folders (id, name, parent_id, created_at, updated_at)
                 VALUES ('f1', 'Folder', NULL, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');
                 INSERT INTO sessions (
                    id, name, host, port, protocol, credential_reference, folder_id,
                    created_at, updated_at
                 ) VALUES (
                    's1', 'Session', '192.0.2.110', 23, 'telnet', 'session:s1:1', 'f1',
                    '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z'
                 );
                 INSERT INTO tacacs_credentials (
                    id, name, username, credential_reference, created_at, updated_at
                 ) VALUES (
                    't1', 'TACACS', 'tacacs', 'tacacs:t1:1',
                    '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z'
                 );",
            )?;
            Ok(())
        })
        .expect("seed rows");
}

#[test]
fn reset_reports_keyring_failures_and_unverifiable_cleanup_honestly() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("failing").join("kordexa.db");
    let failing = Arc::new(UnsupportedBulkStore::new(
        &[("session:s1:1", "a"), ("tacacs:t1:1", "b")],
        true,
    ));
    let service = file_service(&db_path, failing);
    seed_rows_with_credential_references(&service);
    let result = service
        .reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        })
        .expect("reset should still report its outcome");
    assert_eq!(result.deleted_sessions, 1);
    assert!(result.credential_cleanup.manual_cleanup_required);
    assert!(!result.credential_cleanup.complete);
    assert_eq!(result.credential_cleanup.failed, 2);
    assert!(result
        .credential_cleanup
        .message
        .as_deref()
        .is_some_and(|message| message.contains("manually")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("manually")));
    assert!(result.database_reinitialized);
    assert_eq!(count(&service, "sessions", ""), 0);

    let dir2 = tempdir().expect("tempdir");
    let db_path2 = dir2.path().join("fallback").join("kordexa.db");
    let fallback = Arc::new(UnsupportedBulkStore::new(
        &[("session:s1:1", "a"), ("tacacs:t1:1", "b")],
        false,
    ));
    let service2 = file_service(&db_path2, fallback.clone());
    seed_rows_with_credential_references(&service2);
    let result2 = service2
        .reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        })
        .expect("reset with fallback cleanup");
    assert_eq!(result2.credential_cleanup.deleted, 2);
    assert_eq!(result2.credential_cleanup.failed, 0);
    assert!(result2.credential_cleanup.manual_cleanup_required);
    assert!(!result2.credential_cleanup.complete);
    assert!(result2
        .warnings
        .iter()
        .any(|warning| warning.contains("manually")));
    assert!(fallback.secrets.lock().expect("lock").is_empty());

    let dir3 = tempdir().expect("tempdir");
    let db_path3 = dir3.path().join("partial").join("kordexa.db");
    let service3 = file_service(&db_path3, Arc::new(PartialBulkStore));
    seed_rows_with_credential_references(&service3);
    let result3 = service3
        .reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        })
        .expect("reset with partial cleanup");
    assert_eq!(result3.credential_cleanup.deleted, 2);
    assert_eq!(result3.credential_cleanup.failed, 1);
    assert!(result3.credential_cleanup.manual_cleanup_required);
    assert!(!result3.credential_cleanup.complete);
}

#[test]
fn overlapping_data_management_operations_are_rejected() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store);

    let guard = service
        .begin_maintenance()
        .expect("first operation acquires guard");
    assert!(matches!(
        service.delete_all_sessions_bulk(),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.delete_empty_folders_bulk(),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.delete_all_folders_bulk(),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.clear_sessions_and_folders_bulk(),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.export_data_backup(&dir.path().join("blocked.db")),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.restore_data_backup(&dir.path().join("blocked.db"), true),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service.reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        }),
        Err(AppError::Conflict(_))
    ));
    let mut restore_callback_ran = false;
    assert!(matches!(
        service.restore_data_backup_with(&dir.path().join("blocked.db"), true, || {
            restore_callback_ran = true
        },),
        Err(AppError::Conflict(_))
    ));
    assert!(!restore_callback_ran);
    let mut reset_callback_ran = false;
    assert!(matches!(
        service.reset_application_data_with(
            &ResetApplicationDataInput {
                confirmation: "DELETE".to_string(),
                second_confirmed: true,
            },
            || reset_callback_ran = true,
        ),
        Err(AppError::Conflict(_))
    ));
    assert!(!reset_callback_ran);
    assert!(!dir.path().join("blocked.db").exists());

    drop(guard);
    service
        .delete_empty_folders_bulk()
        .expect("guard should release after operation");
    let second = service
        .begin_maintenance()
        .expect("second operation acquires guard");
    drop(second);
}

#[test]
fn overview_reports_paths_counts_and_status_for_refresh_after_mutations() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let data_dir = dir.path().join("app-data");
    let db_path = data_dir.join("kordexa.db");
    let service = file_service(&db_path, store);

    let initial = service.data_management_overview().expect("overview");
    assert_eq!(initial.data_directory, data_dir.to_string_lossy());
    assert_eq!(initial.database_path, db_path.to_string_lossy());
    assert_eq!(initial.database_status, "healthy");
    assert_eq!(initial.schema_version, 4);
    assert_eq!(initial.journal_mode.to_ascii_lowercase(), "wal");
    assert_eq!(initial.session_count, 0);
    assert_eq!(initial.folder_count, 0);
    assert_eq!(initial.tacacs_credential_count, 0);
    assert!(initial.last_backup_at.is_none());
    assert!(initial.database_size_bytes > 0);

    let folder = service
        .create_folder(folder_input("Folder", None))
        .expect("folder");
    service
        .create_session(session_input("Session", "192.0.2.120", Some(&folder.id)))
        .expect("session");
    create_tacacs(&service, "TACACS", "tacacs-secret");
    let after_create = service.data_management_overview().expect("overview");
    assert_eq!(after_create.session_count, 1);
    assert_eq!(after_create.folder_count, 1);
    assert_eq!(after_create.tacacs_credential_count, 1);

    service.delete_all_folders_bulk().expect("delete folders");
    let after_folders = service.data_management_overview().expect("overview");
    assert_eq!(after_folders.session_count, 1);
    assert_eq!(after_folders.folder_count, 0);
    assert_eq!(after_folders.tacacs_credential_count, 1);

    service.delete_all_sessions_bulk().expect("delete sessions");
    let after_sessions = service.data_management_overview().expect("overview");
    assert_eq!(after_sessions.session_count, 0);
    assert_eq!(after_sessions.folder_count, 0);
    assert_eq!(after_sessions.tacacs_credential_count, 1);
    assert_eq!(after_sessions.database_status, "healthy");
}

#[test]
fn delete_all_sessions_transaction_rolls_back_on_database_failure() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let service = file_service(&dir.path().join("kordexa.db"), store.clone());

    let group_id = create_sync_group(&service);
    let mut input = session_input("Protected", "192.0.2.130", None);
    input.password = Some("session-secret".to_string());
    let session = service.create_session(input).expect("session");
    let reference = session.credential_reference.clone().expect("reference");
    mark_shared(&service, "sessions", &session.id, &group_id);
    service
        .with_db_and_credentials(|connection, _| {
            connection.execute_batch(
                "CREATE TRIGGER block_session_delete
                 BEFORE DELETE ON sessions
                 BEGIN
                    SELECT RAISE(ABORT, 'simulated delete failure');
                 END;",
            )?;
            Ok(())
        })
        .expect("install trigger");

    assert!(service.delete_all_sessions_bulk().is_err());
    assert_eq!(count(&service, "sessions", ""), 1);
    assert_eq!(count(&service, "sync_groups", ""), 1);
    assert_eq!(count(&service, "sync_tombstones", ""), 0);
    assert_eq!(
        store
            .get_secret(&reference)
            .expect("read secret")
            .as_deref(),
        Some("session-secret")
    );
}

#[test]
fn restore_into_connection_rejects_invalid_source_without_modifying_live_data() {
    let dir = tempdir().expect("tempdir");
    let live_path = dir.path().join("live.db");
    let mut connection = Connection::open(&live_path).expect("live connection");
    configure_connection(&connection, true).expect("configure live");
    connection
        .execute_batch(
            "CREATE TABLE marker (value TEXT NOT NULL);
             INSERT INTO marker (value) VALUES ('intact');",
        )
        .expect("seed live data");

    let invalid = dir.path().join("invalid.db");
    fs::write(&invalid, b"this is not a sqlite database").expect("write invalid source");
    let error = restore_into_connection(&mut connection, &invalid)
        .expect_err("invalid source must be rejected");
    assert!(matches!(
        error,
        AppError::Validation(_) | AppError::Database(_)
    ));

    let value: String = connection
        .query_row("SELECT value FROM marker", [], |row| row.get(0))
        .expect("live data remains readable");
    assert_eq!(value, "intact");
    let integrity: String = connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .expect("integrity check");
    assert_eq!(integrity.to_ascii_lowercase(), "ok");
    let foreign_keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .expect("foreign keys pragma");
    assert_eq!(foreign_keys, 1);
}

#[test]
fn reset_transaction_rolls_back_completely_when_clear_fails() {
    let dir = tempdir().expect("tempdir");
    let store = memory_store();
    let data_dir = dir.path().join("data");
    let service = file_service(&data_dir.join("kordexa.db"), store.clone());

    let group_id = create_sync_group(&service);
    let folder = service
        .create_folder(folder_input("Folder", None))
        .expect("folder");
    let mut input = session_input("Session", "192.0.2.140", Some(&folder.id));
    input.password = Some("session-secret".to_string());
    let session = service.create_session(input).expect("session");
    let reference = session.credential_reference.clone().expect("reference");
    mark_shared(&service, "sessions", &session.id, &group_id);
    create_tacacs(&service, "TACACS", "tacacs-secret");
    service
        .update_app_settings(AppSettingsPatch {
            theme: Some("dark".to_string()),
            terminal_font_size: None,
            ui_scale: None,
            ..Default::default()
        })
        .expect("settings");
    service
        .with_db_and_credentials(|connection, _| {
            connection.execute_batch(
                "CREATE TRIGGER block_reset_delete
                 BEFORE DELETE ON sessions
                 BEGIN
                    SELECT RAISE(ABORT, 'simulated reset failure');
                 END;",
            )?;
            Ok(())
        })
        .expect("install trigger");

    assert!(service
        .reset_application_data_bulk(&ResetApplicationDataInput {
            confirmation: "DELETE".to_string(),
            second_confirmed: true,
        })
        .is_err());
    assert_eq!(count(&service, "sessions", ""), 1);
    assert_eq!(count(&service, "folders", ""), 1);
    assert_eq!(count(&service, "tacacs_credentials", ""), 1);
    assert_eq!(count(&service, "sync_groups", ""), 1);
    assert_eq!(count(&service, "settings", "WHERE key = 'theme'"), 1);
    assert_eq!(
        store
            .get_secret(&reference)
            .expect("read secret")
            .as_deref(),
        Some("session-secret")
    );
    assert_eq!(store.snapshot().len(), 3);
}
