use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use rusqlite::backup::Backup as SqliteBackup;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, MAIN_DB};
use serde::{Deserialize, Serialize};

use crate::credentials::{BulkCredentialCleanup, CredentialStore};
use crate::database::migrations::{self, MIGRATIONS};
use crate::database::Database;
use crate::error::AppError;
use crate::sync;
use crate::sync::crypto::group_secret_ref;

const LAST_BACKUP_AT_KEY: &str = "last_backup_at";
const LAST_BACKUP_PATH_KEY: &str = "last_backup_path";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataManagementOverview {
    pub data_directory: String,
    pub database_path: String,
    pub database_size_bytes: u64,
    pub database_wal_size_bytes: u64,
    pub session_count: u64,
    pub folder_count: u64,
    pub tacacs_credential_count: u64,
    pub last_backup_at: Option<String>,
    pub last_backup_path: Option<String>,
    pub database_status: String,
    pub database_status_detail: String,
    pub schema_version: i64,
    pub journal_mode: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkOperationResult {
    pub deleted_sessions: u64,
    pub deleted_folders: u64,
    pub moved_sessions: u64,
    pub deleted_credentials: u64,
    pub credential_cleanup_failed: u64,
    pub deleted_session_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub created_at: String,
    pub integrity_verified: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored_from: String,
    pub safety_backup_path: String,
    pub session_count: u64,
    pub folder_count: u64,
    pub tacacs_credential_count: u64,
    pub schema_version: i64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupInput {
    pub path: String,
    pub confirmed: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetApplicationDataInput {
    pub confirmation: String,
    pub second_confirmed: bool,
}

impl std::fmt::Debug for ResetApplicationDataInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResetApplicationDataInput")
            .field("confirmation_len", &self.confirmation.len())
            .field("second_confirmed", &self.second_confirmed)
            .finish()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialCleanupReport {
    pub deleted: u64,
    pub failed: u64,
    pub complete: bool,
    pub manual_cleanup_required: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetResult {
    pub deleted_sessions: u64,
    pub deleted_folders: u64,
    pub deleted_tacacs_credentials: u64,
    pub deleted_sync_groups: u64,
    pub cleared_settings: u64,
    pub removed_backup_files: u64,
    pub database_reinitialized: bool,
    pub webview_data_cleared: bool,
    pub credential_cleanup: CredentialCleanupReport,
    pub warnings: Vec<String>,
}

/// Computes the safe overview payload shown in Data Management.
pub fn overview(db: &Database) -> Result<DataManagementOverview, AppError> {
    let Some(live_path) = db.path() else {
        return overview_without_files(db);
    };
    let data_directory = db
        .data_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let database_path = live_path.display().to_string();
    let database_size_bytes = file_size(live_path);
    let mut wal_path = live_path.as_os_str().to_os_string();
    wal_path.push("-wal");
    let database_wal_size_bytes = file_size(Path::new(&wal_path));

    let (
        session_count,
        folder_count,
        tacacs_credential_count,
        last_backup_at,
        last_backup_path,
        integrity,
        journal_mode,
        schema_version,
    ) = read_overview_data(db)?;

    Ok(build_overview(
        data_directory,
        database_path,
        database_size_bytes,
        database_wal_size_bytes,
        session_count,
        folder_count,
        tacacs_credential_count,
        last_backup_at,
        last_backup_path,
        integrity,
        journal_mode,
        schema_version,
    ))
}

fn overview_without_files(db: &Database) -> Result<DataManagementOverview, AppError> {
    let (
        session_count,
        folder_count,
        tacacs_credential_count,
        last_backup_at,
        last_backup_path,
        integrity,
        journal_mode,
        schema_version,
    ) = read_overview_data(db)?;
    Ok(build_overview(
        "In-memory database (not persisted)".to_string(),
        ":memory:".to_string(),
        0,
        0,
        session_count,
        folder_count,
        tacacs_credential_count,
        last_backup_at,
        last_backup_path,
        integrity,
        journal_mode,
        schema_version,
    ))
}

#[allow(clippy::too_many_arguments)]
fn build_overview(
    data_directory: String,
    database_path: String,
    database_size_bytes: u64,
    database_wal_size_bytes: u64,
    session_count: u64,
    folder_count: u64,
    tacacs_credential_count: u64,
    last_backup_at: Option<String>,
    last_backup_path: Option<String>,
    integrity: String,
    journal_mode: String,
    schema_version: i64,
) -> DataManagementOverview {
    let healthy = integrity.eq_ignore_ascii_case("ok");
    DataManagementOverview {
        data_directory,
        database_path,
        database_size_bytes,
        database_wal_size_bytes,
        session_count,
        folder_count,
        tacacs_credential_count,
        last_backup_at,
        last_backup_path,
        database_status: if healthy {
            "healthy".to_string()
        } else {
            "needsAttention".to_string()
        },
        database_status_detail: if healthy {
            format!(
                "SQLite online · {} journal mode · schema v{}",
                journal_mode.to_ascii_uppercase(),
                schema_version
            )
        } else {
            format!("SQLite integrity check reported: {integrity}")
        },
        schema_version,
        journal_mode,
    }
}

type OverviewData = (
    u64,
    u64,
    u64,
    Option<String>,
    Option<String>,
    String,
    String,
    i64,
);

fn read_overview_data(db: &Database) -> Result<OverviewData, AppError> {
    db.with_conn(|connection| {
        Ok((
            count_rows(connection, "sessions")?,
            count_rows(connection, "folders")?,
            count_rows(connection, "tacacs_credentials")?,
            read_setting(connection, LAST_BACKUP_AT_KEY)?,
            read_setting(connection, LAST_BACKUP_PATH_KEY)?,
            connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?,
            connection.query_row("PRAGMA journal_mode", [], |row| row.get(0))?,
            connection.query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )?,
        ))
    })
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path)
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

fn count_rows(connection: &Connection, table: &str) -> Result<u64, AppError> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let count: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    Ok(count.max(0) as u64)
}

fn read_setting(connection: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?)
}

fn write_setting(connection: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    connection.execute(
        "INSERT INTO settings (key, value, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at",
        params![key, value],
    )?;
    Ok(())
}

pub fn backup_timestamp(db: &Database) -> Result<String, AppError> {
    db.with_conn(|connection| {
        Ok(
            connection.query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now')", [], |row| {
                row.get(0)
            })?,
        )
    })
}

