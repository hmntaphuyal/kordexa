use std::path::Path;
use std::sync::Arc;

use rusqlite::Connection;
use tempfile::tempdir;

use crate::credentials::{CredentialStore, MemoryCredentialStore};
use crate::database::migrations::{run_migrations_with, Migration, MIGRATIONS};
use crate::database::Database;
use crate::error::AppError;
use crate::models::{AppSettingsPatch, FolderInput, SessionInput, SetCredentialInput};
use crate::services::KordexaService;

fn memory_service() -> (KordexaService, Arc<MemoryCredentialStore>) {
    let db = Database::open_in_memory().expect("in-memory database should open");
    let store = Arc::new(MemoryCredentialStore::default());
    (KordexaService::new(db, store.clone()), store)
}

fn file_service(path: &Path, store: Arc<MemoryCredentialStore>) -> KordexaService {
    let db = Database::open(path).expect("file database should open");
    KordexaService::new(db, store)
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

fn table_exists(connection: &Connection, table: &str) -> bool {
    connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get::<_, i64>(0),
        )
        .is_ok()
}

struct FailingCredentialStore;

impl CredentialStore for FailingCredentialStore {
    fn set_secret(&self, _reference: &str, _secret: &str) -> Result<(), AppError> {
        Err(AppError::Credential(
            "Secure credential storage is unavailable.".to_string(),
        ))
    }

    fn get_secret(&self, _reference: &str) -> Result<Option<String>, AppError> {
        Err(AppError::Credential(
            "Secure credential storage is unavailable.".to_string(),
        ))
    }

    fn delete_secret(&self, _reference: &str) -> Result<(), AppError> {
        Err(AppError::Credential(
            "Secure credential storage is unavailable.".to_string(),
        ))
    }
}

#[test]
fn migrations_create_schema_and_are_idempotent() {
    let dir = tempdir().expect("temp directory should be created");
    let path = dir.path().join("kordexa.db");

    {
        let db = Database::open(&path).expect("fresh database should open");
        db.with_conn(|connection| {
            assert!(table_exists(connection, "folders"));
            assert!(table_exists(connection, "sessions"));
            assert!(table_exists(connection, "settings"));
            assert!(table_exists(connection, "schema_migrations"));
            let count: i64 = connection.query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = 1 AND name = 'initial_schema'",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(count, 1);
            let count_v2: i64 = connection.query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = 2 AND name = 'imported_protocols_and_metadata'",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(count_v2, 1);
            let foreign_keys: i64 =
                connection.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
            assert_eq!(foreign_keys, 1);
            Ok(())
        })
        .expect("schema inspection should succeed");
    }

    // Reopening an already migrated database must not re-run migrations or fail.
    let reopened = Database::open(&path).expect("migrated database should reopen");
    reopened
        .with_conn(|connection| {
            let count: i64 =
                connection.query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                    row.get(0)
                })?;
            assert_eq!(count, 4);
            Ok(())
        })
        .expect("migration count should be readable");
}

#[test]
fn migration_upgrade_preserves_data_and_failed_migration_rolls_back() {
    let mut connection = Connection::open_in_memory().expect("in-memory connection should open");
    run_migrations_with(&mut connection, &MIGRATIONS[..1]).expect("v1 migration should apply");

    connection
        .execute(
            "INSERT INTO folders (id, name, parent_id, created_at, updated_at)
             VALUES ('folder-1', 'Existing', NULL, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
            [],
        )
        .expect("v1 data should insert");

    let v2 = Migration {
        version: 2,
        name: "add_folder_note",
        sql: "ALTER TABLE folders ADD COLUMN note TEXT;",
    };
    let migrations_v1_v2 = vec![
        Migration {
            version: 1,
            name: "initial_schema",
            sql: MIGRATIONS[0].sql,
        },
        v2,
    ];
    run_migrations_with(&mut connection, &migrations_v1_v2)
        .expect("v2 migration should upgrade existing database");

    let name: String = connection
        .query_row(
            "SELECT name FROM folders WHERE id = 'folder-1'",
            [],
            |row| row.get(0),
        )
        .expect("existing folder should survive upgrade");
    assert_eq!(name, "Existing");
    let version_count: i64 = connection
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .expect("migration rows should be readable");
    assert_eq!(version_count, 2);

    let broken_v3 = Migration {
        version: 3,
        name: "broken_migration",
        sql: "CREATE TABLE should_rollback (id TEXT); THIS IS NOT VALID SQL;",
    };
    let migrations_v1_v3 = vec![
        Migration {
            version: 1,
            name: "initial_schema",
            sql: MIGRATIONS[0].sql,
        },
        Migration {
            version: 2,
            name: "add_folder_note",
            sql: "ALTER TABLE folders ADD COLUMN note TEXT;",
        },
        broken_v3,
    ];
    let error = run_migrations_with(&mut connection, &migrations_v1_v3)
        .expect_err("broken migration should fail");
    assert!(matches!(error, AppError::Database(_)));
    assert!(!table_exists(&connection, "should_rollback"));
    let version_three: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 3",
            [],
            |row| row.get(0),
        )
        .expect("migration rows should be readable");
    assert_eq!(version_three, 0);

    // A database from a newer app version must not be opened by older code.
    connection
        .execute(
            "INSERT INTO schema_migrations (version, name, applied_at)
             VALUES (999, 'future_schema', '2026-01-01T00:00:00.000Z')",
            [],
        )
        .expect("future migration row should insert");
    let newer_error = run_migrations_with(&mut connection, &migrations_v1_v3)
        .expect_err("newer schema should be rejected");
    assert!(
        matches!(newer_error, AppError::Database(message) if message.contains("newer version"))
    );
}

