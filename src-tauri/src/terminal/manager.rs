use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::FutureExt;
use futures_util::select_biased;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, watch};
use tokio::time::MissedTickBehavior;

use crate::error::AppError;
use crate::terminal::error::{connection_inactive, invalid_terminal_id, manager_unavailable};
use crate::terminal::events::{EventSink, TerminalEvent};
use crate::terminal::input::validate_input;
use crate::terminal::output::{
    encode_output, TerminalOutputSnapshot, TerminalSearchResult, MAX_SEARCH_QUERY_CHARS,
    OUTPUT_BATCH_INTERVAL_MS, OUTPUT_BATCH_MAX_BYTES,
};
use crate::terminal::protocol;
use crate::terminal::session::{
    ResolvedTerminalConfig, TerminalConfig, TerminalCredentials, TerminalSession,
    TerminalSessionSnapshot,
};
use crate::terminal::state::TerminalStatus;
use crate::validation::{
    MAX_HOST_CHARS, MAX_PASSWORD_CHARS, MAX_TERMINAL_TYPE_CHARS, MAX_TIMEOUT_SECONDS,
    MAX_USERNAME_CHARS, MIN_TIMEOUT_SECONDS,
};

/// Maximum queued input/resize commands per terminal. Input beyond this
/// bound is rejected instead of growing memory without limit; the frontend
/// receives an explicit error and can retry after the remote drains output.
pub const COMMAND_QUEUE_CAPACITY: usize = 256;
/// Input waiting to be written to the remote socket is capped so large
/// pastes or slow links apply backpressure to the bounded command queue.
pub const MAX_PENDING_WRITE_BYTES: usize = 2 * 1024 * 1024;

enum Command {
    Data(Vec<u8>),
    Resize(u16, u16),
}

struct TerminalEntry {
    commands: mpsc::Sender<Command>,
    cancel: watch::Sender<bool>,
    session: Arc<Mutex<TerminalSession>>,
}

/// Central terminal lifecycle manager.
///
/// Owns every active native terminal session, routes input in FIFO order,
/// tracks connection state and cancellation handles, buffers bounded output,
/// and tears down background tasks on disconnect/shutdown. One terminal
/// disconnecting never affects unrelated sessions.
pub struct TerminalManager {
    sessions: Arc<Mutex<HashMap<String, TerminalEntry>>>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Validates an IPC connection/terminal identifier. The identifier is used
    /// as both the manager's unique terminal ID and the legacy `connectionId`
    /// field expected by the current frontend.
    pub fn validate_terminal_id(id: &str) -> Result<(), AppError> {
        if id.is_empty()
            || id.len() > 100
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(invalid_terminal_id());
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
    ) -> Result<ResolvedTerminalConfig, AppError> {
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
        Ok(ResolvedTerminalConfig {
            config: TerminalConfig {
                protocol: protocol::telnet::TELNET_PROTOCOL_ID.to_string(),
                host,
                port: port as u16,
                terminal_type,
                timeout_seconds,
                cols: cols.unwrap_or(80).clamp(1, 1000),
                rows: rows.unwrap_or(24).clamp(1, 1000),
            },
            credentials: TerminalCredentials { username, password },
        })
    }

    pub fn start_with_session(
        &self,
        terminal_id: String,
        saved_session_id: Option<String>,
        resolved: ResolvedTerminalConfig,
        sink: EventSink,
    ) -> Result<(), AppError> {
        Self::validate_terminal_id(&terminal_id)?;
        let ResolvedTerminalConfig {
            mut config,
            credentials,
        } = resolved;
        config.protocol = protocol::normalize_protocol(&config.protocol)?;

        let session = Arc::new(Mutex::new(TerminalSession::new(
            terminal_id.clone(),
            saved_session_id,
            config.clone(),
        )));
        let (command_tx, command_rx) = mpsc::channel(COMMAND_QUEUE_CAPACITY);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        {
            let mut sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
            if sessions.contains_key(&terminal_id) {
                return Err(AppError::Conflict(
                    "A terminal with this identifier is already active.".to_string(),
                ));
            }
            sessions.insert(
                terminal_id.clone(),
                TerminalEntry {
                    commands: command_tx,
                    cancel: cancel_tx,
                    session: Arc::clone(&session),
                },
            );
        }

        let registry = Arc::clone(&self.sessions);
        tauri::async_runtime::spawn(async move {
            run_connection(
                terminal_id,
                config,
                credentials,
                session,
                sink,
                command_rx,
                cancel_rx,
                registry,
            )
            .await;
        });
        Ok(())
    }