type TombstoneRecord = (String, String, Option<String>);

fn record_tombstones(
    connection: &Connection,
    records: &[TombstoneRecord],
    record_type: &str,
    warnings: &mut Vec<String>,
) {
    let mut failed = 0usize;
    for (group_id, record_id, parent_id) in records {
        if sync::record_tombstone(
            connection,
            group_id,
            record_id,
            record_type,
            parent_id.as_deref(),
        )
        .is_err()
        {
            failed += 1;
        }
    }
    if failed > 0 {
        warnings.push(format!(
            "Could not record {failed} sync deletion marker(s) for shared {record_type} records. Synchronization may not reflect this deletion until you have permission to edit shared records."
        ));
    }
}

fn cleanup_credential_references(
    db: &Database,
    credentials: &dyn CredentialStore,
    candidates: BTreeSet<String>,
    warnings: &mut Vec<String>,
) -> Result<(u64, u64), AppError> {
    if candidates.is_empty() {
        return Ok((0, 0));
    }
    let remaining: HashSet<String> = db.with_conn(|connection| {
        let mut statement = connection.prepare(
            "SELECT credential_reference FROM sessions WHERE credential_reference IS NOT NULL
             UNION
             SELECT credential_reference FROM tacacs_credentials WHERE credential_reference IS NOT NULL",
        )?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut references = HashSet::new();
        for row in rows {
            references.insert(row?);
        }
        Ok(references)
    })?;

    let mut deleted = 0u64;
    let mut failed = 0u64;
    for reference in candidates {
        if remaining.contains(&reference) {
            continue;
        }
        match credentials.delete_secret(&reference) {
            Ok(()) => deleted += 1,
            Err(_) => failed += 1,
        }
    }
    if failed > 0 {
        warnings.push(format!(
            "{failed} saved credential entr{} could not be removed from the OS credential manager and may still be stored there. Remove any remaining entries for Kordexa manually.",
            if failed == 1 { "y" } else { "ies" }
        ));
    }
    Ok((deleted, failed))
}

struct SessionDeletionData {
    ids: Vec<String>,
    credential_references: BTreeSet<String>,
    shared: Vec<TombstoneRecord>,
}