#[test]
fn folder_crud_and_cycle_validation() {
    let (service, _) = memory_service();

    let root = service
        .create_folder(folder_input("  Core Network  ", None))
        .expect("root folder should be created");
    assert_eq!(root.name, "Core Network");
    assert!(root.parent_id.is_none());

    let child = service
        .create_folder(folder_input("OLT — Central Office", Some(&root.id)))
        .expect("child folder should be created");
    assert_eq!(child.parent_id.as_deref(), Some(root.id.as_str()));

    let listed = service.list_folders().expect("folders should list");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].name, "Core Network");

    let renamed = service
        .update_folder(&child.id, folder_input("OLT · Main", Some(&root.id)))
        .expect("folder should rename");
    assert_eq!(renamed.name, "OLT · Main");
    assert_eq!(renamed.parent_id.as_deref(), Some(root.id.as_str()));

    let missing_parent = service
        .create_folder(folder_input("Orphan", Some("does-not-exist")))
        .expect_err("missing parent should fail");
    assert!(matches!(missing_parent, AppError::NotFound(_)));

    let self_parent = service
        .update_folder(&root.id, folder_input("Core Network", Some(&root.id)))
        .expect_err("self-parent should fail");
    assert!(matches!(self_parent, AppError::Validation(_)));

    let cycle = service
        .update_folder(&root.id, folder_input("Core Network", Some(&child.id)))
        .expect_err("cycle should fail");
    assert!(matches!(cycle, AppError::Validation(_)));

    let empty_name = service
        .create_folder(folder_input("   ", None))
        .expect_err("empty folder name should fail");
    assert!(matches!(empty_name, AppError::Validation(_)));

    service
        .delete_folder(&child.id)
        .expect("child folder should delete");
    assert_eq!(
        service.list_folders().expect("folders should list").len(),
        1
    );
    let missing_delete = service
        .delete_folder(&child.id)
        .expect_err("deleting a missing folder should fail");
    assert!(matches!(missing_delete, AppError::NotFound(_)));
}

#[test]
fn deleting_folder_promotes_child_folders_and_sessions() {
    let (service, _) = memory_service();
    let root = service
        .create_folder(folder_input("Root", None))
        .expect("root folder");
    let branch = service
        .create_folder(folder_input("Branch", Some(&root.id)))
        .expect("branch folder");
    let leaf = service
        .create_folder(folder_input("Leaf", Some(&branch.id)))
        .expect("leaf folder");
    let nested = service
        .create_folder(folder_input("Nested", Some(&leaf.id)))
        .expect("nested folder");

    let in_branch = service
        .create_session(session_input(
            "Branch session",
            "10.0.0.1",
            Some(&branch.id),
        ))
        .expect("branch session");
    let in_leaf = service
        .create_session(session_input("Leaf session", "10.0.0.2", Some(&leaf.id)))
        .expect("leaf session");
    let at_root = service
        .create_session(session_input("Root session", "10.0.0.3", Some(&root.id)))
        .expect("root session");

    let result = service
        .delete_folder(&branch.id)
        .expect("branch folder should delete");
    assert_eq!(result.deleted_folder_id, branch.id);
    assert_eq!(result.new_parent_id, Some(root.id.clone()));
    // Direct children of Branch are Leaf and Branch session; nested children keep their parents.
    assert_eq!(result.moved_folder_ids, vec![leaf.id.clone()]);
    assert_eq!(result.moved_session_ids, vec![in_branch.id.clone()]);

    let folders = service.list_folders().expect("folders should list");
    let leaf_after = folders
        .iter()
        .find(|folder| folder.id == leaf.id)
        .expect("leaf folder should remain");
    assert_eq!(leaf_after.parent_id.as_deref(), Some(root.id.as_str()));
    let nested_after = folders
        .iter()
        .find(|folder| folder.id == nested.id)
        .expect("nested folder should remain");
    assert_eq!(nested_after.parent_id.as_deref(), Some(leaf.id.as_str()));

    let sessions = service.list_sessions().expect("sessions should list");
    assert_eq!(sessions.len(), 3);
    let branch_session = sessions
        .iter()
        .find(|session| session.id == in_branch.id)
        .expect("branch session should remain");
    assert_eq!(branch_session.folder_id.as_deref(), Some(root.id.as_str()));
    let leaf_session = sessions
        .iter()
        .find(|session| session.id == in_leaf.id)
        .expect("leaf session should remain");
    assert_eq!(leaf_session.folder_id.as_deref(), Some(leaf.id.as_str()));
    let root_session = sessions
        .iter()
        .find(|session| session.id == at_root.id)
        .expect("root session should remain");
    assert_eq!(root_session.folder_id.as_deref(), Some(root.id.as_str()));

    // Deleting Leaf promotes Nested and its session to Root.
    let result = service
        .delete_folder(&leaf.id)
        .expect("leaf folder should delete");
    assert_eq!(result.new_parent_id, Some(root.id.clone()));
    assert_eq!(result.moved_folder_ids, vec![nested.id.clone()]);
    assert_eq!(result.moved_session_ids, vec![in_leaf.id.clone()]);
    let leaf_session = service
        .list_sessions()
        .expect("sessions should list")
        .into_iter()
        .find(|session| session.id == in_leaf.id)
        .expect("leaf session should remain");
    assert_eq!(leaf_session.folder_id.as_deref(), Some(root.id.as_str()));
}

