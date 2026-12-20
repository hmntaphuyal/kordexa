use tauri::State;

use crate::error::AppError;
use crate::securecrt::{ImportOptions, ImportPreview, ImportReport};
use crate::state::AppState;

#[tauri::command]
pub fn preview_securecrt_import(
    state: State<'_, AppState>,
    xml: String,
) -> Result<ImportPreview, AppError> {
    state.service.preview_securecrt_import(&xml)
}

#[tauri::command]
pub fn commit_securecrt_import(
    state: State<'_, AppState>,
    xml: String,
    options: ImportOptions,
) -> Result<ImportReport, AppError> {
    state.service.commit_securecrt_import(&xml, &options)
}