fn collect_sessions_for_delete(connection: &Connection) -> Result<SessionDeletionData, AppError> {
    let mut ids = Vec::new();
    let mut credential_references = BTreeSet::new();
    let mut shared = Vec::new();
    {
        let mut statement = connection.prepare(
            "SELECT id, credential_reference, scope, sync_group_id
             FROM sessions ORDER BY id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        for row in rows {
            let (id, credential_reference, scope, sync_group_id) = row?;
            if let Some(reference) = credential_reference {
                if !reference.is_empty() {
                    credential_references.insert(reference);
                }
            }
            if scope == "shared" {
                if let Some(group_id) = sync_group_id {
                    shared.push((group_id, id.clone(), None));
                }
            }
            ids.push(id);
        }
    }
    Ok(SessionDeletionData {
        ids,
        credential_references,
        shared,
    })
}

struct FolderRow {
    parent_id: Option<String>,
    scope: String,
    group_id: Option<String>,
}

fn collect_folders(connection: &Connection) -> Result<HashMap<String, FolderRow>, AppError> {
    let mut folders = HashMap::new();
    let mut statement = connection
        .prepare("SELECT id, parent_id, scope, sync_group_id FROM folders ORDER BY id")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    for row in rows {
        let (id, parent_id, scope, group_id) = row?;
        folders.insert(
            id,
            FolderRow {
                parent_id,
                scope,
                group_id,
            },
        );
    }
    Ok(folders)
}

fn shared_folder_tombstones(folders: &HashMap<String, FolderRow>) -> Vec<TombstoneRecord> {
    folders
        .iter()
        .filter_map(|(id, folder)| {
            if folder.scope != "shared" {
                return None;
            }
            folder
                .group_id
                .as_ref()
                .map(|group_id| (group_id.clone(), id.clone(), folder.parent_id.clone()))
        })
        .collect()
}

/// Deletes every saved session while preserving folders, settings, TACACS
/// credentials, sync groups, versions and audit records.
pub fn delete_all_sessions(
    db: &Database,
    credentials: &dyn CredentialStore,
) -> Result<BulkOperationResult, AppError> {
    let (data, deleted, mut warnings) = db.with_conn(|connection| {
        let transaction = connection.transaction()?;
        let data = collect_sessions_for_delete(&transaction)?;
        let mut warnings = Vec::new();
        record_tombstones(&transaction, &data.shared, "session", &mut warnings);
        let deleted = transaction.execute("DELETE FROM sessions", [])? as u64;
        transaction.commit()?;
        Ok((data, deleted, warnings))
    })?;

    let (deleted_credentials, failed) =
        cleanup_credential_references(db, credentials, data.credential_references, &mut warnings)?;
    Ok(BulkOperationResult {
        deleted_sessions: deleted,
        deleted_folders: 0,
        moved_sessions: 0,
        deleted_credentials,
        credential_cleanup_failed: failed,
        deleted_session_ids: data.ids,
        warnings,
    })
}

/// Deletes folders that contain no sessions and no child folders. Empty
/// nested folders are removed leaf-first so parents that become empty as a
/// result are also removed safely.
pub fn delete_empty_folders(db: &Database) -> Result<BulkOperationResult, AppError> {
    db.with_conn(|connection| {
        let transaction = connection.transaction()?;
        let mut folders = collect_folders(&transaction)?;
        let mut session_counts: HashMap<String, u64> = HashMap::new();
        {
            let mut statement = transaction.prepare(
                "SELECT folder_id, COUNT(*) FROM sessions
                 WHERE folder_id IS NOT NULL GROUP BY folder_id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })?;
            for row in rows {
                let (folder_id, count) = row?;
                session_counts.insert(folder_id, count);
            }
        }
        let mut child_counts: HashMap<String, u64> = HashMap::new();
        for folder in folders.values() {
            if let Some(parent_id) = folder.parent_id.as_deref() {
                *child_counts.entry(parent_id.to_string()).or_insert(0) += 1;
            }
        }

        let mut warnings = Vec::new();
        let mut deleted = 0u64;
        loop {
            let mut batch: Vec<String> = folders
                .iter()
                .filter(|(id, _)| {
                    session_counts.get(*id).copied().unwrap_or(0) == 0
                        && child_counts.get(*id).copied().unwrap_or(0) == 0
                })
                .map(|(id, _)| id.clone())
                .collect();
            if batch.is_empty() {
                break;
            }
            batch.sort();
            let mut tombstones = Vec::new();
            for id in &batch {
                if let Some(folder) = folders.get(id) {
                    if folder.scope == "shared" {
                        if let Some(group_id) = folder.group_id.as_deref() {
                            tombstones.push((
                                group_id.to_string(),
                                id.clone(),
                                folder.parent_id.clone(),
                            ));
                        }
                    }
                }
            }
            record_tombstones(&transaction, &tombstones, "folder", &mut warnings);
            for id in &batch {
                transaction.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
                if let Some(folder) = folders.remove(id) {
                    if let Some(parent_id) = folder.parent_id.as_deref() {
                        if let Some(count) = child_counts.get_mut(parent_id) {
                            *count = count.saturating_sub(1);
                        }
                    }
                }
                deleted += 1;
            }
        }
        transaction.commit()?;
        Ok(BulkOperationResult {
            deleted_folders: deleted,
            warnings,
            ..BulkOperationResult::default()
        })
    })
}

/// Deletes every folder while moving all saved sessions to the unfiled root.
pub fn delete_all_folders(db: &Database) -> Result<BulkOperationResult, AppError> {
    db.with_conn(|connection| {
        let transaction = connection.transaction()?;
        let folders = collect_folders(&transaction)?;
        let tombstones = shared_folder_tombstones(&folders);
        let mut warnings = Vec::new();
        record_tombstones(&transaction, &tombstones, "folder", &mut warnings);
        let moved = transaction.execute(
            "UPDATE sessions
             SET folder_id = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE folder_id IS NOT NULL",
            [],
        )? as u64;
        // Break parent/child links first because folder deletion is RESTRICT.
        transaction.execute("UPDATE folders SET parent_id = NULL", [])?;
        let deleted = transaction.execute("DELETE FROM folders", [])? as u64;
        transaction.commit()?;
        Ok(BulkOperationResult {
            moved_sessions: moved,
            deleted_folders: deleted,
            warnings,
            ..BulkOperationResult::default()
        })
    })
}