#[test]
fn session_crud_validation_and_duplicate_names() {
    let (service, _) = memory_service();
    let folder = service
        .create_folder(folder_input("Routers", None))
        .expect("folder should be created");

    let mut input = session_input("  Core Router 01  ", " 10.10.0.1 ", Some(&folder.id));
    input.port = 23;
    input.username = Some("  admin  ".to_string());
    input.terminal_type = Some("vt100".to_string());
    input.timeout_seconds = Some(45);
    let created = service
        .create_session(input)
        .expect("session should be created");
    assert_eq!(created.name, "Core Router 01");
    assert_eq!(created.host, "10.10.0.1");
    assert_eq!(created.port, 23);
    assert_eq!(created.protocol, "telnet");
    assert_eq!(created.username.as_deref(), Some("admin"));
    assert_eq!(created.terminal_type, "vt100");
    assert_eq!(created.timeout_seconds, 45);
    assert_eq!(created.folder_id.as_deref(), Some(folder.id.as_str()));
    assert!(!created.has_credential);
    assert!(!created.created_at.is_empty());

    let duplicate = service
        .create_session(session_input("core router 01", "10.10.0.2", None))
        .expect_err("duplicate name should be rejected case-insensitively");
    assert!(matches!(duplicate, AppError::Conflict(_)));

    let mut update = session_input("Core Router 01", "10.10.0.2", None);
    update.port = 2323;
    update.username = None;
    // Omitting terminal_type/timeout preserves stored values on update.
    let updated = service
        .update_session(&created.id, update.clone())
        .expect("session should update");
    assert_eq!(updated.host, "10.10.0.2");
    assert_eq!(updated.port, 2323);
    assert!(updated.username.is_none());
    assert!(updated.folder_id.is_none());
    assert_eq!(updated.terminal_type, "vt100");
    assert_eq!(updated.timeout_seconds, 45);

    let other = service
        .create_session(session_input("Core Switch 01", "10.10.0.3", None))
        .expect("second session");
    let mut duplicate_update = update.clone();
    duplicate_update.name = "Core Switch 01".to_string();
    let conflict = service
        .update_session(&created.id, duplicate_update)
        .expect_err("renaming to an existing name should fail");
    assert!(matches!(conflict, AppError::Conflict(_)));

    // Updating a session with its own name unchanged is allowed.
    let mut same_name = update;
    same_name.host = "10.10.0.9".to_string();
    service
        .update_session(&created.id, same_name)
        .expect("unchanged name should be allowed");

    let mut invalid_port = session_input("Bad Port", "10.0.0.1", None);
    invalid_port.port = 0;
    assert!(matches!(
        service.create_session(invalid_port).err(),
        Some(AppError::Validation(_))
    ));
    let mut invalid_port_high = session_input("Bad Port High", "10.0.0.1", None);
    invalid_port_high.port = 70000;
    assert!(matches!(
        service.create_session(invalid_port_high).err(),
        Some(AppError::Validation(_))
    ));
    let mut invalid_host = session_input("Bad Host", "10.0.0.1 extra", None);
    invalid_host.host = "10.0.0.1 extra".to_string();
    assert!(matches!(
        service.create_session(invalid_host).err(),
        Some(AppError::Validation(_))
    ));
    let mut invalid_protocol = session_input("Bad Protocol", "10.0.0.1", None);
    invalid_protocol.protocol = Some("ssh".to_string());
    assert!(matches!(
        service.create_session(invalid_protocol).err(),
        Some(AppError::Validation(_))
    ));
    let mut invalid_timeout = session_input("Bad Timeout", "10.0.0.1", None);
    invalid_timeout.timeout_seconds = Some(3601);
    assert!(matches!(
        service.create_session(invalid_timeout).err(),
        Some(AppError::Validation(_))
    ));
    let missing_folder = session_input("Missing Folder", "10.0.0.1", Some("missing-folder"));
    assert!(matches!(
        service.create_session(missing_folder).err(),
        Some(AppError::NotFound(_))
    ));

    service
        .delete_session(&created.id)
        .expect("session should delete");
    let sessions = service.list_sessions().expect("sessions should list");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, other.id);
    assert!(matches!(
        service.delete_session(&created.id).err(),
        Some(AppError::NotFound(_))
    ));
    assert!(matches!(
        service
            .update_session("missing", session_input("X", "10.0.0.1", None))
            .err(),
        Some(AppError::NotFound(_))
    ));
}

