use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::AppError;

pub mod folders;
pub mod migrations;
pub mod sessions;
pub mod settings;

/// Thread-safe SQLite connection owned by the Tauri application state.
///
/// Every operation uses rusqlite parameter binding; no raw SQL is exposed over
/// IPC. Migrations run when the database is opened.
pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                AppError::Database(format!(
                    "Unable to create the application data directory: {error}"
                ))
            })?;
        }
        let mut connection = Connection::open(path)?;
        configure_connection(&connection, true)?;
        migrations::run_migrations(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut connection = Connection::open_in_memory()?;
        configure_connection(&connection, false)?;
        migrations::run_migrations(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn with_conn<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut connection = self.connection.lock().map_err(|_| {
            AppError::Database("The database connection lock is unavailable.".to_string())
        })?;
        operation(&mut connection)
    }
}

fn configure_connection(connection: &Connection, enable_wal: bool) -> Result<(), AppError> {
    connection.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    if enable_wal {
        let _: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    }
    Ok(())
}
