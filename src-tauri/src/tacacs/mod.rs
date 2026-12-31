pub mod button_file;
pub mod send_string;

use std::fmt;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::credentials::CredentialStore;
use crate::error::AppError;
use crate::validation::{MAX_NAME_CHARS, MAX_PASSWORD_CHARS, MAX_USERNAME_CHARS};

const MAX_DESCRIPTION_CHARS: usize = 512;

/// A reusable TACACS / saved credential entry.
///
/// The password never lives in SQLite and is never serialized to the frontend.
/// `sync_enabled` defaults to `true` (checked) when creating a new entry and
/// is enforced by the Rust backend across peer sync, full exports, incremental
/// exports, and offline import/export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacacsCredential {
    pub id: String,
    pub name: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub credential_reference: Option<String>,
    pub has_password: bool,
    pub sync_enabled: bool,
    pub description: Option<String>,
    pub function_type: String,
    pub icon_color: String,
    pub button_bar: String,
    pub disable_tooltip: bool,
    pub sort_order: i64,
    pub scope: String,
    pub sync_group_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TacacsCredentialInput {
    pub name: String,
    /// Optional legacy username (defaults to `send-string` for CLI Send String buttons).
    pub username: Option<String>,
    /// Secret Send String (e.g. `enable\n<password>\n`) or password.
    /// Stored ONLY in the OS keyring; never in SQLite or logs.
    pub password: Option<String>,
    pub clear_password: Option<bool>,
    /// Defaults to `true` when omitted on creation (checked by default).
    pub sync_enabled: Option<bool>,
    pub description: Option<String>,
    pub function_type: Option<String>,
    pub icon_color: Option<String>,
    pub button_bar: Option<String>,
    pub disable_tooltip: Option<bool>,
    pub sort_order: Option<i64>,
    pub scope: Option<String>,
    pub sync_group_id: Option<String>,
}

impl fmt::Debug for TacacsCredentialInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TacacsCredentialInput")
            .field("name", &self.name)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("clear_password", &self.clear_password)
            .field("sync_enabled", &self.sync_enabled)
            .field("scope", &self.scope)
            .field("sync_group_id", &self.sync_group_id)
            .finish()
    }
}

/// Non-secret metadata for a TACACS credential returned by login/autofill lookup
/// (the secret itself is sent directly into the Telnet stream and never returned
/// to the UI or logged).
#[derive(Clone)]
pub struct ResolvedTacacsLogin {
    pub username: String,
    pub password: Option<String>,
}

impl fmt::Debug for ResolvedTacacsLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedTacacsLogin")
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

