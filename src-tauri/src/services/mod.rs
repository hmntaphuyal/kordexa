use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use uuid::Uuid;

use crate::credentials::CredentialStore;
use crate::data_management::{
    self, BackupResult, BulkOperationResult, DataManagementOverview, ResetApplicationDataInput,
    ResetResult, RestoreResult,
};
use crate::database::folders as folder_db;
use crate::database::sessions as session_db;
use crate::database::sessions::CredentialReferenceUpdate;
use crate::database::settings as settings_db;
use crate::database::Database;
use crate::error::AppError;
use crate::models::{
    AppSettings, AppSettingsPatch, Folder, FolderDeleteResult, FolderInput, Session, SessionInput,
    SetCredentialInput,
};
use crate::terminal::{
    ConnectTarget, ResolvedTerminalConfig, TerminalConfig, TerminalCredentials, TerminalManager,
};
use crate::validation::{
    validate_credential_secret, validate_folder_input, validate_session_input, CredentialChange,
};

/// Application service combining SQLite persistence with OS credential
/// storage. All Tauri commands are thin wrappers around this type.
pub struct KordexaService {
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    maintenance_active: AtomicBool,
}

/// RAII guard preventing overlapping destructive data-management operations.
pub struct MaintenanceGuard<'a> {
    service: &'a KordexaService,
}

impl Drop for MaintenanceGuard<'_> {
    fn drop(&mut self) {
        self.service
            .maintenance_active
            .store(false, Ordering::Release);
    }
}

