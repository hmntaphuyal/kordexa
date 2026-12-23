use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::output::TerminalOutput;
use super::state::TerminalStatus;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub connection_id: String,
    pub target: ConnectTarget,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConnectTarget {
    #[serde(rename_all = "camelCase")]
    Session { session_id: String },
    #[serde(rename_all = "camelCase")]
    Temporary {
        host: String,
        port: i64,
        username: Option<String>,
        password: Option<String>,
        terminal_type: Option<String>,
        timeout_seconds: Option<i64>,
    },
}

impl fmt::Debug for ConnectTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session { session_id } => f
                .debug_struct("Session")
                .field("session_id", session_id)
                .finish(),
            Self::Temporary {
                host,
                port,
                username,
                terminal_type,
                timeout_seconds,
                ..
            } => f
                .debug_struct("Temporary")
                .field("host", host)
                .field("port", port)
                .field("username", username)
                .field("password", &"[redacted]")
                .field("terminal_type", terminal_type)
                .field("timeout_seconds", timeout_seconds)
                .finish(),
        }
    }
}

/// Secret-free terminal shape stored in a [`TerminalSession`] and its
/// snapshots. Credentials are carried separately and only for the lifetime of
/// the connection task that consumes them.
#[derive(Debug, Clone)]
pub struct TerminalConfig {
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub cols: u16,
    pub rows: u16,
}

/// Transient login credentials supplied to a connection task. Debug output
/// always redacts the password and credentials never enter session metadata,
/// events, logs or storage.
pub struct TerminalCredentials {
    pub username: Option<String>,
    pub password: Option<String>,
}

impl fmt::Debug for TerminalCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TerminalCredentials")
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

/// Validated connection configuration returned by the service layer.
pub struct ResolvedTerminalConfig {
    pub config: TerminalConfig,
    pub credentials: TerminalCredentials,
}

impl fmt::Debug for ResolvedTerminalConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedTerminalConfig")
            .field("config", &self.config)
            .field("credentials", &self.credentials)
            .finish()
    }
}

/// Whether a native terminal session belongs to a saved SQLite session or is
/// an in-memory temporary connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalTargetKind {
    Session,
    Temporary,
}

/// Complete native terminal session record tracked by [`super::manager::TerminalManager`].
pub struct TerminalSession {
    pub id: String,
    pub saved_session_id: Option<String>,
    pub protocol: String,
    pub target_kind: TerminalTargetKind,
    pub config: TerminalConfig,
    pub status: TerminalStatus,
    pub message: Option<String>,
    pub remote_address: Option<String>,
    pub created_at_ms: u64,
    pub connected_at_ms: Option<u64>,
    pub output: TerminalOutput,
}

impl TerminalSession {
    pub fn new(id: String, saved_session_id: Option<String>, config: TerminalConfig) -> Self {
        let target_kind = if saved_session_id.is_some() {
            TerminalTargetKind::Session
        } else {
            TerminalTargetKind::Temporary
        };
        let protocol = config.protocol.clone();
        let message = Some(format!("Connecting to {}:{}...", config.host, config.port));
        Self {
            id,
            saved_session_id,
            protocol,
            target_kind,
            config,
            status: TerminalStatus::Connecting,
            message,
            remote_address: None,
            created_at_ms: now_ms(),
            connected_at_ms: None,
            output: TerminalOutput::new(),
        }
    }

    pub fn set_status(
        &mut self,
        status: TerminalStatus,
        message: Option<String>,
        remote_address: Option<String>,
    ) {
        if status == TerminalStatus::Connected && self.connected_at_ms.is_none() {
            self.connected_at_ms = Some(now_ms());
        }
        self.status = status;
        self.message = message;
        self.remote_address = remote_address;
    }

    pub fn record_output(&mut self, data: &[u8]) {
        self.output.record(data);
    }

