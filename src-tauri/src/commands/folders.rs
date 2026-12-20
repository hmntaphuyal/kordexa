use tauri::State;

use crate::error::AppError;
use crate::models::{Folder, FolderDeleteResult, FolderInput};
use crate::state::AppState;

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, AppError> {
    state.service.list_folders()
}

#[tauri::command]
pub fn create_folder(state: State<'_, AppState>, input: FolderInput) -> Result<Folder, AppError> {
    state.service.create_folder(input)
}

#[tauri::command]
pub fn update_folder(
    state: State<'_, AppState>,
    id: String,
    input: FolderInput,
) -> Result<Folder, AppError> {
    state.service.update_folder(&id, input)
}

#[tauri::command]
pub fn delete_folder(
    state: State<'_, AppState>,
    folder_id: String,
) -> Result<FolderDeleteResult, AppError> {
    state.service.delete_folder(&folder_id)
}
