use tauri::State;

use crate::error::AppError;
use crate::models::{Session, SessionInput};
use crate::state::AppState;

#[tauri::command]
pub fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, AppError> {
    state.service.list_sessions()
}

#[tauri::command]
pub fn create_session(
    state: State<'_, AppState>,
    input: SessionInput,
) -> Result<Session, AppError> {
    state.service.create_session(input)
}

#[tauri::command]
pub fn update_session(
    state: State<'_, AppState>,
    id: String,
    input: SessionInput,
) -> Result<Session, AppError> {
    state.service.update_session(&id, input)
}

#[tauri::command]
pub fn delete_session(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.service.delete_session(&id)
}

#[tauri::command]
pub fn move_session(
    state: State<'_, AppState>,
    id: String,
    folder_id: Option<String>,
) -> Result<Session, AppError> {
    state.service.move_session(&id, folder_id)
}
