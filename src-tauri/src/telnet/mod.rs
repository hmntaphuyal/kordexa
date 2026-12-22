pub mod protocol;

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::future::FutureExt;
use futures_util::select_biased;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

use crate::error::AppError;
use crate::validation::{
    MAX_HOST_CHARS, MAX_PASSWORD_CHARS, MAX_TERMINAL_TYPE_CHARS, MAX_TIMEOUT_SECONDS,
    MAX_USERNAME_CHARS, MIN_TIMEOUT_SECONDS,
};
use protocol::{encode_input, TelnetProtocol};

pub type EventSink = Arc<dyn Fn(TelnetEvent) + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TelnetEvent {
    #[serde(rename_all = "camelCase")]
    Output { connection_id: String, data: String },
    #[serde(rename_all = "camelCase")]
    State {
        connection_id: String,
        status: String,
        message: Option<String>,
        remote_address: Option<String>,
    },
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

#[derive(Clone)]
pub struct TelnetConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub cols: u16,
    pub rows: u16,
}

impl fmt::Debug for TelnetConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TelnetConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("terminal_type", &self.terminal_type)
            .field("timeout_seconds", &self.timeout_seconds)
            .field("cols", &self.cols)
            .field("rows", &self.rows)
            .finish()
    }
}

enum Command {
    Data(Vec<u8>),
    Resize(u16, u16),
}

#[derive(Clone)]
struct ConnectionHandle {
    commands: mpsc::Sender<Command>,
    cancel: watch::Sender<bool>,
}

/// Owns active Telnet connection tasks. Each connection is independent and is
/// removed from the table when its task ends or is cancelled.
pub struct TelnetManager {
    connections: Arc<Mutex<HashMap<String, ConnectionHandle>>>,
    session_targets: Arc<Mutex<HashMap<String, String>>>,
}