    pub fn snapshot(&self) -> TerminalSessionSnapshot {
        TerminalSessionSnapshot {
            id: self.id.clone(),
            saved_session_id: self.saved_session_id.clone(),
            protocol: self.protocol.clone(),
            target_kind: self.target_kind,
            host: self.config.host.clone(),
            port: self.config.port,
            terminal_type: self.config.terminal_type.clone(),
            timeout_seconds: self.config.timeout_seconds,
            cols: self.config.cols,
            rows: self.config.rows,
            status: self.status,
            status_message: self.message.clone(),
            remote_address: self.remote_address.clone(),
            created_at_ms: self.created_at_ms,
            connected_at_ms: self.connected_at_ms,
            output_bytes: self.output.bytes(),
            dropped_output_bytes: self.output.dropped_bytes(),
        }
    }
}

/// Secret-free snapshot of a session that can be serialized over IPC.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionSnapshot {
    pub id: String,
    pub saved_session_id: Option<String>,
    pub protocol: String,
    pub target_kind: TerminalTargetKind,
    pub host: String,
    pub port: u16,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub cols: u16,
    pub rows: u16,
    pub status: TerminalStatus,
    pub status_message: Option<String>,
    pub remote_address: Option<String>,
    pub created_at_ms: u64,
    pub connected_at_ms: Option<u64>,
    pub output_bytes: usize,
    pub dropped_output_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> TerminalConfig {
        TerminalConfig {
            protocol: "telnet".to_string(),
            host: "192.0.2.10".to_string(),
            port: 23,
            terminal_type: "xterm-256color".to_string(),
            timeout_seconds: 30,
            cols: 80,
            rows: 24,
        }
    }

    #[test]
    fn session_tracks_metadata_state_and_bounded_output() {
        let mut session = TerminalSession::new(
            "conn-1".to_string(),
            Some("session-1".to_string()),
            config(),
        );
        assert_eq!(session.status, TerminalStatus::Connecting);
        assert_eq!(session.target_kind, TerminalTargetKind::Session);
        assert!(session.connected_at_ms.is_none());

        session.set_status(
            TerminalStatus::Connected,
            Some("Connected".to_string()),
            Some("192.0.2.10:23".to_string()),
        );
        assert!(session.connected_at_ms.is_some());
        session.record_output(b"hello");

        let snapshot = session.snapshot();
        assert_eq!(snapshot.id, "conn-1");
        assert_eq!(snapshot.saved_session_id.as_deref(), Some("session-1"));
        assert_eq!(snapshot.protocol, "telnet");
        assert_eq!(snapshot.status, TerminalStatus::Connected);
        assert_eq!(snapshot.remote_address.as_deref(), Some("192.0.2.10:23"));
        assert_eq!(snapshot.output_bytes, 5);
        assert_eq!(snapshot.dropped_output_bytes, 0);
        assert_eq!(snapshot.connected_at_ms, session.connected_at_ms);

        let json = serde_json::to_value(&snapshot).expect("snapshot should serialize");
        assert_eq!(json["targetKind"], "session");
        assert_eq!(json["status"], "connected");
        assert_eq!(json["outputBytes"], 5);
        assert!(json.get("password").is_none());
    }

    #[test]
    fn temporary_sessions_use_temporary_target_kind() {
        let session = TerminalSession::new("conn-2".to_string(), None, config());
        assert_eq!(session.target_kind, TerminalTargetKind::Temporary);
        assert!(session.snapshot().saved_session_id.is_none());
    }

    #[test]
    fn credentials_and_resolved_config_redact_password_in_debug() {
        let credentials = TerminalCredentials {
            username: Some("admin".to_string()),
            password: Some("super-secret".to_string()),
        };
        let debug = format!("{credentials:?}");
        assert!(debug.contains("admin"));
        assert!(debug.contains("[redacted]"));
        assert!(!debug.contains("super-secret"));

        let resolved = ResolvedTerminalConfig {
            config: config(),
            credentials,
        };
        let debug = format!("{resolved:?}");
        assert!(debug.contains("192.0.2.10"));
        assert!(!debug.contains("super-secret"));
    }
}
