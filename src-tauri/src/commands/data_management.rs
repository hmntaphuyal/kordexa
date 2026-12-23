use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::data_management::{
    BackupResult, BulkOperationResult, DataManagementOverview, ResetApplicationDataInput,
    ResetResult, RestoreBackupInput, RestoreResult,
};
use crate::error::AppError;
use crate::state::AppState;

#[tauri::command]
pub async fn data_management_overview(
    state: State<'_, AppState>,
) -> Result<DataManagementOverview, AppError> {
    state.service.data_management_overview()
}

#[tauri::command]
pub fn data_management_open_data_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let path = state.service.data_directory_path()?;
    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| {
            AppError::Io(format!(
                "Unable to open the Kordexa application data folder: {error}"
            ))
        })
}

#[tauri::command]
pub async fn data_management_export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<BackupResult>, AppError> {
    let stamp = state.service.backup_timestamp()?;
    let suggested = format!("Kordexa-Backup-{stamp}.db");
    let selected = app
        .dialog()
        .file()
        .set_title("Export Kordexa Backup")
        .set_file_name(suggested)
        .add_filter("Kordexa backup", &["db"])
        .blocking_save_file();
    let Some(selected) = selected else {
        return Ok(None);
    };
    let mut destination = selected.into_path().map_err(|error| {
        AppError::Validation(format!(
            "The selected backup destination is not valid: {error}"
        ))
    })?;
    if destination.extension().is_none() {
        destination.set_extension("db");
    }
    state.service.export_data_backup(&destination).map(Some)
}

#[tauri::command]
pub async fn data_management_pick_backup_file(app: AppHandle) -> Result<Option<String>, AppError> {
    let selected = app
        .dialog()
        .file()
        .set_title("Choose Kordexa Backup to Restore")
        .add_filter("Kordexa backup", &["db"])
        .blocking_pick_file();
    let Some(selected) = selected else {
        return Ok(None);
    };
    let path = selected.into_path().map_err(|error| {
        AppError::Validation(format!("The selected backup path is not valid: {error}"))
    })?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn data_management_restore_backup(
    state: State<'_, AppState>,
    input: RestoreBackupInput,
) -> Result<RestoreResult, AppError> {
    if !input.confirmed {
        return Err(AppError::Validation(
            "Restoring a backup requires explicit confirmation because it replaces the current Kordexa data."
                .to_string(),
        ));
    }
    if input.path.trim().is_empty() {
        return Err(AppError::Validation(
            "Choose a Kordexa backup file to restore.".to_string(),
        ));
    }
    let path = PathBuf::from(&input.path);
    state
        .service
        .restore_data_backup_with(&path, input.confirmed, || state.terminal.shutdown_all())
}

#[tauri::command]
pub async fn data_management_delete_all_sessions(
    state: State<'_, AppState>,
) -> Result<BulkOperationResult, AppError> {
    let result = state.service.delete_all_sessions_bulk()?;
    state
        .terminal
        .disconnect_sessions(result.deleted_session_ids.iter().map(String::as_str));
    Ok(result)
}

#[tauri::command]
pub async fn data_management_delete_empty_folders(
    state: State<'_, AppState>,
) -> Result<BulkOperationResult, AppError> {
    state.service.delete_empty_folders_bulk()
}

#[tauri::command]
pub async fn data_management_delete_all_folders(
    state: State<'_, AppState>,
) -> Result<BulkOperationResult, AppError> {
    state.service.delete_all_folders_bulk()
}

#[tauri::command]
pub async fn data_management_clear_sessions_and_folders(
    state: State<'_, AppState>,
) -> Result<BulkOperationResult, AppError> {
    let result = state.service.clear_sessions_and_folders_bulk()?;
    state
        .terminal
        .disconnect_sessions(result.deleted_session_ids.iter().map(String::as_str));
    Ok(result)
}

#[tauri::command]
pub async fn data_management_reset_application_data(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ResetApplicationDataInput,
) -> Result<ResetResult, AppError> {
    let mut result = state
        .service
        .reset_application_data_with(&input, || state.terminal.shutdown_all())?;
    let webview_cleared = match app.get_webview_window("main") {
        Some(window) => window.clear_all_browsing_data().is_ok(),
        None => false,
    };
    result.webview_data_cleared = webview_cleared;
    if !webview_cleared {
        result.warnings.push(
            "Application data was reset, but Kordexa could not confirm that the webview cache and local storage were cleared. Clear the Kordexa app data folder manually if needed."
                .to_string(),
        );
    }
    Ok(result)
}