fn validate_label(label: &str, raw: &str, max_chars: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{label} is required.")));
    }
    if trimmed.chars().count() > max_chars {
        return Err(AppError::Validation(format!(
            "{label} must be {max_chars} characters or fewer."
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation(format!(
            "{label} must not contain control characters."
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_password(raw: &str) -> Result<String, AppError> {
    if raw.is_empty() {
        return Err(AppError::Validation(
            "Password cannot be empty.".to_string(),
        ));
    }
    if raw.chars().count() > MAX_PASSWORD_CHARS {
        return Err(AppError::Validation(format!(
            "Password must be {MAX_PASSWORD_CHARS} characters or fewer."
        )));
    }
    if raw.contains('\0') {
        return Err(AppError::Validation(
            "Password must not contain NUL characters.".to_string(),
        ));
    }
    Ok(raw.to_string())
}

fn validate_scope(scope: Option<&str>) -> Result<String, AppError> {
    match scope.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("personal") => Ok("personal".to_string()),
        Some("shared") => Ok("shared".to_string()),
        Some(_) => Err(AppError::Validation(
            "Scope must be 'personal' or 'shared'.".to_string(),
        )),
    }
}

fn normalize_icon_color(raw: Option<&str>) -> String {
    match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("green") | None => "green".to_string(),
        Some("blue") => "blue".to_string(),
        Some("red") => "red".to_string(),
        Some("yellow") => "yellow".to_string(),
        Some("magenta") | Some("pink") => "magenta".to_string(),
        Some("cyan") => "cyan".to_string(),
        Some("gray") | Some("grey") => "gray".to_string(),
        Some("black") => "black".to_string(),
        Some(_) => "green".to_string(),
    }
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TacacsCredential> {
    let credential_reference: Option<String> = row.get(3)?;
    let sync_int: i64 = row.get(4)?;
    Ok(TacacsCredential {
        id: row.get(0)?,
        name: row.get(1)?,
        username: row.get(2)?,
        has_password: credential_reference.is_some(),
        credential_reference,
        sync_enabled: sync_int != 0,
        description: row.get(5)?,
        scope: row.get(6)?,
        sync_group_id: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        function_type: row.get(10)?,
        icon_color: row.get(11)?,
        button_bar: row.get(12)?,
        disable_tooltip: row.get::<_, i64>(13)? != 0,
        sort_order: row.get(14)?,
    })
}

pub fn list_tacacs_credentials(connection: &Connection) -> Result<Vec<TacacsCredential>, AppError> {
    let mut statement = connection.prepare(
        "SELECT id, name, username, credential_reference, sync_enabled,
                description, scope, sync_group_id, created_at, updated_at,
                function_type, icon_color, button_bar, disable_tooltip, sort_order
         FROM tacacs_credentials
         ORDER BY sort_order ASC, name COLLATE NOCASE ASC",
    )?;
    let rows = statement.query_map([], map_row)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn get_tacacs_credential(
    connection: &Connection,
    id: &str,
) -> Result<TacacsCredential, AppError> {
    connection
        .query_row(
            "SELECT id, name, username, credential_reference, sync_enabled,
                    description, scope, sync_group_id, created_at, updated_at,
                    function_type, icon_color, button_bar, disable_tooltip, sort_order
             FROM tacacs_credentials
             WHERE id = ?1",
            params![id],
            map_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("The TACACS credential entry was not found.".to_string()))
}

/// Returns ONLY TACACS entries explicitly marked `sync_enabled = true`.
/// Enforced in the Rust backend for peer sync, full exports, incremental exports,
/// and offline import/export. Never includes plaintext passwords.
pub fn list_syncable_tacacs_credentials(
    connection: &Connection,
    group_id: Option<&str>,
) -> Result<Vec<TacacsCredential>, AppError> {
    let mut items = list_tacacs_credentials(connection)?;
    items.retain(|item| {
        item.sync_enabled
            && match group_id {
                Some(gid) => {
                    item.sync_group_id.as_deref() == Some(gid)
                        || (item.scope == "shared" && item.sync_group_id.is_none())
                }
                None => true,
            }
    });
    Ok(items)
}

pub fn create_tacacs_credential(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    input: &TacacsCredentialInput,
) -> Result<TacacsCredential, AppError> {
    let name = validate_label("Label", &input.name, MAX_NAME_CHARS)?;
    let username = match input
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => validate_label("Username", raw, MAX_USERNAME_CHARS)?,
        None => "send-string".to_string(),
    };
    let scope = validate_scope(input.scope.as_deref())?;
    let sync_enabled = input.sync_enabled.unwrap_or(true);
    let function_type = input
        .function_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("send_string")
        .to_string();
    let icon_color = normalize_icon_color(input.icon_color.as_deref());
    let button_bar = input
        .button_bar
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Default")
        .chars()
        .take(64)
        .collect::<String>();
    let disable_tooltip = input.disable_tooltip.unwrap_or(false);
    let sort_order = input.sort_order.unwrap_or(0);
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_DESCRIPTION_CHARS).collect::<String>());
    let secret = match input.password.as_deref() {
        Some(raw) if !raw.is_empty() => Some(validate_password(raw)?),
        _ => None,
    };

    let id = Uuid::new_v4().to_string();
    let credential_reference = match secret {
        Some(secret) => {
            let reference = format!("tacacs:{id}:{}", Uuid::new_v4());
            credentials.set_secret(&reference, &secret)?;
            Some(reference)
        }
        None => None,
    };

    let result = connection.execute(
        "INSERT INTO tacacs_credentials (
            id, name, username, credential_reference, sync_enabled,
            description, scope, sync_group_id,
            function_type, icon_color, button_bar, disable_tooltip, sort_order,
            created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5,
            ?6, ?7, ?8,
            ?9, ?10, ?11, ?12, ?13,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            id,
            name,
            username,
            credential_reference,
            if sync_enabled { 1i64 } else { 0i64 },
            description,
            scope,
            input.sync_group_id,
            function_type,
            icon_color,
            button_bar,
            if disable_tooltip { 1i64 } else { 0i64 },
            sort_order,
        ],
    );

    if let Err(error) = result {
        if let Some(reference) = credential_reference.as_deref() {
            let _ = credentials.delete_secret(reference);
        }
        if error.to_string().contains("UNIQUE") {
            return Err(AppError::Conflict(
                "A TACACS credential with that name already exists.".to_string(),
            ));
        }
        return Err(error.into());
    }

    get_tacacs_credential(connection, &id)
}

pub fn update_tacacs_credential(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    id: &str,
    input: &TacacsCredentialInput,
) -> Result<TacacsCredential, AppError> {
    let existing = get_tacacs_credential(connection, id)?;
    let name = validate_label("Label", &input.name, MAX_NAME_CHARS)?;
    let username = match input
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => validate_label("Username", raw, MAX_USERNAME_CHARS)?,
        None => existing.username.clone(),
    };
    let scope = validate_scope(input.scope.as_deref().or(Some(&existing.scope)))?;
    let sync_enabled = input.sync_enabled.unwrap_or(existing.sync_enabled);
    let function_type = input
        .function_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&existing.function_type)
        .to_string();
    let icon_color = match input.icon_color.as_deref() {
        Some(raw) => normalize_icon_color(Some(raw)),
        None => existing.icon_color.clone(),
    };
    let button_bar = input
        .button_bar
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&existing.button_bar)
        .chars()
        .take(64)
        .collect::<String>();
    let disable_tooltip = input.disable_tooltip.unwrap_or(existing.disable_tooltip);
    let sort_order = input.sort_order.unwrap_or(existing.sort_order);
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_DESCRIPTION_CHARS).collect::<String>());

    let old_reference = existing.credential_reference.clone();
    let mut new_secret_created = false;
    let new_reference = if input.clear_password == Some(true) {
        None
    } else if let Some(raw) = input.password.as_deref().filter(|s| !s.is_empty()) {
        let secret = validate_password(raw)?;
        let reference = format!("tacacs:{id}:{}", Uuid::new_v4());
        credentials.set_secret(&reference, &secret)?;
        new_secret_created = true;
        Some(reference)
    } else {
        old_reference.clone()
    };

    let result = connection.execute(
        "UPDATE tacacs_credentials
         SET name = ?1,
             username = ?2,
             credential_reference = ?3,
             sync_enabled = ?4,
             description = ?5,
             scope = ?6,
             sync_group_id = ?7,
             function_type = ?8,
             icon_color = ?9,
             button_bar = ?10,
             disable_tooltip = ?11,
             sort_order = ?12,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?13",
        params![
            name,
            username,
            new_reference,
            if sync_enabled { 1i64 } else { 0i64 },
            description,
            scope,
            input
                .sync_group_id
                .as_deref()
                .or(existing.sync_group_id.as_deref()),
            function_type,
            icon_color,
            button_bar,
            if disable_tooltip { 1i64 } else { 0i64 },
            sort_order,
            id,
        ],
    );

    if let Err(error) = result {
        if new_secret_created {
            if let Some(reference) = new_reference.as_deref() {
                let _ = credentials.delete_secret(reference);
            }
        }
        if error.to_string().contains("UNIQUE") {
            return Err(AppError::Conflict(
                "A TACACS credential with that name already exists.".to_string(),
            ));
        }
        return Err(error.into());
    }

    if old_reference != new_reference {
        if let Some(reference) = old_reference.as_deref() {
            let _ = credentials.delete_secret(reference);
        }
    }

    get_tacacs_credential(connection, id)
}

