use std::collections::BTreeSet;

use rusqlite::Connection;

use crate::error::AppError;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: include_str!("migrations/001_initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "imported_protocols_and_metadata",
        sql: include_str!("migrations/002_imported_protocols_and_metadata.sql"),
    },
    Migration {
        version: 3,
        name: "tacacs_and_sync",
        sql: include_str!("migrations/003_tacacs_and_sync.sql"),
    },
    Migration {
        version: 4,
        name: "tacacs_send_string_and_buttons",
        sql: include_str!("migrations/004_tacacs_send_string_and_buttons.sql"),
    },
];

/// Applies every pending migration in its own transaction and records it in
/// `schema_migrations`. Opening an existing database again is idempotent.
pub fn run_migrations(connection: &mut Connection) -> Result<(), AppError> {
    run_migrations_with(connection, MIGRATIONS)
}

pub fn run_migrations_with(
    connection: &mut Connection,
    migrations: &[Migration],
) -> Result<(), AppError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;

    let mut applied = BTreeSet::new();
    {
        let mut statement = connection.prepare("SELECT version FROM schema_migrations")?;
        let rows = statement.query_map([], |row| row.get::<_, i64>(0))?;
        for row in rows {
            applied.insert(row?);
        }
    }

    let latest_supported = migrations
        .iter()
        .map(|item| item.version)
        .max()
        .unwrap_or(0);
    if let Some(highest_applied) = applied.iter().next_back().copied() {
        if highest_applied > latest_supported {
            return Err(AppError::Database(
                "This database was created by a newer version of Kordexa.".to_string(),
            ));
        }
        for migration in migrations {
            if migration.version <= highest_applied && !applied.contains(&migration.version) {
                return Err(AppError::Database(format!(
                    "Database migration history is incomplete (missing version {}).",
                    migration.version
                )));
            }
        }
    }

    let mut ordered: Vec<&Migration> = migrations.iter().collect();
    ordered.sort_by_key(|migration| migration.version);

    for migration in ordered {
        if applied.contains(&migration.version) {
            continue;
        }

        let transaction = connection.transaction()?;
        transaction.execute_batch(migration.sql).map_err(|error| {
            AppError::Database(format!(
                "Migration {} ({}) failed: {error}",
                migration.version, migration.name
            ))
        })?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, name, applied_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            rusqlite::params![migration.version, migration.name],
        )?;
        transaction.commit()?;
    }

    Ok(())
}