/// Deletes every saved session and folder while preserving settings, TACACS
/// credentials and existing synchronization metadata.
pub fn clear_all_sessions_and_folders(
    db: &Database,
    credentials: &dyn CredentialStore,
) -> Result<BulkOperationResult, AppError> {
    let (data, deleted_sessions, deleted_folders, mut warnings) = db.with_conn(|connection| {
        let transaction = connection.transaction()?;
        let data = collect_sessions_for_delete(&transaction)?;
        let folders = collect_folders(&transaction)?;
        let tombstones = shared_folder_tombstones(&folders);
        let mut warnings = Vec::new();
        record_tombstones(&transaction, &data.shared, "session", &mut warnings);
        record_tombstones(&transaction, &tombstones, "folder", &mut warnings);
        let deleted_sessions = transaction.execute("DELETE FROM sessions", [])? as u64;
        transaction.execute("UPDATE folders SET parent_id = NULL", [])?;
        let deleted_folders = transaction.execute("DELETE FROM folders", [])? as u64;
        transaction.commit()?;
        Ok((data, deleted_sessions, deleted_folders, warnings))
    })?;

    let (deleted_credentials, failed) =
        cleanup_credential_references(db, credentials, data.credential_references, &mut warnings)?;
    Ok(BulkOperationResult {
        deleted_sessions,
        deleted_folders,
        moved_sessions: 0,
        deleted_credentials,
        credential_cleanup_failed: failed,
        deleted_session_ids: data.ids,
        warnings,
    })
}

fn validate_existing_file(path: &Path) -> Result<(), AppError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(AppError::Validation(
            "The selected backup path is not a file.".to_string(),
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(AppError::Validation(
            "The selected backup file does not exist.".to_string(),
        )),
        Err(error) => Err(AppError::Io(format!(
            "Unable to inspect the selected backup file: {error}"
        ))),
    }
}

fn export_database_to_new_file(
    connection: &Connection,
    destination: &Path,
) -> Result<(), AppError> {
    if destination.exists() {
        return Err(AppError::Conflict(
            "A file already exists at the selected backup path. Choose a new file name to avoid overwriting it."
                .to_string(),
        ));
    }
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(AppError::Validation(
            "The selected backup folder does not exist.".to_string(),
        ));
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::AlreadyExists => AppError::Conflict(
                "A file already exists at the selected backup path. Choose a new file name to avoid overwriting it."
                    .to_string(),
            ),
            _ => AppError::Io(format!("Unable to create the backup file: {error}")),
        })?;
    if let Err(error) =
        connection.backup(MAIN_DB, destination, None::<fn(rusqlite::backup::Progress)>)
    {
        let _ = fs::remove_file(destination);
        return Err(AppError::Database(format!(
            "Unable to export the backup: {error}"
        )));
    }
    // The online backup copies page 1 including the WAL header flags. Convert
    // the standalone backup to rollback-journal mode so it is a single
    // self-contained file that can be moved or opened on another device.
    if let Err(error) = normalize_backup_file(destination) {
        let _ = fs::remove_file(destination);
        return Err(error);
    }
    Ok(())
}

fn normalize_backup_file(destination: &Path) -> Result<(), AppError> {
    let connection = Connection::open(destination).map_err(|error| {
        AppError::Database(format!("Unable to finalize the backup file: {error}"))
    })?;
    let mode: String = connection
        .query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))
        .map_err(|error| {
            AppError::Database(format!("Unable to finalize the backup file: {error}"))
        })?;
    if !mode.eq_ignore_ascii_case("delete") {
        return Err(AppError::Database(format!(
            "The backup file could not be switched to a portable journal mode (reported {mode})."
        )));
    }
    drop(connection);
    for suffix in ["-wal", "-shm"] {
        let mut sibling = destination.as_os_str().to_os_string();
        sibling.push(suffix);
        let sibling_path = Path::new(&sibling);
        if sibling_path.exists() {
            let _ = fs::remove_file(sibling_path);
        }
    }
    Ok(())
}