#[test]
fn moving_sessions_validates_folder_references() {
    let (service, _) = memory_service();
    let folder_a = service
        .create_folder(folder_input("A", None))
        .expect("folder A");
    let folder_b = service
        .create_folder(folder_input("B", None))
        .expect("folder B");
    let session = service
        .create_session(session_input("Move me", "10.0.0.5", Some(&folder_a.id)))
        .expect("session should be created");

    let moved = service
        .move_session(&session.id, Some(folder_b.id.clone()))
        .expect("session should move");
    assert_eq!(moved.folder_id.as_deref(), Some(folder_b.id.as_str()));

    let to_root = service
        .move_session(&session.id, None)
        .expect("session should move to root");
    assert!(to_root.folder_id.is_none());

    let invalid = service
        .move_session(&session.id, Some("missing-folder".to_string()))
        .expect_err("moving to missing folder should fail");
    assert!(matches!(invalid, AppError::NotFound(_)));
    let unchanged = service
        .list_sessions()
        .expect("sessions should list")
        .into_iter()
        .find(|item| item.id == session.id)
        .expect("session should still exist");
    assert!(unchanged.folder_id.is_none());

    assert!(matches!(
        service
            .move_session("missing-session", Some(folder_a.id.clone()))
            .err(),
        Some(AppError::NotFound(_))
    ));
}

#[test]
fn settings_roundtrip_and_validation() {
    let (service, _) = memory_service();
    let defaults = service.get_app_settings().expect("defaults should load");
    assert!(defaults.theme.is_none());
    assert!(defaults.terminal_font_size.is_none());
    assert!(defaults.ui_scale.is_none());
    assert!(defaults.terminal_font_family.is_none());
    assert!(defaults.terminal_font_weight.is_none());
    assert!(defaults.terminal_line_height.is_none());
    assert!(defaults.terminal_ligatures.is_none());
    assert!(defaults.semantic_highlighting.is_none());
    assert!(defaults.automatic_update_checks.is_none());

    let updated = service
        .update_app_settings(AppSettingsPatch {
            theme: Some("light".to_string()),
            terminal_font_size: Some(15),
            ui_scale: Some(125),
            terminal_font_family: Some("jetbrains-mono".to_string()),
            terminal_font_weight: Some(500),
            terminal_line_height: Some(1.35),
            terminal_ligatures: Some(true),
            semantic_highlighting: Some(true),
            automatic_update_checks: Some(false),
        })
        .expect("settings should update");
    assert_eq!(updated.theme.as_deref(), Some("kordexa-light"));
    assert_eq!(updated.terminal_font_size, Some(15));
    assert_eq!(updated.ui_scale, Some(125));
    assert_eq!(
        updated.terminal_font_family.as_deref(),
        Some("jetbrains-mono")
    );
    assert_eq!(updated.terminal_font_weight, Some(500));
    assert_eq!(updated.terminal_line_height, Some(1.35));
    assert_eq!(updated.terminal_ligatures, Some(true));
    assert_eq!(updated.semantic_highlighting, Some(true));
    assert_eq!(updated.automatic_update_checks, Some(false));

    let partial = service
        .update_app_settings(AppSettingsPatch {
            terminal_font_size: Some(17),
            ..Default::default()
        })
        .expect("partial settings should update");
    assert_eq!(partial.theme.as_deref(), Some("kordexa-light"));
    assert_eq!(partial.terminal_font_size, Some(17));
    assert_eq!(partial.ui_scale, Some(125));
    assert_eq!(
        partial.terminal_font_family.as_deref(),
        Some("jetbrains-mono")
    );
    assert_eq!(partial.terminal_ligatures, Some(true));
    assert_eq!(partial.semantic_highlighting, Some(true));
    assert_eq!(partial.automatic_update_checks, Some(false));

    let invalid_theme = service
        .update_app_settings(AppSettingsPatch {
            theme: Some("neon".to_string()),
            ..Default::default()
        })
        .expect_err("invalid theme should fail");
    assert!(matches!(invalid_theme, AppError::Validation(_)));

    let invalid_font = service
        .update_app_settings(AppSettingsPatch {
            terminal_font_size: Some(21),
            ..Default::default()
        })
        .expect_err("invalid font size should fail");
    assert!(matches!(invalid_font, AppError::Validation(_)));

    let invalid_scale = service
        .update_app_settings(AppSettingsPatch {
            ui_scale: Some(250),
            ..Default::default()
        })
        .expect_err("invalid display scale should fail");
    assert!(matches!(invalid_scale, AppError::Validation(_)));

    let invalid_family = service
        .update_app_settings(AppSettingsPatch {
            terminal_font_family: Some("comic-sans".to_string()),
            ..Default::default()
        })
        .expect_err("invalid font family should fail");
    assert!(matches!(invalid_family, AppError::Validation(_)));

    let invalid_weight = service
        .update_app_settings(AppSettingsPatch {
            terminal_font_weight: Some(450),
            ..Default::default()
        })
        .expect_err("invalid font weight should fail");
    assert!(matches!(invalid_weight, AppError::Validation(_)));

    let invalid_line_height = service
        .update_app_settings(AppSettingsPatch {
            terminal_line_height: Some(2.5),
            ..Default::default()
        })
        .expect_err("invalid line height should fail");
    assert!(matches!(invalid_line_height, AppError::Validation(_)));

    let unchanged = service.get_app_settings().expect("settings should load");
    assert_eq!(unchanged.theme.as_deref(), Some("kordexa-light"));
    assert_eq!(unchanged.terminal_font_size, Some(17));
    assert_eq!(unchanged.ui_scale, Some(125));
    assert_eq!(
        unchanged.terminal_font_family.as_deref(),
        Some("jetbrains-mono")
    );
    assert_eq!(unchanged.terminal_font_weight, Some(500));
    assert_eq!(unchanged.terminal_line_height, Some(1.35));
    assert_eq!(unchanged.terminal_ligatures, Some(true));
    assert_eq!(unchanged.semantic_highlighting, Some(true));
    assert_eq!(unchanged.automatic_update_checks, Some(false));

    let palette = service
        .update_app_settings(AppSettingsPatch {
            theme: Some("high-contrast".to_string()),
            ..Default::default()
        })
        .expect("high contrast theme should be accepted");
    assert_eq!(palette.theme.as_deref(), Some("high-contrast"));
    let classic = service
        .update_app_settings(AppSettingsPatch {
            theme: Some("classic-terminal".to_string()),
            ..Default::default()
        })
        .expect("classic terminal theme should be accepted");
    assert_eq!(classic.theme.as_deref(), Some("classic-terminal"));
}