pub fn delete_tacacs_credential(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    id: &str,
) -> Result<(), AppError> {
    let existing = get_tacacs_credential(connection, id)?;
    connection.execute("DELETE FROM tacacs_credentials WHERE id = ?1", params![id])?;
    if let Some(reference) = existing.credential_reference.as_deref() {
        let _ = credentials.delete_secret(reference);
    }
    Ok(())
}

/// Resolves a TACACS credential for local login/autofill. Works even when
/// `sync_enabled` is `false` — local entries always work normally on this computer.
pub fn resolve_tacacs_for_login(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    id: &str,
) -> Result<ResolvedTacacsLogin, AppError> {
    let entry = get_tacacs_credential(connection, id)?;
    let password = match entry.credential_reference.as_deref() {
        Some(reference) => credentials.get_secret(reference)?,
        None => None,
    };
    Ok(ResolvedTacacsLogin {
        username: entry.username,
        password,
    })
}

/// Loads the stored Send String for the Edit TACACS dialog. This is an
/// explicit edit-only lookup; list/preview/export responses never contain it.
pub fn get_tacacs_send_string(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    id: &str,
) -> Result<Option<String>, AppError> {
    let entry = get_tacacs_credential(connection, id)?;
    match entry.credential_reference.as_deref() {
        Some(reference) => credentials.get_secret(reference),
        None => Ok(None),
    }
}

/// Returns true if a TACACS entry is eligible for sync/export. Enforced in Rust.
#[allow(dead_code)]
pub fn is_tacacs_syncable(entry: &TacacsCredential) -> bool {
    entry.sync_enabled
}
