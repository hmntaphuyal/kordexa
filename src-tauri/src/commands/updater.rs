use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::state::AppState;
use crate::updater::UpdaterSnapshot;

/// Returns the current updater state without doing network I/O.
#[tauri::command]
pub fn updater_status(state: State<'_, AppState>) -> UpdaterSnapshot {
    state.updater.snapshot()
}

/// Checks the configured HTTPS release manifest for a newer signed release.
/// Only a subsequent explicit install command can download or install it.
#[tauri::command]
pub async fn updater_check(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdaterSnapshot, AppError> {
    state.updater.check(&app).await
}

/// Downloads, verifies and installs the release found by `updater_check`.
///
/// When terminal sessions are active, `force` must be true after the user has
/// confirmed the active-session warning; the backend rejects the install
/// otherwise.
#[tauri::command]
pub async fn updater_download_and_install(
    app: AppHandle,
    state: State<'_, AppState>,
    force: bool,
) -> Result<UpdaterSnapshot, AppError> {
    state
        .updater
        .download_and_install(&app, &state, force)
        .await
}
