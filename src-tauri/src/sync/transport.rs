#![allow(dead_code)]
//! Peer-to-peer transport abstraction and TCP JSON-line implementation.
//!
//! Keeps networking strictly decoupled from versioning, permissions, and the
//! portable package format so future transports (Internet discovery, NAT
//! traversal, VPN, encrypted relay) can plug in without changing core sync logic.
//!
//! Security note: Every peer request includes a group ID, device ID, and
//! HMAC-bound device auth token. Only active, non-revoked members with verified
//! tokens can fetch complete, verified published versions.

use std::sync::Arc;
use std::time::Duration;

use futures_util::future::FutureExt;
use futures_util::select_biased;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::error::AppError;
use crate::sync::package::SignedSyncPackage;

const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024;
const PEER_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PeerRequest {
    #[serde(rename_all = "camelCase")]
    Status {
        group_id: String,
        device_id: String,
        auth_token: String,
    },
    #[serde(rename_all = "camelCase")]
    FetchVersion {
        group_id: String,
        device_id: String,
        auth_token: String,
        version_number: u64,
    },
    #[serde(rename_all = "camelCase")]
    FetchLatest {
        group_id: String,
        device_id: String,
        auth_token: String,
    },
    /// A pending-device join request signed with the group secret. This is the
    /// only peer request accepted before a device becomes an active member.
    #[serde(rename_all = "camelCase")]
    JoinRequest { request_code: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PeerResponse {
    #[serde(rename_all = "camelCase")]
    Status {
        group_id: String,
        latest_version: u64,
        hosting_enabled: bool,
    },
    #[serde(rename_all = "camelCase")]
    Package { package: Box<SignedSyncPackage> },
    #[serde(rename_all = "camelCase")]
    JoinRequestAccepted {
        group_id: String,
        member_id: String,
        status: String,
    },
    #[serde(rename_all = "camelCase")]
    Error { message: String },
}

/// Handler implemented by any local node acting as a publisher or temporary host.
pub trait PeerRequestHandler: Send + Sync + 'static {
    fn handle(&self, request: PeerRequest) -> PeerResponse;
}

/// Trait abstracting peer transport so LAN/TCP, VPN, NAT traversal, or relays
/// can be swapped without modifying core sync logic.
pub trait PeerTransport: Send + Sync {
    fn fetch_status(
        &self,
        address: &str,
        port: u16,
        group_id: &str,
        device_id: &str,
        auth_token: &str,
    ) -> impl std::future::Future<Output = Result<PeerResponse, AppError>> + Send;

    fn fetch_latest_package(
        &self,
        address: &str,
        port: u16,
        group_id: &str,
        device_id: &str,
        auth_token: &str,
    ) -> impl std::future::Future<Output = Result<SignedSyncPackage, AppError>> + Send;
}

pub struct TcpPeerTransport;

impl PeerTransport for TcpPeerTransport {
    async fn fetch_status(
        &self,
        address: &str,
        port: u16,
        group_id: &str,
        device_id: &str,
        auth_token: &str,
    ) -> Result<PeerResponse, AppError> {
        let req = PeerRequest::Status {
            group_id: group_id.to_string(),
            device_id: device_id.to_string(),
            auth_token: auth_token.to_string(),
        };
        send_request(address, port, &req).await
    }

    async fn fetch_latest_package(
        &self,
        address: &str,
        port: u16,
        group_id: &str,
        device_id: &str,
        auth_token: &str,
    ) -> Result<SignedSyncPackage, AppError> {
        let req = PeerRequest::FetchLatest {
            group_id: group_id.to_string(),
            device_id: device_id.to_string(),
            auth_token: auth_token.to_string(),
        };
        match send_request(address, port, &req).await? {
            PeerResponse::Package { package } => Ok(*package),
            PeerResponse::Error { message } => Err(AppError::Network(message)),
            PeerResponse::Status { .. } | PeerResponse::JoinRequestAccepted { .. } => Err(
                AppError::Network("Peer returned an unexpected response.".to_string()),
            ),
        }
    }
}

/// Submits a signed pending join request to an Owner or receiver peer.
pub async fn submit_join_request(
    address: &str,
    port: u16,
    request_code: &str,
) -> Result<PeerResponse, AppError> {
    let request = PeerRequest::JoinRequest {
        request_code: request_code.to_string(),
    };
    send_request(address, port, &request).await
}

pub async fn send_request(
    address: &str,
    port: u16,
    request: &PeerRequest,
) -> Result<PeerResponse, AppError> {
    let endpoint = format!("{address}:{port}");
    let stream = timeout(PEER_TIMEOUT, TcpStream::connect(&endpoint))
        .await
        .map_err(|_| AppError::Network(format!("Timed out connecting to peer {endpoint}.")))?
        .map_err(|error| {
            AppError::Network(format!("Unable to connect to peer {endpoint}: {error}"))
        })?;

    let mut payload = serde_json::to_vec(request).map_err(|error| {
        AppError::Validation(format!("Unable to serialize peer request: {error}"))
    })?;
    payload.push(b'\n');

    let (reader, mut writer) = stream.into_split();
    timeout(PEER_TIMEOUT, writer.write_all(&payload))
        .await
        .map_err(|_| AppError::Network(format!("Timed out sending request to peer {endpoint}.")))?
        .map_err(|error| {
            AppError::Network(format!("Failed sending to peer {endpoint}: {error}"))
        })?;

    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();
    let read_res = timeout(PEER_TIMEOUT, buf_reader.read_line(&mut line))
        .await
        .map_err(|_| AppError::Network(format!("Timed out reading from peer {endpoint}.")))?
        .map_err(|error| {
            AppError::Network(format!("Failed reading from peer {endpoint}: {error}"))
        })?;
    if read_res == 0 || line.len() > MAX_FRAME_BYTES {
        return Err(AppError::Network(format!(
            "Peer {endpoint} closed the connection or sent an oversized frame."
        )));
    }
    serde_json::from_str::<PeerResponse>(&line).map_err(|error| {
        AppError::Network(format!("Invalid response from peer {endpoint}: {error}"))
    })
}

/// Handle for a running local temporary-hosting TCP server.
pub struct RunningPeerServer {
    pub local_port: u16,
    cancel: watch::Sender<bool>,
}

impl RunningPeerServer {
    pub fn stop(&self) {
        let _ = self.cancel.send(true);
    }
}

impl Drop for RunningPeerServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts a lightweight async TCP listener that distributes verified published
/// versions to authorized peers. Works identically for the Owner and any
/// eligible Temporary Host when the Owner is offline.
pub async fn start_peer_server(
    bind_addr: &str,
    port: u16,
    handler: Arc<dyn PeerRequestHandler>,
) -> Result<RunningPeerServer, AppError> {
    let listener = TcpListener::bind((bind_addr, port))
        .await
        .map_err(|error| {
            AppError::Network(format!(
                "Unable to start peer host on {bind_addr}:{port}: {error}"
            ))
        })?;
    let local_port = listener
        .local_addr()
        .map_err(|error| {
            AppError::Network(format!("Unable to inspect peer host address: {error}"))
        })?
        .port();

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    tokio::spawn(async move {
        loop {
            select_biased! {
                _ = cancel_rx.changed().fuse() => {
                    if *cancel_rx.borrow() {
                        break;
                    }
                }
                accepted = listener.accept().fuse() => {
                    let Ok((stream, _)) = accepted else {
                        continue;
                    };
                    let handler = handler.clone();
                    tokio::spawn(async move {
                        let _ = handle_peer_connection(stream, handler).await;
                    });
                }
            }
        }
    });

    Ok(RunningPeerServer {
        local_port,
        cancel: cancel_tx,
    })
}

async fn handle_peer_connection(
    stream: TcpStream,
    handler: Arc<dyn PeerRequestHandler>,
) -> Result<(), AppError> {
    let (reader, mut writer) = stream.into_split();
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();
    let count = timeout(PEER_TIMEOUT, buf_reader.read_line(&mut line))
        .await
        .map_err(|_| AppError::Network("Peer timed out.".to_string()))?
        .map_err(|error| AppError::Network(error.to_string()))?;
    if count == 0 || line.len() > MAX_FRAME_BYTES {
        return Ok(());
    }
    let response = match serde_json::from_str::<PeerRequest>(&line) {
        Ok(request) => handler.handle(request),
        Err(_) => PeerResponse::Error {
            message: "Malformed peer request.".to_string(),
        },
    };
    let mut bytes =
        serde_json::to_vec(&response).map_err(|error| AppError::Network(error.to_string()))?;
    bytes.push(b'\n');
    timeout(PEER_TIMEOUT, writer.write_all(&bytes))
        .await
        .map_err(|_| AppError::Network("Peer write timed out.".to_string()))?
        .map_err(|error| AppError::Network(error.to_string()))?;
    Ok(())
}

/// Discovers the best available peer with the highest verified version and
/// downloads the latest package, automatically falling back across peers.
pub async fn download_from_best_peer(
    peers: &[(String, u16)],
    group_id: &str,
    device_id: &str,
    auth_token: &str,
) -> Result<(SignedSyncPackage, String), AppError> {
    let transport = TcpPeerTransport;
    let mut candidates: Vec<(String, u16, u64)> = Vec::new();
    for (addr, port) in peers {
        if let Ok(PeerResponse::Status {
            group_id: peer_group,
            latest_version,
            hosting_enabled,
        }) = transport
            .fetch_status(addr, *port, group_id, device_id, auth_token)
            .await
        {
            if peer_group == group_id && hosting_enabled && latest_version > 0 {
                candidates.push((addr.clone(), *port, latest_version));
            }
        }
    }
    candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.2));
    if candidates.is_empty() {
        return Err(AppError::Network(
            "No eligible peers with a verified published version are currently reachable."
                .to_string(),
        ));
    }

    let mut last_error = String::new();
    for (addr, port, _) in candidates {
        match transport
            .fetch_latest_package(&addr, port, group_id, device_id, auth_token)
            .await
        {
            Ok(pkg) => return Ok((pkg, format!("{addr}:{port}"))),
            Err(error) => {
                last_error = format!("{addr}:{port}: {error}");
            }
        }
    }
    Err(AppError::Network(format!(
        "Failed to download from all reachable peers. Last error: {last_error}"
    )))
}