#[test]
fn data_persists_across_database_reopen() {
    let dir = tempdir().expect("temp directory should be created");
    let path = dir.path().join("app-data").join("kordexa.db");
    let store = Arc::new(MemoryCredentialStore::default());
    let secret = "Persisted-Secret-9417";

    let (folder_id, session_id) = {
        let service = file_service(&path, store.clone());
        let folder = service
            .create_folder(folder_input("Persistent folder", None))
            .expect("folder should be created");
        let mut input = session_input("Persistent session", "192.0.2.10", Some(&folder.id));
        input.port = 2323;
        input.username = Some("operator".to_string());
        input.password = Some(secret.to_string());
        let session = service
            .create_session(input)
            .expect("session should be created");
        service
            .update_app_settings(AppSettingsPatch {
                theme: Some("dark".to_string()),
                terminal_font_size: Some(16),
                ui_scale: Some(110),
                terminal_font_family: Some("dejavu-sans-mono".to_string()),
                terminal_font_weight: Some(600),
                terminal_line_height: Some(1.4),
                terminal_ligatures: Some(false),
                semantic_highlighting: Some(true),
                automatic_update_checks: Some(true),
            })
            .expect("settings should update");
        (folder.id, session.id)
    };

    // Verify the SQLite files never contain the password bytes.
    for entry in std::fs::read_dir(path.parent().expect("database has parent"))
        .expect("data directory should be readable")
    {
        let entry = entry.expect("directory entry should be readable");
        let bytes = std::fs::read(entry.path()).expect("database file should be readable");
        assert!(
            !bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()),
            "credential unexpectedly found in {}",
            entry.path().display()
        );
    }

    let reopened = file_service(&path, store.clone());
    let folders = reopened.list_folders().expect("folders should load");
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].id, folder_id);
    let sessions = reopened.list_sessions().expect("sessions should load");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, session_id);
    assert_eq!(sessions[0].host, "192.0.2.10");
    assert_eq!(sessions[0].port, 2323);
    assert_eq!(sessions[0].username.as_deref(), Some("operator"));
    assert_eq!(sessions[0].folder_id.as_deref(), Some(folder_id.as_str()));
    assert!(sessions[0].has_credential);
    assert_eq!(
        reopened
            .resolve_credential(&session_id)
            .expect("credential lookup should work"),
        Some(secret.to_string())
    );
    let settings = reopened.get_app_settings().expect("settings should load");
    assert_eq!(settings.theme.as_deref(), Some("kordexa-dark"));
    assert_eq!(settings.terminal_font_size, Some(16));
    assert_eq!(settings.ui_scale, Some(110));
    assert_eq!(
        settings.terminal_font_family.as_deref(),
        Some("dejavu-sans-mono")
    );
    assert_eq!(settings.terminal_font_weight, Some(600));
    assert_eq!(settings.terminal_line_height, Some(1.4));
    assert_eq!(settings.terminal_ligatures, Some(false));
    assert_eq!(settings.semantic_highlighting, Some(true));
    assert_eq!(settings.automatic_update_checks, Some(true));
}

