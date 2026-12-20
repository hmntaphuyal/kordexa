use std::time::Duration;

use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::tacacs::send_string::{parse_send_string, SendStringStep};
use crate::tacacs::{
    create_tacacs_credential, delete_tacacs_credential, list_tacacs_credentials,
    resolve_tacacs_for_login, update_tacacs_credential, TacacsCredential, TacacsCredentialInput,
};

#[tauri::command]
pub fn list_tacacs(state: State<'_, AppState>) -> Result<Vec<TacacsCredential>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_tacacs_credentials(conn))
}

#[tauri::command]
pub fn create_tacacs(
    state: State<'_, AppState>,
    input: TacacsCredentialInput,
) -> Result<TacacsCredential, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| create_tacacs_credential(conn, creds, &input))
}

#[tauri::command]
pub fn update_tacacs(
    state: State<'_, AppState>,
    id: String,
    input: TacacsCredentialInput,
) -> Result<TacacsCredential, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| update_tacacs_credential(conn, creds, &id, &input))
}

#[tauri::command]
pub fn delete_tacacs(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| delete_tacacs_credential(conn, creds, &id))
}

/// Executes a SecureCRT-style TACACS Send String button on the active Telnet
/// connection (supports `\r`, `\n`, `\t`, `\b`, `\e`, `\p`, `\\`, `\v`).
/// Works even when `sync_enabled = false`. Secrets never leave Rust or enter logs.
#[tauri::command]
pub async fn execute_tacacs_button(
    state: State<'_, AppState>,
    connection_id: String,
    tacacs_id: String,
    clipboard: Option<String>,
) -> Result<(), AppError> {
    let login = state
        .service
        .with_db_and_credentials(|conn, creds| resolve_tacacs_for_login(conn, creds, &tacacs_id))?;
    let raw_send_string = match login.password {
        Some(secret) => secret,
        None => login.username,
    };
    let steps = parse_send_string(&raw_send_string, clipboard.as_deref());
    for step in steps {
        match step {
            SendStringStep::Text(text) => {
                state.telnet.send_input(&connection_id, &text).await?;
            }
            SendStringStep::PauseOneSecond => {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
    Ok(())
}

/// Backwards-compatible alias calling the same Send String execution path.
#[tauri::command]
pub async fn autofill_tacacs_login(
    state: State<'_, AppState>,
    connection_id: String,
    tacacs_id: String,
) -> Result<(), AppError> {
    execute_tacacs_button(state, connection_id, tacacs_id, None).await
}