pub fn export_backup(db: &Database, destination: &Path) -> Result<BackupResult, AppError> {
    if db.path().is_none() {
        return Err(AppError::Validation(
            "Backups are only available for the persistent Kordexa database.".to_string(),
        ));
    }
    if destination.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "Choose a destination for the backup file.".to_string(),
        ));
    }
    db.with_conn(|connection| export_database_to_new_file(connection, destination))?;

    let schema_version = match validate_backup_file(destination) {
        Ok(version) => version,
        Err(error) => {
            let _ = fs::remove_file(destination);
            return Err(error);
        }
    };
    let latest_supported = MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0);
    if schema_version != latest_supported {
        let _ = fs::remove_file(destination);
        return Err(AppError::Database(
            "The exported backup did not match the current Kordexa schema.".to_string(),
        ));
    }

    let created_at: String = db.with_conn(|connection| {
        Ok(
            connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
                row.get(0)
            })?,
        )
    })?;
    let path_string = destination.to_string_lossy().to_string();
    let mut warnings = Vec::new();
    if let Err(error) = db.with_conn(|connection| {
        write_setting(connection, LAST_BACKUP_AT_KEY, &created_at)?;
        write_setting(connection, LAST_BACKUP_PATH_KEY, &path_string)?;
        Ok(())
    }) {
        warnings.push(format!(
            "The backup was created successfully, but its metadata could not be saved: {error}"
        ));
    }
    let size_bytes = file_size(destination);
    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path_string.clone());
    Ok(BackupResult {
        path: path_string,
        file_name,
        size_bytes,
        created_at,
        integrity_verified: true,
        warnings,
    })
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool, AppError> {
    let exists: Option<i64> = connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool, AppError> {
    let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn require_table(connection: &Connection, table: &str) -> Result<(), AppError> {
    if table_exists(connection, table)? {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "The selected file is not a compatible Kordexa backup (missing table “{table}”)."
        )))
    }
}

fn require_column(connection: &Connection, table: &str, column: &str) -> Result<(), AppError> {
    if column_exists(connection, table, column)? {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "The selected file is not a compatible Kordexa backup (missing column “{table}.{column}”)."
        )))
    }
}

/// Validates that a file is an intact Kordexa SQLite database with a
/// compatible migration history and required schema. Returns the schema
/// version present in the backup.
pub fn validate_backup_file(path: &Path) -> Result<i64, AppError> {
    validate_existing_file(path)?;
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        AppError::Validation(format!(
            "The selected file is not a valid SQLite database: {error}"
        ))
    })?;
    let integrity: String = connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .map_err(|error| {
            AppError::Validation(format!(
                "The selected file is not a valid Kordexa backup: {error}"
            ))
        })?;
    if !integrity.eq_ignore_ascii_case("ok") {
        return Err(AppError::Validation(format!(
            "The selected backup failed SQLite integrity validation: {integrity}"
        )));
    }
    require_table(&connection, "schema_migrations")?;
    require_table(&connection, "folders")?;
    require_table(&connection, "sessions")?;
    require_table(&connection, "settings")?;

    let latest_supported = MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0);
    let mut applied: HashMap<i64, String> = HashMap::new();
    {
        let mut statement =
            connection.prepare("SELECT version, name FROM schema_migrations ORDER BY version")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (version, name) = row?;
            applied.insert(version, name);
        }
    }
    let Some(max_version) = applied.keys().copied().max() else {
        return Err(AppError::Validation(
            "The selected file is not a Kordexa backup (no schema migration history).".to_string(),
        ));
    };
    if max_version > latest_supported {
        return Err(AppError::Validation(
            "This backup was created by a newer version of Kordexa and cannot be restored by this version."
                .to_string(),
        ));
    }
    if max_version < 1 {
        return Err(AppError::Validation(
            "The selected file is not a compatible Kordexa backup.".to_string(),
        ));
    }
    for version in 1..=max_version {
        let Some(name) = applied.get(&version) else {
            return Err(AppError::Validation(format!(
                "The selected backup has an incomplete Kordexa schema history (missing migration {version})."
            )));
        };
        let Some(expected) = MIGRATIONS
            .iter()
            .find(|migration| migration.version == version)
        else {
            return Err(AppError::Validation(
                "The selected backup has an unknown Kordexa schema migration.".to_string(),
            ));
        };
        if name != expected.name {
            return Err(AppError::Validation(format!(
                "The selected backup has an incompatible Kordexa schema migration at version {version}."
            )));
        }
    }

    for column in ["id", "name", "parent_id"] {
        require_column(&connection, "folders", column)?;
    }
    for column in [
        "id",
        "name",
        "host",
        "port",
        "protocol",
        "credential_reference",
        "folder_id",
    ] {
        require_column(&connection, "sessions", column)?;
    }
    for column in ["key", "value"] {
        require_column(&connection, "settings", column)?;
    }
    if max_version >= 2 {
        for column in [
            "emulation",
            "encoding",
            "description",
            "import_source",
            "import_metadata",
        ] {
            require_column(&connection, "sessions", column)?;
        }
    }
    if max_version >= 3 {
        for column in ["scope", "sync_group_id"] {
            require_column(&connection, "folders", column)?;
        }
        for column in ["scope", "sync_group_id", "tacacs_credential_id"] {
            require_column(&connection, "sessions", column)?;
        }
        for table in [
            "tacacs_credentials",
            "sync_groups",
            "sync_members",
            "sync_versions",
            "sync_tombstones",
            "sync_peers",
            "sync_audit_events",
            "sync_state",
        ] {
            require_table(&connection, table)?;
        }
    }
    if max_version >= 4 {
        for column in [
            "function_type",
            "icon_color",
            "button_bar",
            "disable_tooltip",
            "sort_order",
        ] {
            require_column(&connection, "tacacs_credentials", column)?;
        }
    }

    let mut foreign_key_check = connection.prepare("PRAGMA foreign_key_check")?;
    let mut rows = foreign_key_check.query([])?;
    if rows.next()?.is_some() {
        return Err(AppError::Validation(
            "The selected backup contains broken references and cannot be restored safely."
                .to_string(),
        ));
    }
    Ok(max_version)
}