impl Default for TelnetManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TelnetManager {
    pub fn new() -> Self {
        Self {
            connections: Arc::new(Mutex::new(HashMap::new())),
            session_targets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn validate_connection_id(id: &str) -> Result<(), AppError> {
        if id.is_empty()
            || id.len() > 100
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(AppError::Validation(
                "Invalid connection identifier.".to_string(),
            ));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn validate_temporary(
        host: &str,
        port: i64,
        username: Option<String>,
        password: Option<String>,
        terminal_type: Option<String>,
        timeout_seconds: Option<i64>,
        cols: Option<u16>,
        rows: Option<u16>,
    ) -> Result<TelnetConfig, AppError> {
        let host = validate_host(host)?;
        if !(1..=65535).contains(&port) {
            return Err(AppError::Validation(
                "Port must be a whole number between 1 and 65535.".to_string(),
            ));
        }
        let username = validate_optional_text("Username", username, MAX_USERNAME_CHARS)?;
        let password = match password {
            Some(raw) if !raw.is_empty() => {
                if raw.chars().count() > MAX_PASSWORD_CHARS {
                    return Err(AppError::Validation(format!(
                        "Password must be {MAX_PASSWORD_CHARS} characters or fewer."
                    )));
                }
                if raw.contains('\0') {
                    return Err(AppError::Validation(
                        "Password must not contain NUL characters.".to_string(),
                    ));
                }
                Some(raw)
            }
            _ => None,
        };
        let terminal_type = match validate_optional_text(
            "Terminal type",
            terminal_type,
            MAX_TERMINAL_TYPE_CHARS,
        )? {
            Some(value) => value,
            None => "xterm-256color".to_string(),
        };
        let timeout_seconds = match timeout_seconds {
            Some(value) if (MIN_TIMEOUT_SECONDS..=MAX_TIMEOUT_SECONDS).contains(&value) => {
                value as u32
            }
            Some(_) => {
                return Err(AppError::Validation(
                    "Timeout must be between 1 and 3600 seconds.".to_string(),
                ));
            }
            None => 30,
        };
        Ok(TelnetConfig {
            host,
            port: port as u16,
            username,
            password,
            terminal_type,
            timeout_seconds,
            cols: cols.unwrap_or(80).clamp(1, 1000),
            rows: rows.unwrap_or(24).clamp(1, 1000),
        })
    }

    pub fn start_with_session(
        &self,
        connection_id: String,
        session_id: Option<String>,
        config: TelnetConfig,
        sink: EventSink,
    ) -> Result<(), AppError> {
        Self::validate_connection_id(&connection_id)?;
        let mut connections = self
            .connections
            .lock()
            .map_err(|_| AppError::Network("The connection manager is unavailable.".to_string()))?;
        if connections.contains_key(&connection_id) {
            return Err(AppError::Conflict(
                "A connection with this identifier is already active.".to_string(),
            ));
        }
        let (command_tx, command_rx) = mpsc::channel(512);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        connections.insert(
            connection_id.clone(),
            ConnectionHandle {
                commands: command_tx,
                cancel: cancel_tx,
            },
        );
        if let Some(session_id) = session_id {
            if let Ok(mut targets) = self.session_targets.lock() {
                targets.insert(connection_id.clone(), session_id);
            }
        }
        drop(connections);

        let registry = self.connections.clone();
        let session_targets = self.session_targets.clone();
        tauri::async_runtime::spawn(async move {
            run_connection(
                connection_id,
                config,
                sink,
                command_rx,
                cancel_rx,
                registry,
                session_targets,
            )
            .await;
        });
        Ok(())
    }

    pub async fn send_input(&self, connection_id: &str, input: &str) -> Result<(), AppError> {
        if input.is_empty() {
            return Ok(());
        }
        let sender = {
            let connections = self.connections.lock().map_err(|_| {
                AppError::Network("The connection manager is unavailable.".to_string())
            })?;
            connections
                .get(connection_id)
                .map(|handle| handle.commands.clone())
        };
        let Some(sender) = sender else {
            return Err(AppError::Network(
                "The connection is no longer active.".to_string(),
            ));
        };
        sender
            .send(Command::Data(encode_input(input)))
            .await
            .map_err(|_| AppError::Network("The connection is no longer active.".to_string()))
    }

    pub fn resize(&self, connection_id: &str, cols: u16, rows: u16) -> Result<(), AppError> {
        let connections = self
            .connections
            .lock()
            .map_err(|_| AppError::Network("The connection manager is unavailable.".to_string()))?;
        if let Some(handle) = connections.get(connection_id) {
            let _ = handle
                .commands
                .try_send(Command::Resize(cols.clamp(1, 1000), rows.clamp(1, 1000)));
        }
        Ok(())
    }

    pub fn disconnect(&self, connection_id: &str) -> Result<(), AppError> {
        let connections = self
            .connections
            .lock()
            .map_err(|_| AppError::Network("The connection manager is unavailable.".to_string()))?;
        if let Some(handle) = connections.get(connection_id) {
            let _ = handle.cancel.send(true);
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn active_count(&self) -> usize {
        self.connections
            .lock()
            .map(|connections| connections.len())
            .unwrap_or(0)
    }

    /// Requests shutdown of all active connections (used during app shutdown
    /// and full application-data reset).
    pub fn shutdown_all(&self) {
        if let Ok(connections) = self.connections.lock() {
            for handle in connections.values() {
                let _ = handle.cancel.send(true);
            }
        }
    }

    /// Cancels every active connection that targets one of the supplied saved
    /// session identifiers, leaving temporary and unrelated tabs connected.
    pub fn disconnect_sessions<'a>(&self, session_ids: impl IntoIterator<Item = &'a str>) {
        let targets: std::collections::HashSet<&str> = session_ids.into_iter().collect();
        if targets.is_empty() {
            return;
        }
        let Ok(connections) = self.connections.lock() else {
            return;
        };
        let Ok(session_targets) = self.session_targets.lock() else {
            return;
        };
        for (connection_id, handle) in connections.iter() {
            if let Some(session_id) = session_targets.get(connection_id) {
                if targets.contains(session_id.as_str()) {
                    let _ = handle.cancel.send(true);
                }
            }
        }
    }
}

impl Drop for TelnetManager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

fn validate_host(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Host is required.".to_string()));
    }
    if trimmed.chars().count() > MAX_HOST_CHARS {
        return Err(AppError::Validation(format!(
            "Host must be {MAX_HOST_CHARS} characters or fewer."
        )));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(
            "Host must not contain control characters.".to_string(),
        ));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(AppError::Validation(
            "Host must not contain spaces.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_text(
    label: &str,
    value: Option<String>,
    max_chars: usize,
) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_chars {
        return Err(AppError::Validation(format!(
            "{label} must be {max_chars} characters or fewer."
        )));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(format!(
            "{label} must not contain control characters."
        )));
    }
    Ok(Some(trimmed.to_string()))
}

fn emit_state(
    sink: &EventSink,
    connection_id: &str,
    status: &str,
    message: Option<String>,
    remote_address: Option<String>,
) {
    sink(TelnetEvent::State {
        connection_id: connection_id.to_string(),
        status: status.to_string(),
        message,
        remote_address,
    });
}

/// Enables bounded TCP keepalive probes so silently dropped idle links (for
/// example OLT sessions expired behind NAT or a dead VPN path) eventually
/// surface as a disconnected terminal instead of appearing connected forever.
fn configure_keepalive(stream: &TcpStream) {
    let socket = socket2::SockRef::from(stream);
    let keepalive = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(60))
        .with_interval(Duration::from_secs(15))
        .with_retries(3);
    if let Err(error) = socket.set_tcp_keepalive(&keepalive) {
        // Keepalive tuning is best-effort; the connection still works with
        // the OS default if a platform rejects a parameter.
        let _ = error;
    }
}

fn friendly_connect_error(error: &std::io::Error, host: &str, port: u16) -> String {
    match error.kind() {
        std::io::ErrorKind::ConnectionRefused => format!(
            "Connection refused by {host}:{port}. Make sure a Telnet service is listening on that port."
        ),
        std::io::ErrorKind::TimedOut => format!(
            "Connection to {host}:{port} timed out. Check the host address, port and network/VPN connectivity."
        ),
        std::io::ErrorKind::NotFound => {
            format!("Host {host} could not be found. Check the hostname or IP address.")
        }
        std::io::ErrorKind::PermissionDenied => format!(
            "Permission denied while connecting to {host}:{port}. Check firewall or local security settings."
        ),
        std::io::ErrorKind::AddrNotAvailable => format!(
            "No local network route is available to reach {host}:{port}."
        ),
        std::io::ErrorKind::NetworkUnreachable => format!(
            "Network is unreachable while connecting to {host}:{port}. Check network/VPN connectivity."
        ),
        std::io::ErrorKind::HostUnreachable => format!(
            "No route to host {host}:{port}. Check network/VPN connectivity."
        ),
        _ => format!("Unable to connect to {host}:{port}: {error}"),
    }
}

struct TerminalOutcome {
    status: &'static str,
    message: String,
    remote_address: Option<String>,
}

async fn run_connection(
    connection_id: String,
    config: TelnetConfig,
    sink: EventSink,
    mut commands: mpsc::Receiver<Command>,
    mut cancel: watch::Receiver<bool>,
    registry: Arc<Mutex<HashMap<String, ConnectionHandle>>>,
    session_targets: Arc<Mutex<HashMap<String, String>>>,
) {
    emit_state(
        &sink,
        &connection_id,
        "connecting",
        Some(format!("Connecting to {}:{}...", config.host, config.port)),
        None,
    );

    let outcome =
        connect_and_stream(&connection_id, &config, &sink, &mut commands, &mut cancel).await;

    // Remove the connection before announcing its terminal state so a client
    // can reconnect immediately even if it reuses an identifier.
    if let Ok(mut connections) = registry.lock() {
        connections.remove(&connection_id);
    }
    if let Ok(mut targets) = session_targets.lock() {
        targets.remove(&connection_id);
    }
    emit_state(
        &sink,
        &connection_id,
        outcome.status,
        Some(outcome.message),
        outcome.remote_address,
    );
}

async fn connect_and_stream(
    connection_id: &str,
    config: &TelnetConfig,
    sink: &EventSink,
    commands: &mut mpsc::Receiver<Command>,
    cancel: &mut watch::Receiver<bool>,
) -> TerminalOutcome {
    if *cancel.borrow() {
        return TerminalOutcome {
            status: "disconnected",
            message: "Connection cancelled.".to_string(),
            remote_address: None,
        };
    }
    let connect_future = Box::pin(tokio::time::timeout(
        Duration::from_secs(u64::from(config.timeout_seconds)),
        TcpStream::connect((config.host.as_str(), config.port)),
    ));

    let connect_result = select_biased! {
        changed = cancel.changed().fuse() => {
            if changed.is_err() || *cancel.borrow() {
                return TerminalOutcome {
                    status: "disconnected",
                    message: "Connection cancelled.".to_string(),
                    remote_address: None,
                };
            }
            return TerminalOutcome {
                status: "disconnected",
                message: "Disconnected.".to_string(),
                remote_address: None,
            };
        }
        result = connect_future.fuse() => result,
    };

    let stream = match connect_result {
        Err(_) => {
            return TerminalOutcome {
                status: "error",
                message: format!(
                    "Connection timed out after {} seconds.",
                    config.timeout_seconds
                ),
                remote_address: None,
            };
        }
        Ok(Err(error)) => {
            return TerminalOutcome {
                status: "error",
                message: friendly_connect_error(&error, &config.host, config.port),
                remote_address: None,
            };
        }
        Ok(Ok(stream)) => stream,
    };

    let _ = stream.set_nodelay(true);
    configure_keepalive(&stream);
    let remote_address = stream.peer_addr().ok().map(|address| address.to_string());
    emit_state(
        sink,
        connection_id,
        "connected",
        Some(format!("Connected to {}:{}", config.host, config.port)),
        remote_address.clone(),
    );

    let (mut reader, mut writer) = stream.into_split();
    let mut protocol = TelnetProtocol::new(&config.terminal_type, config.cols, config.rows);
    let mut login = LoginAutomation::new(config);
    let mut buffer = [0u8; 8192];
    let mut pending_write: VecDeque<u8> = VecDeque::new();
    const WRITE_CHUNK_BYTES: usize = 256;

    loop {
        // Drain a small chunk when writable without ever starving reader.read()
        // (avoids TCP echo deadlock when sending long commands to OLTs/routers).
        if !pending_write.is_empty() {
            let mut chunk = [0u8; WRITE_CHUNK_BYTES];
            let chunk_len = pending_write.len().min(WRITE_CHUNK_BYTES);
            for (i, slot) in chunk[..chunk_len].iter_mut().enumerate() {
                *slot = pending_write[i];
            }
            match writer.try_write(&chunk[..chunk_len]) {
                Ok(written) if written > 0 => {
                    pending_write.drain(..written);
                }
                Ok(_) => {}
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => {
                    return TerminalOutcome {
                        status: "error",
                        message: format!("The connection was lost while sending input: {error}"),
                        remote_address,
                    };
                }
            }
        }

        let writable_future = if pending_write.is_empty() {
            futures_util::future::Either::Left(std::future::pending::<std::io::Result<()>>())
        } else {
            futures_util::future::Either::Right(writer.writable())
        };

        select_biased! {
            changed = cancel.changed().fuse() => {
                let cancelled = changed.is_err() || *cancel.borrow();
                if cancelled {
                    let _ = writer.shutdown().await;
                    return TerminalOutcome {
                        status: "disconnected",
                        message: "Disconnected.".to_string(),
                        remote_address,
                    };
                }
            }
            // Always prioritize reading echoed output so long commands cannot deadlock.
            read = reader.read(&mut buffer).fuse() => {
                match read {
                    Ok(0) => {
                        let _ = writer.shutdown().await;
                        return TerminalOutcome {
                            status: "disconnected",
                            message: "The remote host closed the connection.".to_string(),
                            remote_address,
                        };
                    }
                    Ok(count) => {
                        let outcome = protocol.feed(&buffer[..count]);
                        if !outcome.responses.is_empty() {
                            pending_write.extend(outcome.responses);
                        }
                        if !outcome.output.is_empty() {
                            if let Some(login_response) = login.on_output(&outcome.output) {
                                pending_write.extend(login_response);
                            }
                            sink(TelnetEvent::Output {
                                connection_id: connection_id.to_string(),
                                data: BASE64.encode(&outcome.output),
                            });
                        }
                    }
                    Err(error) => {
                        if error.kind() == std::io::ErrorKind::TimedOut {
                            return TerminalOutcome {
                                status: "disconnected",
                                message: "The connection timed out.".to_string(),
                                remote_address,
                            };
                        }
                        return TerminalOutcome {
                            status: "error",
                            message: format!("The connection was lost: {error}"),
                            remote_address,
                        };
                    }
                }
            }
            command = commands.recv().fuse() => {
                match command {
                    Some(Command::Data(bytes)) => {
                        pending_write.extend(bytes);
                    }
                    Some(Command::Resize(cols, rows)) => {
                        if let Some(frame) = protocol.update_window_size(cols, rows) {
                            pending_write.extend(frame);
                        }
                    }
                    None => {
                        let _ = writer.shutdown().await;
                        return TerminalOutcome {
                            status: "disconnected",
                            message: "Disconnected.".to_string(),
                            remote_address,
                        };
                    }
                }
            }
            ready = writable_future.fuse() => {
                if let Err(error) = ready {
                    return TerminalOutcome {
                        status: "error",
                        message: format!("The connection was lost while waiting to send input: {error}"),
                        remote_address,
                    };
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoginStage {
    WaitingUsername,
    WaitingPassword,
    Done,
}

/// Best-effort Telnet login prompt handling. Credentials stay only in this
/// in-memory struct for the lifetime of the connection task; they are never
/// logged, included in events or written to disk.
struct LoginAutomation {
    username: Option<Vec<u8>>,
    password: Option<Vec<u8>>,
    stage: LoginStage,
    tail: Vec<u8>,
}

impl LoginAutomation {
    fn new(config: &TelnetConfig) -> Self {
        let username = config
            .username
            .as_ref()
            .filter(|value| !value.is_empty())
            .map(|value| value.as_bytes().to_vec());
        let password = config
            .password
            .as_ref()
            .filter(|value| !value.is_empty())
            .map(|value| value.as_bytes().to_vec());
        let stage = if username.is_some() {
            LoginStage::WaitingUsername
        } else if password.is_some() {
            LoginStage::WaitingPassword
        } else {
            LoginStage::Done
        };
        Self {
            username,
            password,
            stage,
            tail: Vec::new(),
        }
    }

    fn on_output(&mut self, output: &[u8]) -> Option<Vec<u8>> {
        if self.stage == LoginStage::Done {
            return None;
        }
        for &byte in output {
            if self.tail.len() >= 512 {
                self.tail.drain(..self.tail.len() - 511);
            }
            self.tail.push(byte);
        }
        let tail = String::from_utf8_lossy(&self.tail).to_ascii_lowercase();
        let trimmed = tail.trim_end();
        let prompt = match self.stage {
            LoginStage::WaitingUsername => {
                trimmed.ends_with("login:") || trimmed.ends_with("username:")
            }
            LoginStage::WaitingPassword => trimmed.ends_with("password:"),
            LoginStage::Done => false,
        };
        if !prompt {
            return None;
        }
        let mut response = match self.stage {
            LoginStage::WaitingUsername => self.username.take()?,
            LoginStage::WaitingPassword => self.password.take()?,
            LoginStage::Done => return None,
        };
        response.extend_from_slice(b"\r\n");
        self.tail.clear();
        self.stage = match self.stage {
            LoginStage::WaitingUsername if self.password.is_some() => LoginStage::WaitingPassword,
            LoginStage::WaitingUsername | LoginStage::WaitingPassword => LoginStage::Done,
            LoginStage::Done => LoginStage::Done,
        };
        if self.stage == LoginStage::Done {
            self.username = None;
            self.password = None;
        }
        Some(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_errors_are_actionable_and_include_target() {
        let refused = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "refused");
        let message = friendly_connect_error(&refused, "192.0.2.10", 23);
        assert!(message.contains("192.0.2.10:23"));
        assert!(message.contains("Connection refused"));

        let timed_out = std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out");
        let message = friendly_connect_error(&timed_out, "192.0.2.10", 2323);
        assert!(message.contains("timed out"));
        assert!(message.contains("192.0.2.10:2323"));

        let other = std::io::Error::other("no route to host");
        let message = friendly_connect_error(&other, "192.0.2.10", 23);
        assert!(message.contains("Unable to connect to 192.0.2.10:23"));
        assert!(message.contains("no route to host"));
    }

    #[test]
    fn connection_id_validation_rejects_unsafe_values() {
        assert!(TelnetManager::validate_connection_id("3cf2b3a4-1").is_ok());
        assert!(TelnetManager::validate_connection_id("").is_err());
        assert!(TelnetManager::validate_connection_id("bad id").is_err());
        assert!(TelnetManager::validate_connection_id("../x").is_err());
        assert!(TelnetManager::validate_connection_id(&"a".repeat(101)).is_err());
    }

    #[test]
    fn temporary_validation_applies_defaults_and_redacts_debug() {
        let config = TelnetManager::validate_temporary(
            "192.0.2.1",
            23,
            Some(" admin ".to_string()),
            Some("super-secret".to_string()),
            None,
            None,
            None,
            None,
        )
        .expect("valid temporary config");
        assert_eq!(config.host, "192.0.2.1");
        assert_eq!(config.port, 23);
        assert_eq!(config.username.as_deref(), Some("admin"));
        assert_eq!(config.password.as_deref(), Some("super-secret"));
        assert_eq!(config.terminal_type, "xterm-256color");
        assert_eq!(config.timeout_seconds, 30);
        assert_eq!((config.cols, config.rows), (80, 24));
        let debug = format!("{config:?}");
        assert!(!debug.contains("super-secret"));
        assert!(debug.contains("[redacted]"));

        assert!(
            TelnetManager::validate_temporary("", 23, None, None, None, None, None, None).is_err()
        );
        assert!(TelnetManager::validate_temporary(
            "host name",
            23,
            None,
            None,
            None,
            None,
            None,
            None
        )
        .is_err());
        assert!(
            TelnetManager::validate_temporary("host", 0, None, None, None, None, None, None)
                .is_err()
        );
        assert!(TelnetManager::validate_temporary(
            "host",
            23,
            None,
            None,
            None,
            Some(0),
            None,
            None
        )
        .is_err());
    }

    #[test]
    fn event_json_uses_camel_case() {
        let event = TelnetEvent::Output {
            connection_id: "c1".to_string(),
            data: "aGk=".to_string(),
        };
        let json = serde_json::to_value(event).expect("event should serialize");
        assert_eq!(json["type"], "output");
        assert_eq!(json["connectionId"], "c1");
        assert_eq!(json["data"], "aGk=");
        let state = TelnetEvent::State {
            connection_id: "c1".to_string(),
            status: "error".to_string(),
            message: Some("boom".to_string()),
            remote_address: None,
        };
        let json = serde_json::to_value(state).expect("state should serialize");
        assert_eq!(json["type"], "state");
        assert_eq!(json["status"], "error");
        assert_eq!(json["remoteAddress"], serde_json::Value::Null);
    }

    #[test]
    fn login_automation_waits_for_prompts_and_clears_secrets() {
        let config = TelnetConfig {
            host: "host".to_string(),
            port: 23,
            username: Some("admin".to_string()),
            password: Some("secret-pass".to_string()),
            terminal_type: "xterm-256color".to_string(),
            timeout_seconds: 30,
            cols: 80,
            rows: 24,
        };
        let mut login = LoginAutomation::new(&config);
        assert!(login.on_output(b"Welcome\r\n").is_none());
        assert_eq!(
            login.on_output(b"Username: ").expect("username prompt"),
            b"admin\r\n"
        );
        assert!(login.on_output(b"admin\r\n").is_none());
        assert_eq!(
            login.on_output(b"\r\nPassword:").expect("password prompt"),
            b"secret-pass\r\n"
        );
        assert!(login.on_output(b"Password:").is_none());
        assert!(login.username.is_none());
        assert!(login.password.is_none());

        // The password never appears in event/config debug output.
        assert!(!format!("{config:?}").contains("secret-pass"));
    }

    #[test]
    fn login_automation_without_username_waits_for_password_only() {
        let config = TelnetConfig {
            host: "host".to_string(),
            port: 23,
            username: None,
            password: Some("only-pass".to_string()),
            terminal_type: "xterm-256color".to_string(),
            timeout_seconds: 30,
            cols: 80,
            rows: 24,
        };
        let mut login = LoginAutomation::new(&config);
        assert!(login.on_output(b"login:").is_none());
        assert_eq!(
            login.on_output(b"Password: ").expect("password prompt"),
            b"only-pass\r\n"
        );
    }
}