    /// Queues terminal input immediately without blocking or spawning.
    ///
    /// The command and channel are synchronous/FIFO so keystrokes and
    /// Backspace are enqueued in strict order even under fast typing. Input is
    /// encoded by the protocol layer and never logged because it may contain
    /// passwords or device secrets.
    pub fn send_input(&self, terminal_id: &str, input: &str) -> Result<(), AppError> {
        if input.is_empty() {
            return Ok(());
        }
        validate_input(input)?;
        let (sender, protocol_id) = {
            let sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
            let entry = sessions.get(terminal_id).ok_or_else(connection_inactive)?;
            let protocol_id = entry
                .session
                .lock()
                .map_err(|_| manager_unavailable())?
                .protocol
                .clone();
            (entry.commands.clone(), protocol_id)
        };
        let bytes = protocol::encode_input(&protocol_id, input)?;
        sender.try_send(Command::Data(bytes)).map_err(|error| match error {
            TrySendError::Full(_) => AppError::Conflict(
                "The terminal input queue is full. Wait for the remote host to catch up and try again."
                    .to_string(),
            ),
            TrySendError::Closed(_) => connection_inactive(),
        })
    }

    pub fn resize(&self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), AppError> {
        let cols = cols.clamp(1, 1000);
        let rows = rows.clamp(1, 1000);
        let sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
        if let Some(entry) = sessions.get(terminal_id) {
            if let Ok(mut session) = entry.session.lock() {
                session.config.cols = cols;
                session.config.rows = rows;
            }
            // Resize hints are best-effort and coalesced with session state;
            // dropping a stale hint when the queue is full is safe because the
            // next successful resize carries the latest dimensions.
            let _ = entry.commands.try_send(Command::Resize(cols, rows));
        }
        Ok(())
    }

    pub fn disconnect(&self, terminal_id: &str) -> Result<(), AppError> {
        let sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
        if let Some(entry) = sessions.get(terminal_id) {
            let _ = entry.cancel.send(true);
        }
        Ok(())
    }