#[test]
fn credential_lifecycle_rotation_and_cleanup() {
    let (service, store) = memory_service();
    let mut input = session_input("Credential session", "203.0.113.5", None);
    input.password = Some("first-secret".to_string());
    let created = service
        .create_session(input)
        .expect("session with credential should be created");
    assert!(created.has_credential);
    let first_reference = created
        .credential_reference
        .clone()
        .expect("credential reference should be stored");
    assert_eq!(store.snapshot().len(), 1);
    assert_eq!(
        store.snapshot().get(&first_reference).map(String::as_str),
        Some("first-secret")
    );
    assert_eq!(
        service
            .resolve_credential(&created.id)
            .expect("credential should resolve"),
        Some("first-secret".to_string())
    );
    let serialized = serde_json::to_string(&created).expect("session should serialize");
    assert!(!serialized.contains("first-secret"));
    assert!(!serialized.contains(&first_reference));
    assert!(serialized.contains("\"hasCredential\":true"));

    // Editing unrelated fields without a password keeps the credential.
    let mut edit = session_input("Credential session renamed", "203.0.113.6", None);
    edit.host = "203.0.113.6".to_string();
    let edited = service
        .update_session(&created.id, edit)
        .expect("session should update");
    assert!(edited.has_credential);
    assert_eq!(
        edited.credential_reference.as_deref(),
        Some(first_reference.as_str())
    );
    assert_eq!(store.snapshot().len(), 1);

    // Setting a new password rotates the reference and removes the old secret.
    let mut rotate = session_input("Credential session renamed", "203.0.113.6", None);
    rotate.password = Some("second-secret".to_string());
    let rotated = service
        .update_session(&created.id, rotate)
        .expect("password should rotate");
    let second_reference = rotated
        .credential_reference
        .clone()
        .expect("new reference should exist");
    assert_ne!(first_reference, second_reference);
    assert_eq!(store.snapshot().len(), 1);
    assert!(!store.snapshot().contains_key(&first_reference));
    assert_eq!(
        store.snapshot().get(&second_reference).map(String::as_str),
        Some("second-secret")
    );

    // Conflicting clear + new password is rejected before changing anything.
    let mut conflicting = session_input("Credential session renamed", "203.0.113.6", None);
    conflicting.password = Some("third-secret".to_string());
    conflicting.clear_credential = Some(true);
    assert!(matches!(
        service.update_session(&created.id, conflicting).err(),
        Some(AppError::Validation(_))
    ));
    assert_eq!(store.snapshot().len(), 1);
    assert_eq!(
        service
            .resolve_credential(&created.id)
            .expect("credential should still resolve"),
        Some("second-secret".to_string())
    );

    // Clearing the credential removes both reference and OS entry.
    let mut clear = session_input("Credential session renamed", "203.0.113.6", None);
    clear.clear_credential = Some(true);
    let cleared = service
        .update_session(&created.id, clear)
        .expect("credential should clear");
    assert!(!cleared.has_credential);
    assert!(cleared.credential_reference.is_none());
    assert!(store.snapshot().is_empty());
    assert!(service
        .resolve_credential(&created.id)
        .expect("missing credential should be graceful")
        .is_none());

    // Explicit credential commands validate and store only safe references.
    assert!(matches!(
        service
            .set_session_credential(SetCredentialInput {
                session_id: created.id.clone(),
                secret: String::new(),
            })
            .err(),
        Some(AppError::Validation(_))
    ));
    let with_credential = service
        .set_session_credential(SetCredentialInput {
            session_id: created.id.clone(),
            secret: "explicit-secret".to_string(),
        })
        .expect("credential should set");
    assert!(with_credential.has_credential);
    assert_eq!(store.snapshot().len(), 1);

    // A missing OS entry is returned as None rather than an error.
    let reference = with_credential
        .credential_reference
        .clone()
        .expect("reference should exist");
    store
        .delete_secret(&reference)
        .expect("test cleanup should succeed");
    assert!(service
        .resolve_credential(&created.id)
        .expect("missing OS credential should be graceful")
        .is_none());

    service
        .delete_session_credential(&created.id)
        .expect("credential deletion should work without an OS entry");
    assert!(store.snapshot().is_empty());

    service
        .set_session_credential(SetCredentialInput {
            session_id: created.id.clone(),
            secret: "last-secret".to_string(),
        })
        .expect("credential should set again");
    assert_eq!(store.snapshot().len(), 1);
    service
        .delete_session(&created.id)
        .expect("session deletion should clean credential");
    assert!(store.snapshot().is_empty());
}

