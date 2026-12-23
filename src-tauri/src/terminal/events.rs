use std::sync::Arc;

use serde::Serialize;

use super::state::TerminalStatus;

/// Legacy event channel retained for compatibility with the current xterm.js
/// frontend. Protocol implementations are independent of this transport.
pub const TERMINAL_EVENT_NAME: &str = "telnet:event";

pub type EventSink = Arc<dyn Fn(TerminalEvent) + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TerminalEvent {
    #[serde(rename_all = "camelCase")]
    Output { connection_id: String, data: String },
    #[serde(rename_all = "camelCase")]
    State {
        connection_id: String,
        status: TerminalStatus,
        message: Option<String>,
        remote_address: Option<String>,
    },
}
