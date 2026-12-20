use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::telnet::{ConnectRequest, TelnetManager};

#[tauri::command]
pub async fn telnet_connect(
    state: State<'_, AppState>,
    request: ConnectRequest,
) -> Result<(), AppError> {
    TelnetManager::validate_connection_id(&request.connection_id)?;
    let config =
        state
            .service
            .resolve_telnet_config(&request.target, request.cols, request.rows)?;
    state
        .telnet
        .start(request.connection_id, config, state.telnet_sink.clone())
}

#[tauri::command]
pub async fn telnet_send_input(
    state: State<'_, AppState>,
    connection_id: String,
    data: String,
) -> Result<(), AppError> {
    state.telnet.send_input(&connection_id, &data).await
}

#[tauri::command]
pub fn telnet_resize(
    state: State<'_, AppState>,
    connection_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), AppError> {
    state.telnet.resize(&connection_id, cols, rows)
}

#[tauri::command]
pub fn telnet_disconnect(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), AppError> {
    state.telnet.disconnect(&connection_id)
}