fn restore_into_connection(connection: &mut Connection, source: &Path) -> Result<(), AppError> {
    let source_connection = Connection::open_with_flags(
        source,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        AppError::Validation(format!(
            "The selected backup file could not be opened: {error}"
        ))
    })?;
    {
        let backup = SqliteBackup::new_with_names(&source_connection, MAIN_DB, connection, MAIN_DB)
            .map_err(|error| {
                AppError::Database(format!("Unable to restore the backup: {error}"))
            })?;
        let mut result = backup.step(100);
        let mut busy_attempts = 0u32;
        loop {
            match result? {
                rusqlite::backup::StepResult::Done => break,
                rusqlite::backup::StepResult::More => {
                    result = backup.step(100);
                }
                rusqlite::backup::StepResult::Busy | rusqlite::backup::StepResult::Locked => {
                    busy_attempts += 1;
                    if busy_attempts >= 25 {
                        return Err(AppError::Conflict(
                            "The database is busy and the backup could not be restored safely. Close other database activity and try again."
                                .to_string(),
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    result = backup.step(100);
                }
                _ => {
                    result = backup.step(100);
                }
            }
        }
    }
    crate::database::configure_connection(connection, true)?;
    migrations::run_migrations(connection)?;
    let integrity: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if !integrity.eq_ignore_ascii_case("ok") {
        return Err(AppError::Database(format!(
            "Restored database failed integrity validation: {integrity}"
        )));
    }
    let mut check = connection.prepare("PRAGMA foreign_key_check")?;
    let mut rows = check.query([])?;
    if rows.next()?.is_some() {
        return Err(AppError::Database(
            "Restored database contains broken references.".to_string(),
        ));
    }
    Ok(())
}

fn unique_backup_path(backups_dir: &Path, prefix: &str, stamp: &str) -> PathBuf {
    let mut candidate = backups_dir.join(format!("{prefix}-{stamp}.db"));
    let mut suffix = 1u32;
    while candidate.exists() {
        candidate = backups_dir.join(format!("{prefix}-{stamp}-{suffix}.db"));
        suffix += 1;
    }
    candidate
}

#[cfg(test)]
pub fn restore_backup(
    db: &Database,
    source: &Path,
    confirmed: bool,
) -> Result<RestoreResult, AppError> {
    restore_backup_with(db, source, confirmed, || {})
}

/// Restores a validated backup and invokes `before_replace` after validation
/// and the safety backup have succeeded, immediately before the live database
/// is replaced. This lets callers close active network connections only when
/// a restore is actually about to run.
pub fn restore_backup_with<F>(
    db: &Database,
    source: &Path,
    confirmed: bool,
    before_replace: F,
) -> Result<RestoreResult, AppError>
where
    F: FnOnce(),
{
    if !confirmed {
        return Err(AppError::Validation(
            "Restoring a backup requires explicit confirmation because it replaces the current Kordexa data."
                .to_string(),
        ));
    }
    if source.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "Choose a Kordexa backup file to restore.".to_string(),
        ));
    }
    let canonical_source = fs::canonicalize(source).map_err(|error| {
        AppError::Validation(format!(
            "The selected backup file could not be opened: {error}"
        ))
    })?;
    if let Some(live_path) = db.path() {
        if let Ok(canonical_live) = fs::canonicalize(live_path) {
            if canonical_live == canonical_source {
                return Err(AppError::Validation(
                    "The selected file is already the active Kordexa database and cannot be restored over itself."
                        .to_string(),
                ));
            }
        }
    }
    validate_backup_file(&canonical_source)?;
    let data_dir = db.data_dir().ok_or_else(|| {
        AppError::Validation(
            "Restoring backups is only available for the persistent Kordexa database.".to_string(),
        )
    })?;
    let backups_dir = data_dir.join("backups");
    fs::create_dir_all(&backups_dir).map_err(|error| {
        AppError::Io(format!(
            "Unable to create the pre-restore backup directory: {error}"
        ))
    })?;
    let stamp = backup_timestamp(db)?;
    let safety_path = unique_backup_path(&backups_dir, "Kordexa-PreRestore", &stamp);

    db.with_conn(|connection| {
        export_database_to_new_file(connection, &safety_path).map_err(|error| {
            AppError::Database(format!(
                "Unable to create the pre-restore safety backup: {error}"
            ))
        })?;
        if let Err(error) = validate_backup_file(&safety_path) {
            let _ = fs::remove_file(&safety_path);
            return Err(AppError::Database(format!(
                "The pre-restore safety backup failed validation: {error}"
            )));
        }

        before_replace();

        let result: Result<(u64, u64, u64, i64), AppError> = (|| {
            restore_into_connection(connection, &canonical_source)?;
            let session_count = count_rows(connection, "sessions")?;
            let folder_count = count_rows(connection, "folders")?;
            let tacacs_credential_count = count_rows(connection, "tacacs_credentials")?;
            let schema_version: i64 = connection.query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )?;
            Ok((
                session_count,
                folder_count,
                tacacs_credential_count,
                schema_version,
            ))
        })();

        match result {
            Ok(values) => Ok(values),
            Err(error) => match restore_into_connection(connection, &safety_path) {
                Ok(()) => Err(AppError::Database(format!(
                    "Restore failed and the previous Kordexa database was rolled back automatically: {error}"
                ))),
                Err(rollback_error) => Err(AppError::Database(format!(
                    "Restore failed and automatic rollback also failed. The pre-restore safety backup is at {}. Restore error: {error}. Rollback error: {rollback_error}",
                    safety_path.display()
                ))),
            },
        }
    })
    .map(|(session_count, folder_count, tacacs_credential_count, schema_version)| RestoreResult {
        restored_from: canonical_source.to_string_lossy().to_string(),
        safety_backup_path: safety_path.to_string_lossy().to_string(),
        session_count,
        folder_count,
        tacacs_credential_count,
        schema_version,
        warnings: vec![
            "OS credential manager entries were not changed by the restore. Passwords and secrets are not included in backups, so sessions restored from another device may need their credentials entered again."
                .to_string(),
        ],
    })
}