#[test]
fn credential_store_failure_never_falls_back_or_mutates_data() {
    let db = Database::open_in_memory().expect("in-memory database should open");
    let service = KordexaService::new(db, Arc::new(FailingCredentialStore));

    let mut input = session_input("No fallback", "198.51.100.1", None);
    input.password = Some("must-not-be-stored".to_string());
    let error = service
        .create_session(input)
        .expect_err("credential failure should surface");
    assert!(matches!(error, AppError::Credential(_)));
    assert!(service
        .list_sessions()
        .expect("sessions should list")
        .is_empty());

    // Other session fields remain usable without a credential.
    let created = service
        .create_session(session_input("No credential", "198.51.100.2", None))
        .expect("session without credential should work");
    assert!(!created.has_credential);

    let mut update = session_input("No credential updated", "198.51.100.3", None);
    update.password = Some("must-not-be-stored".to_string());
    let error = service
        .update_session(&created.id, update)
        .expect_err("credential failure on update should surface");
    assert!(matches!(error, AppError::Credential(_)));

    let unchanged = service
        .list_sessions()
        .expect("sessions should list")
        .into_iter()
        .find(|session| session.id == created.id)
        .expect("session should exist");
    assert_eq!(unchanged.name, "No credential");
    assert_eq!(unchanged.host, "198.51.100.2");
    assert!(!unchanged.has_credential);

    let explicit_error = service
        .set_session_credential(SetCredentialInput {
            session_id: created.id.clone(),
            secret: "must-not-be-stored".to_string(),
        })
        .expect_err("explicit credential failure should surface");
    assert!(matches!(explicit_error, AppError::Credential(_)));
}

#[test]
fn debug_output_and_errors_redact_secrets() {
    let mut input = session_input("Debug", "192.0.2.1", None);
    input.password = Some("super-secret-value".to_string());
    let debug = format!("{input:?}");
    assert!(!debug.contains("super-secret-value"));
    assert!(debug.contains("[redacted]"));

    let credential = SetCredentialInput {
        session_id: "session-id".to_string(),
        secret: "another-secret".to_string(),
    };
    let debug = format!("{credential:?}");
    assert!(!debug.contains("another-secret"));
    assert!(debug.contains("[redacted]"));

    let validation_error =
        AppError::Validation("Password must be at most 1024 characters.".to_string());
    assert!(!validation_error.to_string().contains("super-secret-value"));
}

#[test]
fn folder_delete_transaction_rolls_back_when_database_write_fails() {
    let db = Database::open_in_memory().expect("in-memory database should open");
    db.with_conn(|connection| {
        connection.execute_batch(
            "CREATE TRIGGER fail_blocked_folder_delete
             BEFORE DELETE ON folders
             WHEN old.name = 'Blocked'
             BEGIN
                 SELECT RAISE(ABORT, 'forced delete failure');
             END;",
        )?;
        Ok(())
    })
    .expect("test trigger should be created");
    let store = Arc::new(MemoryCredentialStore::default());
    let service = KordexaService::new(db, store);

    let blocked = service
        .create_folder(folder_input("Blocked", None))
        .expect("folder should be created");
    let child = service
        .create_folder(folder_input("Child", Some(&blocked.id)))
        .expect("child folder should be created");
    let session = service
        .create_session(session_input(
            "Inside blocked",
            "192.0.2.44",
            Some(&blocked.id),
        ))
        .expect("session should be created");

    let error = service
        .delete_folder(&blocked.id)
        .expect_err("forced database failure should abort folder deletion");
    assert!(matches!(error, AppError::Database(_)));

    // Everything done earlier in the transaction (promotions) must be rolled back.
    let folders = service.list_folders().expect("folders should list");
    assert_eq!(folders.len(), 2);
    let blocked_after = folders
        .iter()
        .find(|folder| folder.id == blocked.id)
        .expect("blocked folder should still exist");
    assert_eq!(blocked_after.name, "Blocked");
    let child_after = folders
        .iter()
        .find(|folder| folder.id == child.id)
        .expect("child folder should still exist");
    assert_eq!(child_after.parent_id.as_deref(), Some(blocked.id.as_str()));
    let session_after = service
        .list_sessions()
        .expect("sessions should list")
        .into_iter()
        .find(|item| item.id == session.id)
        .expect("session should still exist");
    assert_eq!(
        session_after.folder_id.as_deref(),
        Some(blocked.id.as_str())
    );
}

