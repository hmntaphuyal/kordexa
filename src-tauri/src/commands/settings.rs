use tauri::State;

use crate::error::AppError;
use crate::models::{AppSettings, AppSettingsPatch};
use crate::state::AppState;

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.service.get_app_settings()
}

#[tauri::command]
pub fn update_app_settings(
    state: State<'_, AppState>,
    patch: AppSettingsPatch,
) -> Result<AppSettings, AppError> {
    state.service.update_app_settings(patch)
}