impl KordexaService {
    pub fn new(db: Database, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            db: Arc::new(db),
            credentials,
            maintenance_active: AtomicBool::new(false),
        }
    }

    /// Shared database handle for background sync receivers.
    pub fn database(&self) -> Arc<Database> {
        Arc::clone(&self.db)
    }

    /// Shared credential store handle for background sync receivers.
    pub fn credentials(&self) -> Arc<dyn CredentialStore> {
        Arc::clone(&self.credentials)
    }

    /// Acquires exclusive access to destructive data-management operations.
    /// Concurrent maintenance requests fail fast with a conflict instead of
    /// waiting or risking two operations mutating the database together.
    pub fn begin_maintenance(&self) -> Result<MaintenanceGuard<'_>, AppError> {
        if self
            .maintenance_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(AppError::Conflict(
                "Another data management operation is already in progress. Wait for it to finish and try again."
                    .to_string(),
            ));
        }
        Ok(MaintenanceGuard { service: self })
    }

    pub fn data_management_overview(&self) -> Result<DataManagementOverview, AppError> {
        data_management::overview(&self.db)
    }

    pub fn delete_all_sessions_bulk(&self) -> Result<BulkOperationResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::delete_all_sessions(&self.db, self.credentials.as_ref())
    }

    pub fn delete_empty_folders_bulk(&self) -> Result<BulkOperationResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::delete_empty_folders(&self.db)
    }

    pub fn delete_all_folders_bulk(&self) -> Result<BulkOperationResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::delete_all_folders(&self.db)
    }

    pub fn clear_sessions_and_folders_bulk(&self) -> Result<BulkOperationResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::clear_all_sessions_and_folders(&self.db, self.credentials.as_ref())
    }

    pub fn export_data_backup(&self, destination: &Path) -> Result<BackupResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::export_backup(&self.db, destination)
    }

    #[cfg(test)]
    pub fn restore_data_backup(
        &self,
        source: &Path,
        confirmed: bool,
    ) -> Result<RestoreResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::restore_backup(&self.db, source, confirmed)
    }

    /// Restores a backup while holding the maintenance guard for the complete
    /// validation, safety-backup, shutdown callback and replacement sequence.
    pub fn restore_data_backup_with<F>(
        &self,
        source: &Path,
        confirmed: bool,
        before_replace: F,
    ) -> Result<RestoreResult, AppError>
    where
        F: FnOnce(),
    {
        let _guard = self.begin_maintenance()?;
        data_management::restore_backup_with(&self.db, source, confirmed, before_replace)
    }

    #[cfg(test)]
    pub fn reset_application_data_bulk(
        &self,
        input: &ResetApplicationDataInput,
    ) -> Result<ResetResult, AppError> {
        let _guard = self.begin_maintenance()?;
        data_management::reset_application_data(&self.db, self.credentials.as_ref(), input)
    }

    /// Validates reset confirmation, then runs an optional shutdown callback
    /// and the reset under one maintenance guard so conflicting operations are
    /// rejected before active connections are touched.
    pub fn reset_application_data_with<F>(
        &self,
        input: &ResetApplicationDataInput,
        before_clear: F,
    ) -> Result<ResetResult, AppError>
    where
        F: FnOnce(),
    {
        let _guard = self.begin_maintenance()?;
        data_management::validate_reset_input(input)?;
        before_clear();
        data_management::reset_application_data(&self.db, self.credentials.as_ref(), input)
    }

    pub fn backup_timestamp(&self) -> Result<String, AppError> {
        data_management::backup_timestamp(&self.db)
    }

    pub fn data_directory_path(&self) -> Result<PathBuf, AppError> {
        data_management::data_directory_path(&self.db)
    }

    pub fn list_sessions(&self) -> Result<Vec<Session>, AppError> {
        self.db
            .with_conn(|connection| session_db::list_sessions(connection))
    }

    pub fn create_session(&self, input: SessionInput) -> Result<Session, AppError> {
        let (fields, credential_change) = validate_session_input(&input, None)?;
        let secret = match credential_change {
            CredentialChange::Set(secret) => Some(secret),
            CredentialChange::Keep => None,
            CredentialChange::Clear => {
                return Err(AppError::Validation(
                    "There is no saved credential to remove.".to_string(),
                ));
            }
        };

        self.db.with_conn(|connection| {
            session_db::validate_session_references(connection, &fields, None)
        })?;

        let session_id = Uuid::new_v4().to_string();
        let credential_reference = match secret {
            Some(secret) => {
                let reference = format!("session:{session_id}:{}", Uuid::new_v4());
                self.credentials.set_secret(&reference, &secret)?;
                Some(reference)
            }
            None => None,
        };

        let result = self.db.with_conn(|connection| {
            session_db::create_session(
                connection,
                &session_id,
                &fields,
                credential_reference.as_deref(),
            )
        });
        if result.is_err() {
            if let Some(reference) = credential_reference.as_deref() {
                let _ = self.credentials.delete_secret(reference);
            }
        }
        result
    }

    pub fn update_session(&self, id: &str, input: SessionInput) -> Result<Session, AppError> {
        let existing = self
            .db
            .with_conn(|connection| session_db::get_session(connection, id))?;
        let (fields, credential_change) = validate_session_input(&input, Some(&existing))?;
        self.db.with_conn(|connection| {
            session_db::validate_session_references(connection, &fields, Some(id))
        })?;

        let old_reference = existing.credential_reference.clone();
        let mut new_secret_created = false;
        let new_reference: Option<String> = match credential_change {
            CredentialChange::Keep => old_reference.clone(),
            CredentialChange::Clear => None,
            CredentialChange::Set(secret) => {
                let reference = format!("session:{id}:{}", Uuid::new_v4());
                self.credentials.set_secret(&reference, &secret)?;
                new_secret_created = true;
                Some(reference)
            }
        };
        let credential_update = if new_reference == old_reference {
            CredentialReferenceUpdate::Keep
        } else {
            CredentialReferenceUpdate::Set(new_reference.as_deref())
        };

        let result = self.db.with_conn(|connection| {
            session_db::update_session(connection, id, &fields, credential_update)
        });

        if result.is_err() {
            if new_secret_created {
                if let Some(reference) = new_reference.as_deref() {
                    let _ = self.credentials.delete_secret(reference);
                }
            }
            return result;
        }

        if let Some(old_reference) = old_reference {
            if new_reference.as_deref() != Some(old_reference.as_str()) {
                let _ = self.credentials.delete_secret(&old_reference);
            }
        }
        result
    }

    pub fn delete_session(&self, id: &str) -> Result<(), AppError> {
        let old_reference = self
            .db
            .with_conn(|connection| session_db::delete_session(connection, id))?;
        if let Some(reference) = old_reference {
            let _ = self.credentials.delete_secret(&reference);
        }
        Ok(())
    }

    pub fn move_session(&self, id: &str, folder_id: Option<String>) -> Result<Session, AppError> {
        let folder_id = folder_id.and_then(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        });
        self.db
            .with_conn(|connection| session_db::move_session(connection, id, folder_id.as_deref()))
    }

    pub fn set_session_credential(&self, input: SetCredentialInput) -> Result<Session, AppError> {
        validate_credential_secret(&input.secret)?;
        let existing = self
            .db
            .with_conn(|connection| session_db::get_session(connection, &input.session_id))?;
        let old_reference = existing.credential_reference;
        let new_reference = format!("session:{}:{}", input.session_id, Uuid::new_v4());
        self.credentials.set_secret(&new_reference, &input.secret)?;
        let result = self.db.with_conn(|connection| {
            session_db::update_session_credential_reference(
                connection,
                &input.session_id,
                Some(&new_reference),
            )
        });
        match result {
            Ok(updated) => {
                if let Some(old_reference) = old_reference {
                    if old_reference != new_reference {
                        let _ = self.credentials.delete_secret(&old_reference);
                    }
                }
                Ok(updated)
            }
            Err(error) => {
                let _ = self.credentials.delete_secret(&new_reference);
                Err(error)
            }
        }
    }

    pub fn delete_session_credential(&self, session_id: &str) -> Result<(), AppError> {
        let existing = self
            .db
            .with_conn(|connection| session_db::get_session(connection, session_id))?;
        let Some(old_reference) = existing.credential_reference else {
            return Ok(());
        };
        self.db.with_conn(|connection| {
            session_db::update_session_credential_reference(connection, session_id, None)
        })?;
        let _ = self.credentials.delete_secret(&old_reference);
        Ok(())
    }

    /// Resolves a stored credential for internal protocol use.
    /// A missing OS entry is reported as `None` here; connection resolution
    /// treats a missing entry for a session marked as having a credential as
    /// an error rather than silently connecting without it.
    pub fn resolve_credential(&self, session_id: &str) -> Result<Option<String>, AppError> {
        let existing = self
            .db
            .with_conn(|connection| session_db::get_session(connection, session_id))?;
        let Some(reference) = existing.credential_reference else {
            return Ok(None);
        };
        self.credentials.get_secret(&reference)
    }

    /// Resolves a connect request into a validated Telnet configuration.
    ///
    /// Credentials are read from the OS credential manager for saved sessions
    /// or passed through in memory for temporary sessions. They never enter
    /// logs, SQLite, error messages or emitted events.
    pub fn resolve_telnet_config(
        &self,
        target: &ConnectTarget,
        cols: Option<u16>,
        rows: Option<u16>,
    ) -> Result<ResolvedTerminalConfig, AppError> {
        match target {
            ConnectTarget::Session { session_id } => {
                let session = self
                    .db
                    .with_conn(|connection| session_db::get_session(connection, session_id))?;
                if !session.supported || !session.protocol.eq_ignore_ascii_case("telnet") {
                    return Err(AppError::Validation(format!(
                        "The {} protocol is not supported for connections. This imported session is preserved as metadata only and cannot be connected or converted to Telnet.",
                        session.protocol.to_uppercase()
                    )));
                }
                let host = session.host.trim();
                if host.is_empty() {
                    return Err(AppError::Validation(
                        "This saved session has no host configured.".to_string(),
                    ));
                }
                if !(1..=65535).contains(&session.port) {
                    return Err(AppError::Validation(
                        "This saved session has an invalid port.".to_string(),
                    ));
                }
                let password = match self.resolve_credential(session_id)? {
                    Some(secret) => Some(secret),
                    None if session.has_credential => {
                        return Err(AppError::Credential(
                            "The saved password for this session was not found in the OS credential manager. Edit the session to enter it again."
                                .to_string(),
                        ));
                    }
                    None => None,
                };
                Ok(ResolvedTerminalConfig {
                    config: TerminalConfig {
                        protocol: "telnet".to_string(),
                        host: host.to_string(),
                        port: session.port,
                        terminal_type: session.terminal_type.clone(),
                        timeout_seconds: session.timeout_seconds,
                        cols: cols.unwrap_or(80).clamp(1, 1000),
                        rows: rows.unwrap_or(24).clamp(1, 1000),
                    },
                    credentials: TerminalCredentials {
                        username: session.username.clone(),
                        password,
                    },
                })
            }
            ConnectTarget::Temporary {
                host,
                port,
                username,
                password,
                terminal_type,
                timeout_seconds,
            } => TerminalManager::validate_temporary(
                host,
                *port,
                username.clone(),
                password.clone(),
                terminal_type.clone(),
                *timeout_seconds,
                cols,
                rows,
            ),
        }
    }

    pub fn list_folders(&self) -> Result<Vec<Folder>, AppError> {
        self.db
            .with_conn(|connection| folder_db::list_folders(connection))
    }

    pub fn create_folder(&self, input: FolderInput) -> Result<Folder, AppError> {
        let validated = validate_folder_input(&input)?;
        let id = Uuid::new_v4().to_string();
        self.db
            .with_conn(|connection| folder_db::create_folder(connection, &id, &validated))
    }

    pub fn update_folder(&self, id: &str, input: FolderInput) -> Result<Folder, AppError> {
        let validated = validate_folder_input(&input)?;
        self.db
            .with_conn(|connection| folder_db::update_folder(connection, id, &validated))
    }

    pub fn delete_folder(&self, id: &str) -> Result<FolderDeleteResult, AppError> {
        self.db
            .with_conn(|connection| folder_db::delete_folder(connection, id))
    }

    pub fn get_app_settings(&self) -> Result<AppSettings, AppError> {
        self.db
            .with_conn(|connection| settings_db::get_settings(connection))
    }

    pub fn update_app_settings(&self, patch: AppSettingsPatch) -> Result<AppSettings, AppError> {
        self.db
            .with_conn(|connection| settings_db::update_settings(connection, &patch))
    }

    pub fn with_db_and_credentials<T>(
        &self,
        operation: impl FnOnce(&mut rusqlite::Connection, &dyn CredentialStore) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.db
            .with_conn(|connection| operation(connection, self.credentials.as_ref()))
    }
}
