use serde::Serialize;

/// Lifecycle state of a native terminal session.
///
/// Serialized in camelCase so the frontend and event payload keep the existing
/// `disconnected | connecting | connected | error` strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalStatus {
    Connecting,
    Connected,
    Disconnected,
    Error,
}