fn count_tree_files(path: &Path) -> u64 {
    let Ok(metadata) = fs::metadata(path) else {
        return 0;
    };
    if metadata.is_file() {
        return 1;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| count_tree_files(&entry.path()))
        .sum()
}

fn cleanup_owned_keyring(
    credentials: &dyn CredentialStore,
    known_references: &BTreeSet<String>,
) -> CredentialCleanupReport {
    match credentials.delete_all_owned_secrets() {
        Ok(BulkCredentialCleanup { deleted, failed: 0 }) => CredentialCleanupReport {
            deleted,
            failed: 0,
            complete: true,
            manual_cleanup_required: false,
            message: None,
        },
        Ok(BulkCredentialCleanup { deleted, failed }) => CredentialCleanupReport {
            deleted,
            failed,
            complete: false,
            manual_cleanup_required: true,
            message: Some(format!(
                "Removed {deleted} Kordexa credential entr{}, but {failed} could not be removed from the OS credential manager. Open your OS credential manager and remove any remaining entries for “org.kordexa.desktop” manually.",
                if deleted == 1 { "y" } else { "ies" }
            )),
        },
        Err(error) => {
            let mut deleted = 0u64;
            let mut failed = 0u64;
            for reference in known_references {
                match credentials.delete_secret(reference) {
                    Ok(()) => deleted += 1,
                    Err(_) => failed += 1,
                }
            }
            CredentialCleanupReport {
                deleted,
                failed,
                complete: false,
                manual_cleanup_required: true,
                message: Some(format!(
                    "Kordexa could not safely enumerate and verify every owned credential entry ({error}). {deleted} known credential reference(s) were removed and {failed} could not be removed. Open your OS credential manager and remove any remaining entries for “org.kordexa.desktop” manually."
                )),
            }
        }
    }
}

pub fn validate_reset_input(input: &ResetApplicationDataInput) -> Result<(), AppError> {
    if input.confirmation != "DELETE" {
        return Err(AppError::Validation(
            "Type DELETE exactly to confirm resetting application data.".to_string(),
        ));
    }
    if !input.second_confirmed {
        return Err(AppError::Validation(
            "A second explicit confirmation is required before application data can be reset."
                .to_string(),
        ));
    }
    Ok(())
}