    /// Cancels every active terminal that targets one of the supplied saved
    /// session identifiers, leaving temporary and unrelated tabs connected.
    pub fn disconnect_sessions<'a>(&self, session_ids: impl IntoIterator<Item = &'a str>) {
        let targets: HashSet<&str> = session_ids.into_iter().collect();
        if targets.is_empty() {
            return;
        }
        let Ok(sessions) = self.sessions.lock() else {
            return;
        };
        for entry in sessions.values() {
            let matches = entry
                .session
                .lock()
                .map(|session| {
                    session
                        .saved_session_id
                        .as_deref()
                        .is_some_and(|session_id| targets.contains(session_id))
                })
                .unwrap_or(false);
            if matches {
                let _ = entry.cancel.send(true);
            }
        }
    }

    /// Requests shutdown of all active terminals (used during app shutdown,
    /// backup restore and full application-data reset).
    pub fn shutdown_all(&self) {
        if let Ok(sessions) = self.sessions.lock() {
            for entry in sessions.values() {
                let _ = entry.cancel.send(true);
            }
        }
    }

    pub fn list_sessions(&self) -> Vec<TerminalSessionSnapshot> {
        let Ok(sessions) = self.sessions.lock() else {
            return Vec::new();
        };
        let mut snapshots: Vec<TerminalSessionSnapshot> = sessions
            .values()
            .filter_map(|entry| entry.session.lock().ok().map(|session| session.snapshot()))
            .collect();
        snapshots.sort_by(|left, right| {
            left.created_at_ms
                .cmp(&right.created_at_ms)
                .then_with(|| left.id.cmp(&right.id))
        });
        snapshots
    }

    pub fn output_snapshot(&self, terminal_id: &str) -> Result<TerminalOutputSnapshot, AppError> {
        let sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
        let entry = sessions
            .get(terminal_id)
            .ok_or_else(|| AppError::NotFound("The terminal is no longer active.".to_string()))?;
        let session = entry.session.lock().map_err(|_| manager_unavailable())?;
        Ok(session.output.snapshot())
    }

    /// Searches the bounded native output history for a terminal without
    /// touching the remote stream or renderer bytes.
    pub fn search_output(
        &self,
        terminal_id: &str,
        query: &str,
        case_sensitive: bool,
        max_results: usize,
    ) -> Result<TerminalSearchResult, AppError> {
        if query.is_empty() {
            return Err(AppError::Validation(
                "Search text must not be empty.".to_string(),
            ));
        }
        if query.chars().count() > MAX_SEARCH_QUERY_CHARS {
            return Err(AppError::Validation(format!(
                "Search text must be {MAX_SEARCH_QUERY_CHARS} characters or fewer."
            )));
        }
        let sessions = self.sessions.lock().map_err(|_| manager_unavailable())?;
        let entry = sessions
            .get(terminal_id)
            .ok_or_else(|| AppError::NotFound("The terminal is no longer active.".to_string()))?;
        let session = entry.session.lock().map_err(|_| manager_unavailable())?;
        Ok(session.output.search(query, case_sensitive, max_results))
    }

    #[allow(dead_code)]
    pub fn active_count(&self) -> usize {
        self.sessions
            .lock()
            .map(|sessions| sessions.len())
            .unwrap_or(0)
    }
}

impl Drop for TerminalManager {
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

fn publish_state(
    session_handle: &Arc<Mutex<TerminalSession>>,
    sink: &EventSink,
    terminal_id: &str,
    status: TerminalStatus,
    message: Option<String>,
    remote_address: Option<String>,
) {
    if let Ok(mut session) = session_handle.lock() {
        session.set_status(status, message.clone(), remote_address.clone());
    }
    sink(TerminalEvent::State {
        connection_id: terminal_id.to_string(),
        status,
        message,
        remote_address,
    });
}

struct RegistryGuard {
    terminal_id: String,
    registry: Arc<Mutex<HashMap<String, TerminalEntry>>>,
    active: bool,
}

impl RegistryGuard {
    fn new(terminal_id: String, registry: Arc<Mutex<HashMap<String, TerminalEntry>>>) -> Self {
        Self {
            terminal_id,
            registry,
            active: true,
        }
    }