#[test]
fn tacacs_button_file_import_uses_keyring_and_skips_existing_labels() {
    use crate::tacacs::button_file::{import_tacacs_credentials, parse_tacacs_button_file};
    use crate::tacacs::list_tacacs_credentials;

    let (service, store) = memory_service();
    let content = "Z:\"Default\"=00000002\n SEND,enable\\nfixture-secret\\n,First,,,0,1,\n SEND,fixture-user\\nfixture-pass\\n,Second,,,0,2,\n";
    let parsed = parse_tacacs_button_file(content, None).expect("file should parse");

    let result = service
        .with_db_and_credentials(|connection, credentials| {
            import_tacacs_credentials(connection, credentials, &parsed)
        })
        .expect("import should succeed");
    assert_eq!(result.imported, 2);
    assert_eq!(result.skipped, 0);

    let entries = service
        .with_db_and_credentials(|connection, _| list_tacacs_credentials(connection))
        .expect("entries should list");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "First");
    assert_eq!(entries[0].icon_color, "blue");
    assert_eq!(entries[0].button_bar, "Default");
    assert!(entries[0].has_password);
    assert!(entries[0].sync_enabled);
    assert_eq!(entries[0].sort_order, 0);
    assert_eq!(entries[1].name, "Second");
    assert_eq!(entries[1].icon_color, "red");
    assert_eq!(entries[1].sort_order, 1);

    let secrets = store.snapshot();
    assert_eq!(secrets.len(), 2);
    assert!(secrets
        .values()
        .any(|value| value == "enable\\nfixture-secret\\n"));
    assert!(secrets
        .values()
        .any(|value| value == "fixture-user\\nfixture-pass\\n"));

    // The Edit TACACS dialog can load the imported Send String explicitly,
    // while ordinary list serialization remains secret-free.
    let edit_secret = service
        .with_db_and_credentials(|connection, credentials| {
            crate::tacacs::get_tacacs_send_string(connection, credentials, &entries[0].id)
        })
        .expect("edit lookup should succeed");
    assert_eq!(edit_secret.as_deref(), Some("enable\\nfixture-secret\\n"));
    let serialized = serde_json::to_string(&entries).expect("entries should serialize");
    assert!(!serialized.contains("fixture-secret"));
    assert!(!serialized.contains("fixture-pass"));

    // Re-importing the same file skips existing labels instead of failing.
    let repeat = service
        .with_db_and_credentials(|connection, credentials| {
            import_tacacs_credentials(connection, credentials, &parsed)
        })
        .expect("repeat import should succeed");
    assert_eq!(repeat.imported, 0);
    assert_eq!(repeat.skipped, 2);
    assert_eq!(repeat.warnings.len(), 2);
    assert!(!repeat.warnings.join(" ").contains("fixture-secret"));
    assert_eq!(store.snapshot().len(), 2);
}

#[test]
fn tacacs_double_escaped_import_is_normalized_before_keyring_storage() {
    use crate::tacacs::button_file::{import_tacacs_credentials, parse_tacacs_button_file};
    use crate::tacacs::list_tacacs_credentials;

    let (service, store) = memory_service();
    let content = "Z:\"Default\"=1\n SEND,enable\\\\nwsn@#$0lt$#@\\\\n,Double,,,0,0,\n";
    let parsed = parse_tacacs_button_file(content, None).expect("file should parse");
    let result = service
        .with_db_and_credentials(|connection, credentials| {
            import_tacacs_credentials(connection, credentials, &parsed)
        })
        .expect("import should succeed");
    assert_eq!(result.imported, 1);

    assert!(store
        .snapshot()
        .values()
        .any(|value| value == "enable\\nwsn@#$0lt$#@\\n"));
    assert!(!store
        .snapshot()
        .values()
        .any(|value| value.contains("\\\\n")));

    let entries = service
        .with_db_and_credentials(|connection, _| list_tacacs_credentials(connection))
        .expect("entries should list");
    let edit_secret = service
        .with_db_and_credentials(|connection, credentials| {
            crate::tacacs::get_tacacs_send_string(connection, credentials, &entries[0].id)
        })
        .expect("edit lookup should succeed");
    assert_eq!(edit_secret.as_deref(), Some("enable\\nwsn@#$0lt$#@\\n"));
}

#[test]
fn tacacs_button_file_import_fails_cleanly_without_keyring_or_rows() {
    use crate::tacacs::button_file::{import_tacacs_credentials, parse_tacacs_button_file};
    use crate::tacacs::list_tacacs_credentials;

    let db = Database::open_in_memory().expect("in-memory database should open");
    let service = KordexaService::new(db, Arc::new(FailingCredentialStore));
    let parsed = parse_tacacs_button_file(
        "Z:\"Default\"=1\nSEND,enable\\nsecret\\n,Blocked,,,0,0,\n",
        None,
    )
    .expect("file should parse");

    let error = service
        .with_db_and_credentials(|connection, credentials| {
            import_tacacs_credentials(connection, credentials, &parsed)
        })
        .expect_err("keyring failure should surface");
    assert!(matches!(error, AppError::Credential(_)));

    let entries = service
        .with_db_and_credentials(|connection, _| list_tacacs_credentials(connection))
        .expect("entries should list");
    assert!(entries.is_empty());
}
