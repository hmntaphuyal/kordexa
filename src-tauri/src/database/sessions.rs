use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};

use crate::database::folders::ensure_folder_exists;
use crate::error::AppError;
use crate::models::Session;
use crate::validation::ValidatedSessionInput;

const SESSION_COLUMNS: &str = "id, name, host, port, protocol, username, credential_reference, \
    terminal_type, timeout_seconds, folder_id, created_at, updated_at, emulation, encoding, \
    description, import_source, import_metadata, scope, sync_group_id";

pub enum CredentialReferenceUpdate<'a> {
    Keep,
    Set(Option<&'a str>),
}

fn row_to_session(row: &Row<'_>) -> rusqlite::Result<Session> {
    let credential_reference: Option<String> = row.get(6)?;
    let protocol: String = row.get(4)?;
    let import_source: Option<String> = row.get(15)?;
    Ok(Session {
        id: row.get(0)?,
        name: row.get(1)?,
        host: row.get(2)?,
        port: row.get::<_, i64>(3)? as u16,
        supported: protocol.eq_ignore_ascii_case("telnet"),
        protocol,
        is_imported: import_source.is_some(),
        username: row.get(5)?,
        has_credential: credential_reference.is_some(),
        credential_reference,
        terminal_type: row.get(7)?,
        timeout_seconds: row.get::<_, i64>(8)? as u32,
        folder_id: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        emulation: row.get(12)?,
        encoding: row.get(13)?,
        description: row.get(14)?,
        import_metadata: row.get(16)?,
        scope: row.get(17)?,
        sync_group_id: row.get(18)?,
    })
}

fn map_write_error(error: rusqlite::Error, session_name: &str) -> AppError {
    if let rusqlite::Error::SqliteFailure(code, ref message) = error {
        if code.code == ErrorCode::ConstraintViolation
            && message
                .as_deref()
                .is_some_and(|text| text.contains("sessions.name"))
        {
            return AppError::Conflict(format!("A session named “{session_name}” already exists."));
        }
    }
    AppError::from(error)
}

fn ensure_unique_session_name(
    connection: &Connection,
    name: &str,
    excluding_id: Option<&str>,
) -> Result<(), AppError> {
    let existing_id: Option<String> = connection
        .query_row(
            "SELECT id FROM sessions
             WHERE name = ?1 COLLATE NOCASE AND (?2 IS NULL OR id <> ?2)
             LIMIT 1",
            params![name, excluding_id],
            |row| row.get(0),
        )
        .optional()?;
    if existing_id.is_some() {
        return Err(AppError::Conflict(format!(
            "A session named “{name}” already exists."
        )));
    }
    Ok(())
}

/// Validates references and uniqueness before any credential or database
/// mutation so failures never leave a secret behind.
pub fn validate_session_references(
    connection: &Connection,
    input: &ValidatedSessionInput,
    excluding_id: Option<&str>,
) -> Result<(), AppError> {
    ensure_folder_exists(connection, input.folder_id.as_deref())?;
    ensure_unique_session_name(connection, &input.name, excluding_id)
}

pub fn list_sessions(connection: &Connection) -> Result<Vec<Session>, AppError> {
    let mut statement = connection.prepare(&format!(
        "SELECT {SESSION_COLUMNS} FROM sessions ORDER BY name COLLATE NOCASE, id"
    ))?;
    let rows = statement.query_map([], row_to_session)?;
    let mut sessions = Vec::new();
    for row in rows {
        sessions.push(row?);
    }
    Ok(sessions)
}

pub fn get_session(connection: &Connection, id: &str) -> Result<Session, AppError> {
    connection
        .query_row(
            &format!("SELECT {SESSION_COLUMNS} FROM sessions WHERE id = ?1"),
            params![id],
            row_to_session,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("The selected session no longer exists.".to_string()))
}

pub fn create_session(
    connection: &Connection,
    id: &str,
    input: &ValidatedSessionInput,
    credential_reference: Option<&str>,
) -> Result<Session, AppError> {
    validate_session_references(connection, input, None)?;
    connection
        .execute(
            "INSERT INTO sessions (
                id, name, host, port, protocol, username, credential_reference,
                terminal_type, timeout_seconds, folder_id, created_at, updated_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             )",
            params![
                id,
                input.name,
                input.host,
                i64::from(input.port),
                input.protocol,
                input.username,
                credential_reference,
                input.terminal_type,
                i64::from(input.timeout_seconds),
                input.folder_id,
            ],
        )
        .map_err(|error| map_write_error(error, &input.name))?;
    get_session(connection, id)
}

pub fn update_session(
    connection: &mut Connection,
    id: &str,
    input: &ValidatedSessionInput,
    credential_update: CredentialReferenceUpdate<'_>,
) -> Result<Session, AppError> {
    let transaction = connection.transaction()?;
    let existing = get_session(&transaction, id)?;
    validate_session_references(&transaction, input, Some(id))?;

    let next_credential_reference = match credential_update {
        CredentialReferenceUpdate::Keep => existing.credential_reference,
        CredentialReferenceUpdate::Set(value) => value.map(str::to_string),
    };

    transaction
        .execute(
            "UPDATE sessions SET
                name = ?1,
                host = ?2,
                port = ?3,
                protocol = ?4,
                username = ?5,
                credential_reference = ?6,
                terminal_type = ?7,
                timeout_seconds = ?8,
                folder_id = ?9,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?10",
            params![
                input.name,
                input.host,
                i64::from(input.port),
                input.protocol,
                input.username,
                next_credential_reference,
                input.terminal_type,
                i64::from(input.timeout_seconds),
                input.folder_id,
                id,
            ],
        )
        .map_err(|error| map_write_error(error, &input.name))?;
    let updated = get_session(&transaction, id)?;
    transaction.commit()?;
    Ok(updated)
}

pub fn update_session_credential_reference(
    connection: &mut Connection,
    id: &str,
    credential_reference: Option<&str>,
) -> Result<Session, AppError> {
    let transaction = connection.transaction()?;
    get_session(&transaction, id)?;
    transaction.execute(
        "UPDATE sessions
         SET credential_reference = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?2",
        params![credential_reference, id],
    )?;
    let updated = get_session(&transaction, id)?;
    transaction.commit()?;
    Ok(updated)
}

pub fn move_session(
    connection: &mut Connection,
    id: &str,
    folder_id: Option<&str>,
) -> Result<Session, AppError> {
    let transaction = connection.transaction()?;
    get_session(&transaction, id)?;
    ensure_folder_exists(&transaction, folder_id)?;
    transaction.execute(
        "UPDATE sessions
         SET folder_id = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?2",
        params![folder_id, id],
    )?;
    let updated = get_session(&transaction, id)?;
    transaction.commit()?;
    Ok(updated)
}

/// Deletes a session and returns its former credential reference so the
/// service layer can remove the matching OS credential entry.
pub fn delete_session(connection: &mut Connection, id: &str) -> Result<Option<String>, AppError> {
    let transaction = connection.transaction()?;
    let existing = get_session(&transaction, id)?;
    transaction.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
    transaction.commit()?;
    Ok(existing.credential_reference)
}
