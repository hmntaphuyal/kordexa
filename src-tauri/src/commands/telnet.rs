use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::terminal::{
    ConnectRequest, ConnectTarget, TerminalManager, TerminalOutputSnapshot, TerminalSearchResult,
    TerminalSessionSnapshot,
};

#[tauri::command]
pub async fn telnet_connect(
    state: State<'_, AppState>,
    request: ConnectRequest,
) -> Result<(), AppError> {
    TerminalManager::validate_terminal_id(&request.connection_id)?;
    let saved_session_id = match &request.target {
        ConnectTarget::Session { session_id } => Some(session_id.clone()),
        ConnectTarget::Temporary { .. } => None,
    };
    let resolved =
        state
            .service
            .resolve_telnet_config(&request.target, request.cols, request.rows)?;
    state.terminal.start_with_session(
        request.connection_id,
        saved_session_id,
        resolved,
        state.terminal_sink.clone(),
    )
}

#[tauri::command]
pub fn telnet_send_input(
    state: State<'_, AppState>,
    connection_id: String,
    data: String,
) -> Result<(), AppError> {
    state.terminal.send_input(&connection_id, &data)
}

#[tauri::command]
pub fn telnet_resize(
    state: State<'_, AppState>,
    connection_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), AppError> {
    state.terminal.resize(&connection_id, cols, rows)
}

#[tauri::command]
pub fn telnet_disconnect(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), AppError> {
    state.terminal.disconnect(&connection_id)
}

/// Lists active native terminal sessions without any credentials or secrets.
#[tauri::command]
pub fn terminal_list(state: State<'_, AppState>) -> Result<Vec<TerminalSessionSnapshot>, AppError> {
    Ok(state.terminal.list_sessions())
}

/// Reads a base64 snapshot of the bounded native output buffer for a terminal.
#[tauri::command]
pub fn terminal_read_output(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<TerminalOutputSnapshot, AppError> {
    state.terminal.output_snapshot(&connection_id)
}

/// Searches the bounded native output history for a terminal. Remote bytes
/// and the renderer stream are never modified by searching.
#[tauri::command]
pub fn terminal_search(
    state: State<'_, AppState>,
    connection_id: String,
    query: String,
    case_sensitive: Option<bool>,
    max_results: Option<u32>,
) -> Result<TerminalSearchResult, AppError> {
    state.terminal.search_output(
        &connection_id,
        &query,
        case_sensitive.unwrap_or(false),
        max_results.map(|value| value as usize).unwrap_or(50),
    )
}
