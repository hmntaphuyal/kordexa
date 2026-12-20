use tauri::State;

use crate::error::AppError;
use crate::models::{Session, SetCredentialInput};
use crate::state::AppState;

#[tauri::command]
pub fn set_session_credential(
    state: State<'_, AppState>,
    input: SetCredentialInput,
) -> Result<Session, AppError> {
    state.service.set_session_credential(input)
}

#[tauri::command]
pub fn delete_session_credential(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), AppError> {
    state.service.delete_session_credential(&session_id)
}