    fn unregister(&mut self) {
        if !self.active {
            return;
        }
        if let Ok(mut sessions) = self.registry.lock() {
            sessions.remove(&self.terminal_id);
        }
        self.active = false;
    }
}

impl Drop for RegistryGuard {
    fn drop(&mut self) {
        self.unregister();
    }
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
    status: TerminalStatus,
    message: String,
    remote_address: Option<String>,
}

#[allow(clippy::too_many_arguments)]
async fn run_connection(
    terminal_id: String,
    config: TerminalConfig,
    credentials: TerminalCredentials,
    session_handle: Arc<Mutex<TerminalSession>>,
    sink: EventSink,
    mut commands: mpsc::Receiver<Command>,
    mut cancel: watch::Receiver<bool>,
    registry: Arc<Mutex<HashMap<String, TerminalEntry>>>,
) {
    publish_state(
        &session_handle,
        &sink,
        &terminal_id,
        TerminalStatus::Connecting,
        Some(format!("Connecting to {}:{}...", config.host, config.port)),
        None,
    );

    let mut registration = RegistryGuard::new(terminal_id.clone(), registry);
    let outcome = connect_and_stream(
        &terminal_id,
        &config,
        credentials,
        &sink,
        &session_handle,
        &mut commands,
        &mut cancel,
    )
    .await;

    // Remove the registration before announcing its final state so a client
    // can reconnect immediately, even when reusing the same terminal ID.
    registration.unregister();
    publish_state(
        &session_handle,
        &sink,
        &terminal_id,
        outcome.status,
        Some(outcome.message),
        outcome.remote_address,
    );
}

fn flush_output(terminal_id: &str, sink: &EventSink, pending: &mut Vec<u8>) {
    if pending.is_empty() {
        return;
    }
    let data = encode_output(pending);
    pending.clear();
    sink(TerminalEvent::Output {
        connection_id: terminal_id.to_string(),
        data,
    });
}

#[allow(clippy::too_many_arguments)]
async fn connect_and_stream(
    terminal_id: &str,
    config: &TerminalConfig,
    credentials: TerminalCredentials,
    sink: &EventSink,
    session_handle: &Arc<Mutex<TerminalSession>>,
    commands: &mut mpsc::Receiver<Command>,
    cancel: &mut watch::Receiver<bool>,
) -> TerminalOutcome {
    if *cancel.borrow() {
        return TerminalOutcome {
            status: TerminalStatus::Disconnected,
            message: "Connection cancelled.".to_string(),
            remote_address: None,
        };
    }

    let mut protocol = match protocol::create(
        &config.protocol,
        &config.terminal_type,
        config.cols,
        config.rows,
    ) {
        Ok(protocol) => protocol,
        Err(error) => {
            return TerminalOutcome {
                status: TerminalStatus::Error,
                message: error.to_string(),
                remote_address: None,
            };
        }
    };
    if let Ok(mut session) = session_handle.lock() {
        session.protocol = protocol.protocol_id().to_string();
    }

    let connect_future = Box::pin(tokio::time::timeout(
        Duration::from_secs(u64::from(config.timeout_seconds)),
        TcpStream::connect((config.host.as_str(), config.port)),
    ));

    let connect_result = select_biased! {
        changed = cancel.changed().fuse() => {
            if changed.is_err() || *cancel.borrow() {
                return TerminalOutcome {
                    status: TerminalStatus::Disconnected,
                    message: "Connection cancelled.".to_string(),
                    remote_address: None,
                };
            }
            return TerminalOutcome {
                status: TerminalStatus::Disconnected,
                message: "Disconnected.".to_string(),
                remote_address: None,
            };
        }
        result = connect_future.fuse() => result,
    };

    let stream = match connect_result {
        Err(_) => {
            return TerminalOutcome {
                status: TerminalStatus::Error,
                message: format!(
                    "Connection timed out after {} seconds.",
                    config.timeout_seconds
                ),
                remote_address: None,
            };
        }
        Ok(Err(error)) => {
            return TerminalOutcome {
                status: TerminalStatus::Error,
                message: friendly_connect_error(&error, &config.host, config.port),
                remote_address: None,
            };
        }
        Ok(Ok(stream)) => stream,
    };

    let _ = stream.set_nodelay(true);
    configure_keepalive(&stream);
    let remote_address = stream.peer_addr().ok().map(|address| address.to_string());
    publish_state(
        session_handle,
        sink,
        terminal_id,
        TerminalStatus::Connected,
        Some(format!("Connected to {}:{}", config.host, config.port)),
        remote_address.clone(),
    );

    let (mut reader, mut writer) = stream.into_split();
    let mut login = LoginAutomation::new(credentials);
    let mut buffer = [0u8; 8192];
    let mut pending_write: Vec<u8> = Vec::new();
    let mut pending_output: Vec<u8> = Vec::new();
    const WRITE_CHUNK_BYTES: usize = 256;
    let mut output_flush = tokio::time::interval(Duration::from_millis(OUTPUT_BATCH_INTERVAL_MS));
    output_flush.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let _ = output_flush.tick().await;

    loop {
        // Drain a small chunk when writable without ever starving reader.read()
        // (avoids TCP echo deadlock when sending long commands to OLTs/routers).
        if !pending_write.is_empty() {
            let chunk_len = pending_write.len().min(WRITE_CHUNK_BYTES);
            match writer.try_write(&pending_write[..chunk_len]) {
                Ok(written) if written > 0 => {
                    pending_write.drain(..written);
                }
                Ok(_) => {}
                Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => {
                    flush_output(terminal_id, sink, &mut pending_output);
                    return TerminalOutcome {
                        status: TerminalStatus::Error,
                        message: format!("The connection was lost while sending input: {error}"),
                        remote_address,
                    };
                }
            }
        }
        if pending_output.len() >= OUTPUT_BATCH_MAX_BYTES {
            flush_output(terminal_id, sink, &mut pending_output);
        }

        let writable_future = if pending_write.is_empty() {
            futures_util::future::Either::Left(std::future::pending::<std::io::Result<()>>())
        } else {
            futures_util::future::Either::Right(writer.writable())
        };
        // Backpressure: stop pulling queued input while the pending socket
        // write buffer is full; the bounded channel then rejects new input
        // with an explicit error instead of growing memory.
        let command_future = if pending_write.len() < MAX_PENDING_WRITE_BYTES {
            futures_util::future::Either::Left(commands.recv())
        } else {
            futures_util::future::Either::Right(std::future::pending())
        };

        select_biased! {
            changed = cancel.changed().fuse() => {
                let cancelled = changed.is_err() || *cancel.borrow();
                flush_output(terminal_id, sink, &mut pending_output);
                if cancelled {
                    let _ = writer.shutdown().await;
                    return TerminalOutcome {
                        status: TerminalStatus::Disconnected,
                        message: "Disconnected.".to_string(),
                        remote_address,
                    };
                }
            }
            // Always prioritize reading echoed output so long commands cannot deadlock.
            read = reader.read(&mut buffer).fuse() => {
                match read {
                    Ok(0) => {
                        flush_output(terminal_id, sink, &mut pending_output);
                        let _ = writer.shutdown().await;
                        return TerminalOutcome {
                            status: TerminalStatus::Disconnected,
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
                            if let Ok(mut session) = session_handle.lock() {
                                session.record_output(&outcome.output);
                            }
                            pending_output.extend_from_slice(&outcome.output);
                            if pending_output.len() >= OUTPUT_BATCH_MAX_BYTES {
                                flush_output(terminal_id, sink, &mut pending_output);
                            }
                        }
                    }
                    Err(error) => {
                        flush_output(terminal_id, sink, &mut pending_output);
                        if error.kind() == std::io::ErrorKind::TimedOut {
                            return TerminalOutcome {
                                status: TerminalStatus::Disconnected,
                                message: "The connection timed out.".to_string(),
                                remote_address,
                            };
                        }
                        return TerminalOutcome {
                            status: TerminalStatus::Error,
                            message: format!("The connection was lost: {error}"),
                            remote_address,
                        };
                    }
                }
            }
            command = command_future.fuse() => {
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
                        flush_output(terminal_id, sink, &mut pending_output);
                        let _ = writer.shutdown().await;
                        return TerminalOutcome {
                            status: TerminalStatus::Disconnected,
                            message: "Disconnected.".to_string(),
                            remote_address,
                        };
                    }
                }
            }
            ready = writable_future.fuse() => {
                if let Err(error) = ready {
                    flush_output(terminal_id, sink, &mut pending_output);
                    return TerminalOutcome {
                        status: TerminalStatus::Error,
                        message: format!(
                            "The connection was lost while waiting to send input: {error}"
                        ),
                        remote_address,
                    };
                }
            }
            _ = output_flush.tick().fuse() => {
                flush_output(terminal_id, sink, &mut pending_output);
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
    fn new(credentials: TerminalCredentials) -> Self {
        let username = credentials
            .username
            .filter(|value| !value.is_empty())
            .map(String::into_bytes);
        let password = credentials
            .password
            .filter(|value| !value.is_empty())
            .map(String::into_bytes);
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

    fn credentials(username: Option<&str>, password: Option<&str>) -> TerminalCredentials {
        TerminalCredentials {
            username: username.map(str::to_string),
            password: password.map(str::to_string),
        }
    }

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
    fn terminal_id_validation_rejects_unsafe_values() {
        assert!(TerminalManager::validate_terminal_id("3cf2b3a4-1").is_ok());
        assert!(TerminalManager::validate_terminal_id("").is_err());
        assert!(TerminalManager::validate_terminal_id("bad id").is_err());
        assert!(TerminalManager::validate_terminal_id("../x").is_err());
        assert!(TerminalManager::validate_terminal_id(&"a".repeat(101)).is_err());
    }

    #[test]
    fn temporary_validation_applies_defaults_and_redacts_debug() {
        let resolved = TerminalManager::validate_temporary(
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
        assert_eq!(resolved.config.protocol, "telnet");
        assert_eq!(resolved.config.host, "192.0.2.1");
        assert_eq!(resolved.config.port, 23);
        assert_eq!(resolved.credentials.username.as_deref(), Some("admin"));
        assert_eq!(
            resolved.credentials.password.as_deref(),
            Some("super-secret")
        );
        assert_eq!(resolved.config.terminal_type, "xterm-256color");
        assert_eq!(resolved.config.timeout_seconds, 30);
        assert_eq!((resolved.config.cols, resolved.config.rows), (80, 24));
        let debug = format!("{resolved:?}");
        assert!(!debug.contains("super-secret"));
        assert!(debug.contains("[redacted]"));

        assert!(
            TerminalManager::validate_temporary("", 23, None, None, None, None, None, None)
                .is_err()
        );
        assert!(TerminalManager::validate_temporary(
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
            TerminalManager::validate_temporary("host", 0, None, None, None, None, None, None)
                .is_err()
        );
        assert!(TerminalManager::validate_temporary(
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
    fn event_json_uses_camel_case_and_status_strings() {
        let event = TerminalEvent::Output {
            connection_id: "c1".to_string(),
            data: "aGk=".to_string(),
        };
        let json = serde_json::to_value(event).expect("event should serialize");
        assert_eq!(json["type"], "output");
        assert_eq!(json["connectionId"], "c1");
        assert_eq!(json["data"], "aGk=");
        let state = TerminalEvent::State {
            connection_id: "c1".to_string(),
            status: TerminalStatus::Error,
            message: Some("boom".to_string()),
            remote_address: None,
        };
        let json = serde_json::to_value(state).expect("state should serialize");
        assert_eq!(json["type"], "state");
        assert_eq!(json["status"], "error");
        assert_eq!(json["remoteAddress"], serde_json::Value::Null);
    }

    #[test]
    fn manager_routes_empty_input_and_reports_inactive_terminals() {
        let manager = TerminalManager::new();
        manager
            .send_input("missing", "")
            .expect("empty input is a no-op");
        let error = manager
            .send_input("missing", "ls\r")
            .expect_err("unknown terminal should fail");
        assert!(matches!(error, AppError::Network(_)));
        assert_eq!(manager.active_count(), 0);
        assert!(manager.list_sessions().is_empty());
        assert!(manager.output_snapshot("missing").is_err());
        assert!(manager.disconnect("missing").is_ok());
        assert!(manager.resize("missing", 100, 30).is_ok());
    }

    #[test]
    fn login_automation_waits_for_prompts_and_clears_secrets() {
        let mut login = LoginAutomation::new(credentials(Some("admin"), Some("secret-pass")));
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
    }

    #[test]
    fn login_automation_without_username_waits_for_password_only() {
        let mut login = LoginAutomation::new(credentials(None, Some("only-pass")));
        assert!(login.on_output(b"login:").is_none());
        assert_eq!(
            login.on_output(b"Password: ").expect("password prompt"),
            b"only-pass\r\n"
        );
    }

    async fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(
                tokio::time::Instant::now() < deadline,
                "condition was not met before timeout"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn test_resolved(port: u16) -> ResolvedTerminalConfig {
        TerminalManager::validate_temporary(
            "127.0.0.1",
            i64::from(port),
            None,
            None,
            None,
            Some(5),
            Some(80),
            Some(24),
        )
        .expect("local test config should validate")
    }

    #[test]
    fn manager_streams_input_output_and_cleans_up_connection() {
        tauri::async_runtime::block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("listener should bind");
            let port = listener.local_addr().expect("local addr").port();
            let server = tauri::async_runtime::spawn(async move {
                let (mut stream, _) = listener.accept().await.expect("accept");
                let mut received = Vec::new();
                let mut chunk = [0u8; 64];
                while !received.ends_with(b"\r\n") {
                    let count = stream.read(&mut chunk).await.expect("read input");
                    assert!(count > 0, "client closed before sending input");
                    received.extend_from_slice(&chunk[..count]);
                }
                stream.write_all(b"world").await.expect("write output");
                let mut quit = Vec::new();
                while !quit.ends_with(b"\r\n") {
                    let count = stream.read(&mut chunk).await.expect("read quit");
                    assert!(count > 0, "client closed before quit");
                    quit.extend_from_slice(&chunk[..count]);
                }
                (received, quit)
            });

            let events = Arc::new(Mutex::new(Vec::new()));
            let sink_events = Arc::clone(&events);
            let sink: EventSink = Arc::new(move |event| {
                sink_events.lock().expect("events mutex").push(event);
            });

            let manager = TerminalManager::new();
            manager
                .start_with_session(
                    "conn-test".to_string(),
                    None,
                    test_resolved(port),
                    Arc::clone(&sink),
                )
                .expect("connection should start");
            wait_until(|| {
                manager
                    .list_sessions()
                    .first()
                    .is_some_and(|session| session.status == TerminalStatus::Connected)
            })
            .await;

            // Duplicate terminal IDs are rejected while active.
            let duplicate = manager.start_with_session(
                "conn-test".to_string(),
                None,
                test_resolved(port),
                sink,
            );
            assert!(matches!(duplicate, Err(AppError::Conflict(_))));

            manager
                .send_input("conn-test", "hello\r")
                .expect("input should queue");
            wait_until(|| {
                manager
                    .output_snapshot("conn-test")
                    .is_ok_and(|snapshot| snapshot.data == encode_output(b"world"))
            })
            .await;

            let snapshot = manager
                .list_sessions()
                .into_iter()
                .next()
                .expect("session is listed");
            assert_eq!(
                snapshot.target_kind,
                crate::terminal::session::TerminalTargetKind::Temporary
            );
            assert_eq!(snapshot.output_bytes, 5);
            assert!(snapshot.connected_at_ms.is_some());

            manager
                .send_input("conn-test", "quit\r")
                .expect("quit input should queue");
            let (received, quit) = server.await.expect("server task should finish");
            assert_eq!(received, b"hello\r\n");
            assert_eq!(quit, b"quit\r\n");

            wait_until(|| {
                let disconnected = events
                    .lock()
                    .map(|recorded| {
                        recorded.iter().any(|event| {
                            matches!(
                                event,
                                TerminalEvent::State {
                                    status: TerminalStatus::Disconnected,
                                    ..
                                }
                            )
                        })
                    })
                    .unwrap_or(false);
                manager.active_count() == 0 && disconnected
            })
            .await;

            let recorded = events.lock().expect("events mutex");
            assert!(recorded.iter().any(|event| matches!(
                event,
                TerminalEvent::Output { connection_id, data }
                    if connection_id == "conn-test" && data == "d29ybGQ="
            )));
            assert!(recorded.iter().any(|event| matches!(
                event,
                TerminalEvent::State {
                    status: TerminalStatus::Connected,
                    ..
                }
            )));
            assert!(recorded.iter().any(|event| matches!(
                event,
                TerminalEvent::State {
                    status: TerminalStatus::Disconnected,
                    ..
                }
            )));
        });
    }
    #[test]
    fn bounded_command_queue_rejects_input_when_full() {
        let manager = TerminalManager::new();
        let resolved = test_resolved(23);
        let session = Arc::new(Mutex::new(TerminalSession::new(
            "queued".to_string(),
            None,
            resolved.config.clone(),
        )));
        let (command_tx, _command_rx) = mpsc::channel(1);
        let (cancel_tx, _cancel_rx) = watch::channel(false);
        manager.sessions.lock().expect("sessions mutex").insert(
            "queued".to_string(),
            TerminalEntry {
                commands: command_tx,
                cancel: cancel_tx,
                session,
            },
        );
        manager
            .send_input("queued", "first\r")
            .expect("first command fits in the queue");
        let error = manager
            .send_input("queued", "second\r")
            .expect_err("second command should be rejected while the queue is full");
        assert!(matches!(error, AppError::Conflict(_)));
        // Resize hints are best-effort and never fail on a full queue.
        manager
            .resize("queued", 120, 40)
            .expect("resize stays best-effort");
    }

    #[test]
    fn output_is_batched_into_bounded_events_without_loss() {
        tauri::async_runtime::block_on(async {
            let payload: Vec<u8> = (0..(64 * 1024))
                .map(|index| b'a' + (index % 26) as u8)
                .collect();
            let expected_payload = payload.clone();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("listener should bind");
            let port = listener.local_addr().expect("local addr").port();
            let (release_tx, release_rx) = tokio::sync::oneshot::channel::<()>();
            let server = tauri::async_runtime::spawn(async move {
                let (mut stream, _) = listener.accept().await.expect("accept");
                stream.write_all(&payload).await.expect("write payload");
                // Hold the connection open until the test finishes searching so
                // EOF/close is not what flushes output and the session remains
                // active for native search assertions.
                let _ = release_rx.await;
            });

            let events = Arc::new(Mutex::new(Vec::new()));
            let sink_events = Arc::clone(&events);
            let sink: EventSink = Arc::new(move |event| {
                sink_events.lock().expect("events mutex").push(event);
            });
            let manager = TerminalManager::new();
            manager
                .start_with_session("batch-test".to_string(), None, test_resolved(port), sink)
                .expect("connection should start");
            wait_until(|| {
                manager
                    .output_snapshot("batch-test")
                    .is_ok_and(|snapshot| snapshot.total_bytes >= expected_payload.len() as u64)
            })
            .await;

            {
                let recorded = events.lock().expect("events mutex");
                let output_events: Vec<(String, usize)> = recorded
                    .iter()
                    .filter_map(|event| match event {
                        TerminalEvent::Output { data, .. } => {
                            use base64::Engine;
                            let decoded = base64::engine::general_purpose::STANDARD
                                .decode(data)
                                .expect("base64 output");
                            Some((
                                String::from_utf8_lossy(&decoded).into_owned(),
                                decoded.len(),
                            ))
                        }
                        _ => None,
                    })
                    .collect();
                let combined: String = output_events
                    .iter()
                    .map(|(data, _)| data.as_str())
                    .collect();
                assert_eq!(combined.len(), expected_payload.len());
                assert_eq!(combined.as_bytes(), expected_payload.as_slice());
                assert!(
                    !output_events.is_empty(),
                    "at least one output batch should be emitted"
                );
                assert!(
                    output_events
                        .iter()
                        .all(|(_, len)| *len <= OUTPUT_BATCH_MAX_BYTES),
                    "each batched event must respect the batch size bound"
                );
                let search = manager
                    .search_output("batch-test", "abc", true, 5)
                    .expect("native search should work");
                assert!(search.total_matches > 0);
                assert!(search.returned_matches <= 5);
            }
            let _ = release_tx.send(());
            server.await.expect("server task should finish");
        });
    }
}