pub fn reset_application_data(
    db: &Database,
    credentials: &dyn CredentialStore,
    input: &ResetApplicationDataInput,
) -> Result<ResetResult, AppError> {
    validate_reset_input(input)?;

    let mut known_references = BTreeSet::new();
    let (deleted_sessions, deleted_folders, deleted_tacacs, deleted_groups, cleared_settings) =
        db.with_conn(|connection| {
            let deleted_sessions = count_rows(connection, "sessions")?;
            let deleted_folders = count_rows(connection, "folders")?;
            let deleted_tacacs = count_rows(connection, "tacacs_credentials")?;
            let deleted_groups = count_rows(connection, "sync_groups")?;
            let cleared_settings = count_rows(connection, "settings")?;

            {
                let mut statement = connection.prepare(
                    "SELECT credential_reference FROM sessions WHERE credential_reference IS NOT NULL
                     UNION
                     SELECT credential_reference FROM tacacs_credentials WHERE credential_reference IS NOT NULL",
                )?;
                let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
                for row in rows {
                    let reference = row?;
                    if !reference.is_empty() {
                        known_references.insert(reference);
                    }
                }
            }
            {
                let mut statement =
                    connection.prepare("SELECT id, key_version FROM sync_groups")?;
                let rows = statement.query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })?;
                for row in rows {
                    let (group_id, key_version) = row?;
                    for version in 1..=u32::try_from(key_version.max(0)).unwrap_or(0) {
                        known_references.insert(group_secret_ref(&group_id, version));
                    }
                }
            }

            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM sync_audit_events", [])?;
            transaction.execute("DELETE FROM sync_tombstones", [])?;
            transaction.execute("DELETE FROM sync_versions", [])?;
            transaction.execute("DELETE FROM sync_peers", [])?;
            transaction.execute("DELETE FROM sync_state", [])?;
            transaction.execute("DELETE FROM sync_members", [])?;
            transaction.execute("DELETE FROM sync_groups", [])?;
            transaction.execute("DELETE FROM sessions", [])?;
            transaction.execute("UPDATE folders SET parent_id = NULL", [])?;
            transaction.execute("DELETE FROM folders", [])?;
            transaction.execute("DELETE FROM tacacs_credentials", [])?;
            transaction.execute("DELETE FROM settings", [])?;
            transaction.commit()?;
            Ok((
                deleted_sessions,
                deleted_folders,
                deleted_tacacs,
                deleted_groups,
                cleared_settings,
            ))
        })?;

    let mut warnings = Vec::new();
    let mut database_reinitialized = false;
    match db.with_conn(|connection| {
        if let Err(error) = connection.execute_batch("VACUUM;") {
            return Err(AppError::Database(format!(
                "Application data was cleared, but SQLite VACUUM could not complete: {error}"
            )));
        }
        if let Err(error) = connection.query_row::<(i64, i64, i64), _, _>(
            "PRAGMA wal_checkpoint(TRUNCATE)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ) {
            return Err(AppError::Database(format!(
                "Application data was cleared, but the WAL checkpoint could not complete: {error}"
            )));
        }
        let integrity: String =
            connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if !integrity.eq_ignore_ascii_case("ok") {
            return Err(AppError::Database(format!(
                "Database integrity check after reset reported: {integrity}"
            )));
        }
        let remaining: i64 = connection.query_row(
            "SELECT (SELECT COUNT(*) FROM sessions) + (SELECT COUNT(*) FROM folders) +
                    (SELECT COUNT(*) FROM tacacs_credentials) + (SELECT COUNT(*) FROM sync_groups) +
                    (SELECT COUNT(*) FROM settings)",
            [],
            |row| row.get(0),
        )?;
        if remaining != 0 {
            return Err(AppError::Database(
                "Application data reset did not remove every persisted record.".to_string(),
            ));
        }
        Ok(())
    }) {
        Ok(()) => database_reinitialized = true,
        Err(error) => warnings.push(error.to_string()),
    }

    let credential_cleanup = cleanup_owned_keyring(credentials, &known_references);
    if let Some(message) = &credential_cleanup.message {
        warnings.push(message.clone());
    }

    let mut removed_backup_files = 0u64;
    if let Some(data_dir) = db.data_dir() {
        let backups_dir = data_dir.join("backups");
        if backups_dir.exists() {
            let file_count = count_tree_files(&backups_dir);
            match fs::remove_dir_all(&backups_dir) {
                Ok(()) => removed_backup_files = file_count,
                Err(error) => warnings.push(format!(
                    "Application data was reset, but the app-owned backup folder {} could not be removed: {error}",
                    backups_dir.display()
                )),
            }
        }
    }

    Ok(ResetResult {
        deleted_sessions,
        deleted_folders,
        deleted_tacacs_credentials: deleted_tacacs,
        deleted_sync_groups: deleted_groups,
        cleared_settings,
        removed_backup_files,
        database_reinitialized,
        webview_data_cleared: false,
        credential_cleanup,
        warnings,
    })
}

pub fn data_directory_path(db: &Database) -> Result<PathBuf, AppError> {
    let Some(path) = db.data_dir() else {
        return Err(AppError::Validation(
            "The application data folder is only available in the Kordexa desktop application."
                .to_string(),
        ));
    };
    if !path.exists() {
        return Err(AppError::NotFound(
            "The Kordexa application data folder does not exist.".to_string(),
        ));
    }
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests;
