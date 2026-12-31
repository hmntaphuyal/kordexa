//! Kordexa Global Configuration Synchronization service.
//!
//! Serverless-first, manual-sync-by-default peer-to-peer configuration sync.
//! Personal sessions (`scope = 'personal'`) are never modified or deleted by
//! sync operations. Plaintext passwords are never exported or logged.

pub mod crypto;
pub mod package;
pub mod permissions;
pub mod transport;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::credentials::CredentialStore;
use crate::database::Database;
use crate::error::AppError;
use crate::sync::crypto::{
    derive_device_token, generate_group_id, generate_group_secret, group_secret_ref,
    key_fingerprint, sign_with_purpose, verify_with_purpose,
};
use crate::sync::package::{
    build_signed_package, compute_diff_preview, validate_signed_package, ChangeManifest,
    ImportDiffPreview, PackagePayload, SharedFolderRecord, SharedSessionRecord, SharedTacacsRecord,
    SignedSyncPackage, TombstoneRecord, PACKAGE_FORMAT, PACKAGE_SCHEMA_VERSION,
};
use crate::sync::permissions::{parse_permissions_json, require_permission, Permission, Role};
use crate::sync::transport::{
    download_from_best_peer, start_peer_server, submit_join_request, PeerRequest,
    PeerRequestHandler, PeerResponse, PeerTransport, TcpPeerTransport,
};
use crate::tacacs::list_syncable_tacacs_credentials;

pub const INVITATION_CODE_PREFIX: &str = "KDX-SYNC-1.";
pub const JOIN_REQUEST_CODE_PREFIX: &str = "KDX-JOIN-1.";
const MAX_SYNC_CODE_LEN: usize = 8192;
const JOIN_REQUEST_SIGNING_PURPOSE: &str = "join-request:v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncGroup {
    pub id: String,
    pub name: String,
    pub owner_member_id: String,
    pub owner_device_id: String,
    pub local_member_id: String,
    pub local_device_id: String,
    pub local_role: String,
    pub current_version: u64,
    pub latest_known_version: u64,
    pub paused: bool,
    pub allow_member_publish: bool,
    pub hosting_enabled: bool,
    pub retention_count: u32,
    pub key_fingerprint: String,
    pub key_version: u32,
    pub member_count: usize,
    pub last_synced_at: Option<String>,
    pub last_published_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncMember {
    pub id: String,
    pub group_id: String,
    pub display_name: String,
    pub device_id: String,
    pub device_name: String,
    pub role: String,
    pub permissions: Vec<Permission>,
    pub status: String,
    pub hosting_enabled: bool,
    pub last_seen: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncVersionSummary {
    pub version_id: String,
    pub group_id: String,
    pub version_number: u64,
    pub parent_version_id: Option<String>,
    pub publisher_member_id: String,
    pub publisher_device_id: String,
    pub summary: String,
    pub integrity_hash: String,
    pub is_restore: bool,
    pub restored_from_version_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncAuditEvent {
    pub id: String,
    pub group_id: String,
    pub actor_member_id: String,
    pub actor_device_id: String,
    pub event_type: String,
    pub affected_ids: Vec<String>,
    pub related_version_id: Option<String>,
    pub result: String,
    pub failure_reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPeerRecord {
    pub id: String,
    pub group_id: String,
    pub member_id: Option<String>,
    pub device_id: String,
    pub address: String,
    pub port: u16,
    pub latest_version: u64,
    pub status: String,
    pub last_seen: Option<String>,
    pub last_served_at: Option<String>,
    pub peers_served: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupInvitation {
    pub group_id: String,
    pub group_name: String,
    pub key_version: u32,
    pub key_fingerprint: String,
    /// Shared out-of-band only (never stored in SQLite).
    pub group_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupResult {
    pub group: SyncGroup,
    pub invitation: GroupInvitation,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupInput {
    pub name: String,
    pub owner_name: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinGroupInput {
    pub group_id: String,
    pub group_name: String,
    pub group_secret: String,
    pub display_name: String,
    pub device_name: String,
    pub role: Option<String>,
    /// Key version embedded in an invitation code. Existing manual fields omit
    /// this and continue to use version 1.
    #[serde(default)]
    pub key_version: Option<u32>,
    /// Optional Owner PC endpoint (`host:port`) for automatic join-request delivery.
    #[serde(default)]
    pub owner_address: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinByCodeInput {
    pub code: String,
    pub display_name: String,
    pub device_name: String,
    pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinGroupResult {
    pub group: SyncGroup,
    pub delivered: bool,
    pub delivery_message: String,
    /// Signed one-code join request the invited device can send back to the
    /// Owner when automatic LAN delivery is unavailable.
    pub join_request_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPullResult {
    pub group: SyncGroup,
    pub synced: bool,
    pub version_number: u64,
    pub source: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReceiverInfo {
    pub listening: bool,
    pub port: Option<u16>,
    pub addresses: Vec<String>,
    pub endpoints: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationCodePayload {
    pub version: u8,
    pub group_id: String,
    pub group_name: String,
    pub key_version: u32,
    pub key_fingerprint: String,
    pub group_secret: String,
    #[serde(default)]
    pub endpoints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JoinRequestClaims {
    version: u8,
    group_id: String,
    group_name: String,
    member_id: String,
    device_id: String,
    display_name: String,
    device_name: String,
    role: String,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JoinRequestEnvelope {
    claims: JoinRequestClaims,
    signature: String,
}

fn validate_non_empty(label: &str, raw: &str, max: usize) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max || trimmed.chars().any(char::is_control)
    {
        return Err(AppError::Validation(format!(
            "{label} must be between 1 and {max} printable characters."
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_endpoint(endpoint: &str) -> Result<String, AppError> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty()
        || trimmed.len() > 255
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AppError::Validation(
            "Owner address must be a valid host:port endpoint.".to_string(),
        ));
    }
    let (host, port_raw) = trimmed.rsplit_once(':').ok_or_else(|| {
        AppError::Validation(
            "Owner address must use host:port format (for example 192.168.1.10:47120).".to_string(),
        )
    })?;
    if host.is_empty() {
        return Err(AppError::Validation(
            "Owner address is missing a host.".to_string(),
        ));
    }
    let port: u16 = port_raw.parse().map_err(|_| {
        AppError::Validation("Owner address port must be between 1 and 65535.".to_string())
    })?;
    if port == 0 {
        return Err(AppError::Validation(
            "Owner address port must be between 1 and 65535.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Splits and validates a comma/newline separated Owner endpoint list.
pub fn normalize_endpoints(raw: Option<&str>) -> Result<Vec<String>, AppError> {
    let mut endpoints = Vec::new();
    if let Some(raw) = raw {
        for part in raw.split([',', ';', '\n']) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let endpoint = validate_endpoint(part)?;
            if !endpoints.contains(&endpoint) {
                endpoints.push(endpoint);
            }
            if endpoints.len() > 8 {
                return Err(AppError::Validation(
                    "At most 8 Owner address endpoints are supported.".to_string(),
                ));
            }
        }
    }
    Ok(endpoints)
}

fn parse_endpoint(endpoint: &str) -> Result<(String, u16), AppError> {
    let validated = validate_endpoint(endpoint)?;
    let (host, port_raw) = validated
        .rsplit_once(':')
        .ok_or_else(|| AppError::Validation("Invalid Owner address.".to_string()))?;
    let port: u16 = port_raw
        .parse()
        .map_err(|_| AppError::Validation("Invalid Owner address port.".to_string()))?;
    Ok((host.to_string(), port))
}

#[allow(clippy::too_many_arguments)]
pub fn record_audit(
    connection: &Connection,
    group_id: &str,
    actor_member_id: &str,
    actor_device_id: &str,
    event_type: &str,
    affected_ids: &[String],
    related_version_id: Option<&str>,
    result: &str,
    failure_reason: Option<&str>,
) -> Result<(), AppError> {
    let id = Uuid::new_v4().to_string();
    let affected_json = serde_json::to_string(affected_ids).unwrap_or_else(|_| "[]".to_string());
    connection.execute(
        "INSERT INTO sync_audit_events (
            id, group_id, actor_member_id, actor_device_id, event_type,
            affected_ids_json, related_version_id, result, failure_reason, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![
            id,
            group_id,
            actor_member_id,
            actor_device_id,
            event_type,
            affected_json,
            related_version_id,
            result,
            failure_reason
        ],
    )?;
    Ok(())
}

fn get_group_secret(
    credentials: &dyn CredentialStore,
    group_id: &str,
    key_version: u32,
) -> Result<String, AppError> {
    let reference = group_secret_ref(group_id, key_version);
    credentials.get_secret(&reference)?.ok_or_else(|| {
        AppError::Credential("Sync group secret is missing from the OS keyring.".to_string())
    })
}

fn get_local_member(
    connection: &Connection,
    group_id: &str,
) -> Result<(SyncMember, bool), AppError> {
    let (local_member_id, allow_member_publish): (String, i64) = connection
        .query_row(
            "SELECT local_member_id, allow_member_publish FROM sync_groups WHERE id = ?1",
            params![group_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Sync group not found.".to_string()))?;

    let member = connection
        .query_row(
            "SELECT id, group_id, display_name, device_id, device_name, role,
                    permissions_json, status, hosting_enabled, last_seen, created_at
             FROM sync_members WHERE id = ?1",
            params![local_member_id],
            map_member_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Local member record not found.".to_string()))?;

    Ok((member, allow_member_publish != 0))
}

fn map_member_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncMember> {
    let perms_raw: String = row.get(6)?;
    let hosting: i64 = row.get(8)?;
    Ok(SyncMember {
        id: row.get(0)?,
        group_id: row.get(1)?,
        display_name: row.get(2)?,
        device_id: row.get(3)?,
        device_name: row.get(4)?,
        role: row.get(5)?,
        permissions: parse_permissions_json(&perms_raw),
        status: row.get(7)?,
        hosting_enabled: hosting != 0,
        last_seen: row.get(9)?,
        created_at: row.get(10)?,
    })
}

pub fn create_group(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    input: &CreateGroupInput,
) -> Result<CreateGroupResult, AppError> {
    let name = validate_non_empty("Group name", &input.name, 120)?;
    let owner_name = validate_non_empty("Owner name", &input.owner_name, 120)?;
    let device_name = validate_non_empty("Device name", &input.device_name, 120)?;

    let group_id = generate_group_id()?;
    let owner_member_id = Uuid::new_v4().to_string();
    let owner_device_id = format!("dev-{}", Uuid::new_v4());
    let group_secret = generate_group_secret()?;
    let fingerprint = key_fingerprint(&group_secret, &group_id)?;
    let key_version = 1u32;

    credentials.set_secret(&group_secret_ref(&group_id, key_version), &group_secret)?;

    let tx = connection.transaction()?;
    tx.execute(
        "INSERT INTO sync_groups (
            id, name, owner_member_id, owner_device_id, local_member_id, local_device_id,
            current_version, latest_known_version, paused, allow_member_publish,
            hosting_enabled, retention_count, key_fingerprint, key_version,
            created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?3, ?4,
            0, 0, 0, 0,
            1, 20, ?5, ?6,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            group_id,
            name,
            owner_member_id,
            owner_device_id,
            fingerprint,
            key_version,
        ],
    )?;

    tx.execute(
        "INSERT INTO sync_members (
            id, group_id, display_name, device_id, device_name, role,
            permissions_json, status, hosting_enabled, last_seen, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, 'owner',
            '[]', 'active', 1,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            owner_member_id,
            group_id,
            owner_name,
            owner_device_id,
            device_name
        ],
    )?;

    tx.execute(
        "INSERT INTO sync_state (group_id, local_applied_version) VALUES (?1, 0)",
        params![group_id],
    )?;

    record_audit(
        &tx,
        &group_id,
        &owner_member_id,
        &owner_device_id,
        "group.created",
        &[],
        None,
        "ok",
        None,
    )?;

    tx.commit()?;

    let group = get_group(connection, &group_id)?;
    Ok(CreateGroupResult {
        group,
        invitation: GroupInvitation {
            group_id,
            group_name: name,
            key_version,
            key_fingerprint: fingerprint,
            group_secret,
        },
    })
}

pub fn join_group_request(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    input: &JoinGroupInput,
) -> Result<SyncGroup, AppError> {
    let group_id = validate_non_empty("Group ID", &input.group_id, 128)?;
    let group_name = validate_non_empty("Group name", &input.group_name, 120)?;
    let display_name = validate_non_empty("Member name", &input.display_name, 120)?;
    let device_name = validate_non_empty("Device name", &input.device_name, 120)?;
    if input.group_secret.trim().len() < 16 || input.group_secret.len() > 512 {
        return Err(AppError::Validation(
            "Group secret is invalid or too short.".to_string(),
        ));
    }
    let key_version = input.key_version.unwrap_or(1);
    if key_version == 0 || key_version > 1_000_000 {
        return Err(AppError::Validation(
            "Group key version is invalid.".to_string(),
        ));
    }

    let member_id = Uuid::new_v4().to_string();
    let device_id = format!("dev-{}", Uuid::new_v4());
    let role = match input.role.as_deref() {
        Some("admin") => "admin",
        Some("editor") => "editor",
        Some("temp_host") => "temp_host",
        _ => "viewer",
    };
    let group_secret = input.group_secret.trim();
    let fingerprint = key_fingerprint(group_secret, &group_id)?;
    credentials.set_secret(&group_secret_ref(&group_id, key_version), group_secret)?;

    let tx = connection.transaction()?;
    tx.execute(
        "INSERT INTO sync_groups (
            id, name, owner_member_id, owner_device_id, local_member_id, local_device_id,
            current_version, latest_known_version, paused, allow_member_publish,
            hosting_enabled, retention_count, key_fingerprint, key_version,
            created_at, updated_at
        ) VALUES (
            ?1, ?2, 'pending-owner', 'pending-owner', ?3, ?4,
            0, 0, 0, 0,
            0, 20, ?5, ?6,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            group_id,
            group_name,
            member_id,
            device_id,
            fingerprint,
            key_version as i64
        ],
    )?;
    tx.execute(
        "INSERT INTO sync_members (
            id, group_id, display_name, device_id, device_name, role,
            permissions_json, status, hosting_enabled, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            '[]', 'pending', 0,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            member_id,
            group_id,
            display_name,
            device_id,
            device_name,
            role
        ],
    )?;
    tx.execute(
        "INSERT INTO sync_state (group_id, local_applied_version) VALUES (?1, 0)",
        params![group_id],
    )?;
    record_audit(
        &tx,
        &group_id,
        &member_id,
        &device_id,
        "member.join_requested",
        std::slice::from_ref(&member_id),
        None,
        "ok",
        None,
    )?;
    tx.commit()?;

    get_group(connection, &group_id)
}

pub fn list_groups(connection: &Connection) -> Result<Vec<SyncGroup>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT g.id, g.name, g.owner_member_id, g.owner_device_id, g.local_member_id,
                g.local_device_id, COALESCE(m.role, 'viewer'), g.current_version,
                g.latest_known_version, g.paused, g.allow_member_publish, g.hosting_enabled,
                g.retention_count, g.key_fingerprint, g.key_version,
                (SELECT COUNT(*) FROM sync_members sm WHERE sm.group_id = g.id AND sm.status = 'active'),
                s.last_synced_at, s.last_published_at, s.last_error,
                g.created_at, g.updated_at
         FROM sync_groups g
         LEFT JOIN sync_members m ON m.id = g.local_member_id
         LEFT JOIN sync_state s ON s.group_id = g.id
         ORDER BY g.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map([], map_group_row)?;
    let mut groups = Vec::new();
    for row in rows {
        groups.push(row?);
    }
    Ok(groups)
}

pub fn get_group(connection: &Connection, group_id: &str) -> Result<SyncGroup, AppError> {
    connection
        .query_row(
            "SELECT g.id, g.name, g.owner_member_id, g.owner_device_id, g.local_member_id,
                    g.local_device_id, COALESCE(m.role, 'viewer'), g.current_version,
                    g.latest_known_version, g.paused, g.allow_member_publish, g.hosting_enabled,
                    g.retention_count, g.key_fingerprint, g.key_version,
                    (SELECT COUNT(*) FROM sync_members sm WHERE sm.group_id = g.id AND sm.status = 'active'),
                    s.last_synced_at, s.last_published_at, s.last_error,
                    g.created_at, g.updated_at
             FROM sync_groups g
             LEFT JOIN sync_members m ON m.id = g.local_member_id
             LEFT JOIN sync_state s ON s.group_id = g.id
             WHERE g.id = ?1",
            params![group_id],
            map_group_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Sync group not found.".to_string()))
}

fn map_group_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncGroup> {
    Ok(SyncGroup {
        id: row.get(0)?,
        name: row.get(1)?,
        owner_member_id: row.get(2)?,
        owner_device_id: row.get(3)?,
        local_member_id: row.get(4)?,
        local_device_id: row.get(5)?,
        local_role: row.get(6)?,
        current_version: row.get::<_, i64>(7)? as u64,
        latest_known_version: row.get::<_, i64>(8)? as u64,
        paused: row.get::<_, i64>(9)? != 0,
        allow_member_publish: row.get::<_, i64>(10)? != 0,
        hosting_enabled: row.get::<_, i64>(11)? != 0,
        retention_count: row.get::<_, i64>(12)? as u32,
        key_fingerprint: row.get(13)?,
        key_version: row.get::<_, i64>(14)? as u32,
        member_count: row.get::<_, i64>(15)? as usize,
        last_synced_at: row.get(16)?,
        last_published_at: row.get(17)?,
        last_error: row.get(18)?,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

pub fn list_members(connection: &Connection, group_id: &str) -> Result<Vec<SyncMember>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, group_id, display_name, device_id, device_name, role,
                permissions_json, status, hosting_enabled, last_seen, created_at
         FROM sync_members WHERE group_id = ?1 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map(params![group_id], map_member_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[allow(dead_code)]
pub fn add_member_request(
    connection: &Connection,
    group_id: &str,
    display_name: &str,
    device_id: &str,
    device_name: &str,
    role: &str,
) -> Result<SyncMember, AppError> {
    let validated_role = Role::from_db(role)?;
    if validated_role == Role::Owner {
        return Err(AppError::Validation(
            "Cannot add a second permanent Owner; use transfer ownership instead.".to_string(),
        ));
    }
    let id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO sync_members (
            id, group_id, display_name, device_id, device_name, role,
            permissions_json, status, hosting_enabled, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, '[]', 'pending', 0,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![
            id,
            group_id,
            display_name.trim(),
            device_id.trim(),
            device_name.trim(),
            validated_role.as_str()
        ],
    )?;
    connection
        .query_row(
            "SELECT id, group_id, display_name, device_id, device_name, role,
                    permissions_json, status, hosting_enabled, last_seen, created_at
             FROM sync_members WHERE id = ?1",
            params![id],
            map_member_row,
        )
        .map_err(Into::into)
}

pub fn approve_or_revoke_member(
    connection: &Connection,
    group_id: &str,
    target_member_id: &str,
    new_status: &str,
    new_role: Option<&str>,
) -> Result<SyncMember, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::ManageMembers,
    )?;

    if !matches!(new_status, "active" | "revoked" | "removed" | "pending") {
        return Err(AppError::Validation("Invalid member status.".to_string()));
    }
    let existing_role: String = connection.query_row(
        "SELECT role FROM sync_members WHERE id = ?1 AND group_id = ?2",
        params![target_member_id, group_id],
        |row| row.get(0),
    )?;
    if existing_role == "owner" && new_status != "active" {
        return Err(AppError::Validation(
            "Cannot revoke or remove the permanent Owner.".to_string(),
        ));
    }
    let role_to_set = match new_role {
        Some(r) => {
            let parsed = Role::from_db(r)?;
            if parsed == Role::Owner && existing_role != "owner" {
                return Err(AppError::Validation(
                    "Use transfer ownership to assign Owner role.".to_string(),
                ));
            }
            parsed.as_str().to_string()
        }
        None => existing_role,
    };

    let hosting = if new_status == "active"
        && matches!(
            role_to_set.as_str(),
            "owner" | "admin" | "editor" | "temp_host"
        ) {
        1i64
    } else {
        0i64
    };
    connection.execute(
        "UPDATE sync_members
         SET status = ?1, role = ?2, hosting_enabled = ?3,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?4 AND group_id = ?5",
        params![new_status, role_to_set, hosting, target_member_id, group_id],
    )?;
    record_audit(
        connection,
        group_id,
        &actor.id,
        &actor.device_id,
        &format!("member.{new_status}"),
        &[target_member_id.to_string()],
        None,
        "ok",
        None,
    )?;
    connection
        .query_row(
            "SELECT id, group_id, display_name, device_id, device_name, role,
                    permissions_json, status, hosting_enabled, last_seen, created_at
             FROM sync_members WHERE id = ?1",
            params![target_member_id],
            map_member_row,
        )
        .map_err(Into::into)
}

pub fn transfer_ownership(
    connection: &mut Connection,
    group_id: &str,
    new_owner_member_id: &str,
) -> Result<SyncGroup, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::TransferOwnership,
    )?;

    let (new_owner_device_id, status): (String, String) = connection.query_row(
        "SELECT device_id, status FROM sync_members WHERE id = ?1 AND group_id = ?2",
        params![new_owner_member_id, group_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if status != "active" {
        return Err(AppError::Validation(
            "Ownership can only be transferred to an active member.".to_string(),
        ));
    }

    let tx = connection.transaction()?;
    tx.execute(
        "UPDATE sync_members SET role = 'admin', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND group_id = ?2",
        params![actor.id, group_id],
    )?;
    tx.execute(
        "UPDATE sync_members SET role = 'owner', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND group_id = ?2",
        params![new_owner_member_id, group_id],
    )?;
    tx.execute(
        "UPDATE sync_groups
         SET owner_member_id = ?1, owner_device_id = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3",
        params![new_owner_member_id, new_owner_device_id, group_id],
    )?;
    record_audit(
        &tx,
        group_id,
        &actor.id,
        &actor.device_id,
        "group.ownership_transferred",
        &[new_owner_member_id.to_string()],
        None,
        "ok",
        None,
    )?;
    tx.commit()?;
    get_group(connection, group_id)
}

pub fn set_group_paused(
    connection: &Connection,
    group_id: &str,
    paused: bool,
) -> Result<SyncGroup, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::PauseResume,
    )?;
    connection.execute(
        "UPDATE sync_groups SET paused = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
        params![if paused { 1i64 } else { 0i64 }, group_id],
    )?;
    record_audit(
        connection,
        group_id,
        &actor.id,
        &actor.device_id,
        if paused {
            "group.paused"
        } else {
            "group.resumed"
        },
        &[],
        None,
        "ok",
        None,
    )?;
    get_group(connection, group_id)
}

pub fn set_group_hosting(
    connection: &Connection,
    group_id: &str,
    hosting_enabled: bool,
) -> Result<SyncGroup, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::Host,
    )?;
    connection.execute(
        "UPDATE sync_groups SET hosting_enabled = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
        params![if hosting_enabled { 1i64 } else { 0i64 }, group_id],
    )?;
    connection.execute(
        "UPDATE sync_members SET hosting_enabled = ?1 WHERE id = ?2",
        params![if hosting_enabled { 1i64 } else { 0i64 }, actor.id],
    )?;
    get_group(connection, group_id)
}

pub fn delete_group(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
) -> Result<(), AppError> {
    // Removing a group from this device is a local "leave group" action, not a
    // remote group-management operation. It must remain available to pending,
    // revoked and non-owner members so a mistyped join request can always be
    // cleaned up. Personal data is never deleted and shared records are
    // converted back to personal records below.
    let key_version: u32 = connection
        .query_row(
            "SELECT key_version FROM sync_groups WHERE id = ?1",
            params![group_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Sync group not found.".to_string()))?;
    // Personal sessions are untouched; shared records convert back to personal rather than deleting user data.
    let tx = connection.transaction()?;
    tx.execute(
        "UPDATE sessions SET scope = 'personal', sync_group_id = NULL WHERE sync_group_id = ?1",
        params![group_id],
    )?;
    tx.execute(
        "UPDATE folders SET scope = 'personal', sync_group_id = NULL WHERE sync_group_id = ?1",
        params![group_id],
    )?;
    tx.execute("DELETE FROM sync_groups WHERE id = ?1", params![group_id])?;
    tx.commit()?;
    for v in 1..=key_version {
        let _ = credentials.delete_secret(&group_secret_ref(group_id, v));
    }
    Ok(())
}

pub fn group_invitation(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
) -> Result<GroupInvitation, AppError> {
    let (name, key_version, key_fingerprint): (String, u32, String) = connection
        .query_row(
            "SELECT name, key_version, key_fingerprint FROM sync_groups WHERE id = ?1",
            params![group_id],
            |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u32, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Sync group not found.".to_string()))?;
    let group_secret = get_group_secret(credentials, group_id, key_version)?;
    Ok(GroupInvitation {
        group_id: group_id.to_string(),
        group_name: name,
        key_version,
        key_fingerprint,
        group_secret,
    })
}

pub fn rotate_group_key(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
) -> Result<GroupInvitation, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::RotateKeys,
    )?;
    let (name, current_key_version): (String, u32) = connection.query_row(
        "SELECT name, key_version FROM sync_groups WHERE id = ?1",
        params![group_id],
        |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u32)),
    )?;
    let next_version = current_key_version + 1;
    let new_secret = generate_group_secret()?;
    let new_fingerprint = key_fingerprint(&new_secret, group_id)?;
    credentials.set_secret(&group_secret_ref(group_id, next_version), &new_secret)?;

    connection.execute(
        "UPDATE sync_groups
         SET key_version = ?1, key_fingerprint = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3",
        params![next_version, new_fingerprint, group_id],
    )?;
    record_audit(
        connection,
        group_id,
        &actor.id,
        &actor.device_id,
        "group.key_rotated",
        &[],
        None,
        "ok",
        None,
    )?;
    Ok(GroupInvitation {
        group_id: group_id.to_string(),
        group_name: name,
        key_version: next_version,
        key_fingerprint: new_fingerprint,
        group_secret: new_secret,
    })
}

/// Encodes the visible invitation fields and any Owner receiver endpoints into
/// one copy-pasteable code. The code contains the group secret and must be
/// shared through a secure channel.
pub fn encode_invitation_code(
    invitation: &GroupInvitation,
    endpoints: &[String],
) -> Result<String, AppError> {
    let mut normalized = Vec::new();
    for endpoint in endpoints {
        let endpoint = validate_endpoint(endpoint)?;
        if !normalized.contains(&endpoint) {
            normalized.push(endpoint);
        }
    }
    let payload = InvitationCodePayload {
        version: 1,
        group_id: invitation.group_id.clone(),
        group_name: invitation.group_name.clone(),
        key_version: invitation.key_version,
        key_fingerprint: invitation.key_fingerprint.clone(),
        group_secret: invitation.group_secret.clone(),
        endpoints: normalized,
    };
    let json = serde_json::to_vec(&payload)
        .map_err(|e| AppError::Validation(format!("Unable to encode invitation code: {e}")))?;
    Ok(format!(
        "{INVITATION_CODE_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(json)
    ))
}

/// Parses and validates a one-code invitation, including its key fingerprint.
pub fn parse_invitation_code(raw: &str) -> Result<InvitationCodePayload, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Paste an invitation code first.".to_string(),
        ));
    }
    if trimmed.len() > MAX_SYNC_CODE_LEN {
        return Err(AppError::Validation(
            "Invitation code is too long.".to_string(),
        ));
    }
    let encoded = trimmed
        .strip_prefix(INVITATION_CODE_PREFIX)
        .ok_or_else(|| {
            AppError::Validation(format!(
                "Invalid invitation code. It must start with {INVITATION_CODE_PREFIX}"
            ))
        })?;
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded.trim())
        .map_err(|_| AppError::Validation("Invitation code is not valid base64.".to_string()))?;
    let mut payload: InvitationCodePayload = serde_json::from_slice(&bytes)
        .map_err(|_| AppError::Validation("Invitation code payload is invalid.".to_string()))?;
    if payload.version != 1 {
        return Err(AppError::Validation(
            "Unsupported invitation code version.".to_string(),
        ));
    }
    payload.group_id = validate_non_empty("Group ID", &payload.group_id, 128)?;
    payload.group_name = validate_non_empty("Group name", &payload.group_name, 120)?;
    if payload.key_version == 0 || payload.key_version > 1_000_000 {
        return Err(AppError::Validation(
            "Invitation key version is invalid.".to_string(),
        ));
    }
    let secret = payload.group_secret.trim();
    if secret.len() < 16
        || secret.len() > 512
        || secret.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AppError::Validation(
            "Invitation group secret is invalid.".to_string(),
        ));
    }
    payload.group_secret = secret.to_string();
    let expected = key_fingerprint(&payload.group_secret, &payload.group_id)?;
    if expected != payload.key_fingerprint {
        return Err(AppError::Validation(
            "Invitation code failed fingerprint validation. Ask the Owner for a fresh code."
                .to_string(),
        ));
    }
    if payload.endpoints.len() > 8 {
        return Err(AppError::Validation(
            "Invitation code contains too many Owner endpoints.".to_string(),
        ));
    }
    let mut endpoints = Vec::new();
    for endpoint in &payload.endpoints {
        let endpoint = validate_endpoint(endpoint)?;
        if !endpoints.contains(&endpoint) {
            endpoints.push(endpoint);
        }
    }
    payload.endpoints = endpoints;
    Ok(payload)
}

fn get_member_by_id(connection: &Connection, member_id: &str) -> Result<SyncMember, AppError> {
    connection
        .query_row(
            "SELECT id, group_id, display_name, device_id, device_name, role,
                    permissions_json, status, hosting_enabled, last_seen, created_at
             FROM sync_members WHERE id = ?1",
            params![member_id],
            map_member_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Sync member not found.".to_string()))
}

/// Builds the signed one-code join request for the local pending member.
pub fn build_join_request_code(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
) -> Result<String, AppError> {
    let group = get_group(connection, group_id)?;
    let (member, _) = get_local_member(connection, group_id)?;
    let secret = get_group_secret(credentials, group_id, group.key_version)?;
    let created_at: String =
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?;
    let claims = JoinRequestClaims {
        version: 1,
        group_id: group.id,
        group_name: group.name,
        member_id: member.id,
        device_id: member.device_id,
        display_name: member.display_name,
        device_name: member.device_name,
        role: member.role,
        created_at,
    };
    let claims_json = serde_json::to_vec(&claims)
        .map_err(|e| AppError::Validation(format!("Unable to encode join request: {e}")))?;
    let signature = sign_with_purpose(
        &secret,
        &claims.group_id,
        JOIN_REQUEST_SIGNING_PURPOSE,
        &claims_json,
    )?;
    let envelope = JoinRequestEnvelope { claims, signature };
    let json = serde_json::to_vec(&envelope)
        .map_err(|e| AppError::Validation(format!("Unable to encode join request: {e}")))?;
    Ok(format!(
        "{JOIN_REQUEST_CODE_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(json)
    ))
}

fn parse_join_request_code(raw: &str) -> Result<(JoinRequestClaims, Vec<u8>, String), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Paste a join request code first.".to_string(),
        ));
    }
    if trimmed.len() > MAX_SYNC_CODE_LEN {
        return Err(AppError::Validation(
            "Join request code is too long.".to_string(),
        ));
    }
    let encoded = trimmed
        .strip_prefix(JOIN_REQUEST_CODE_PREFIX)
        .ok_or_else(|| {
            AppError::Validation(format!(
                "Invalid join request code. It must start with {JOIN_REQUEST_CODE_PREFIX}"
            ))
        })?;
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded.trim())
        .map_err(|_| AppError::Validation("Join request code is not valid base64.".to_string()))?;
    let envelope: JoinRequestEnvelope = serde_json::from_slice(&bytes)
        .map_err(|_| AppError::Validation("Join request code payload is invalid.".to_string()))?;
    if envelope.claims.version != 1 {
        return Err(AppError::Validation(
            "Unsupported join request code version.".to_string(),
        ));
    }
    let claims_json = serde_json::to_vec(&envelope.claims)
        .map_err(|e| AppError::Validation(format!("Unable to verify join request: {e}")))?;
    Ok((envelope.claims, claims_json, envelope.signature))
}

/// Accepts a signed join request on the Owner device and creates a pending
/// member row that can be approved or revoked from the Members tab.
pub fn accept_join_request_code(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    raw: &str,
) -> Result<SyncMember, AppError> {
    let (mut claims, claims_json, signature) = parse_join_request_code(raw)?;
    claims.group_id = validate_non_empty("Group ID", &claims.group_id, 128)?;
    claims.group_name = validate_non_empty("Group name", &claims.group_name, 120)?;
    claims.member_id = validate_non_empty("Member ID", &claims.member_id, 128)?;
    claims.device_id = validate_non_empty("Device ID", &claims.device_id, 128)?;
    claims.display_name = validate_non_empty("Member name", &claims.display_name, 120)?;
    claims.device_name = validate_non_empty("Device name", &claims.device_name, 120)?;
    claims.created_at = validate_non_empty("Request timestamp", &claims.created_at, 64)?;
    let role = match claims.role.as_str() {
        "admin" => "admin",
        "editor" => "editor",
        "temp_host" => "temp_host",
        "viewer" => "viewer",
        _ => {
            return Err(AppError::Validation(
                "Join request contains an invalid role.".to_string(),
            ))
        }
    };

    let group: Option<(String, u32)> = connection
        .query_row(
            "SELECT name, key_version FROM sync_groups WHERE id = ?1",
            params![claims.group_id],
            |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u32)),
        )
        .optional()?;
    let Some((_local_name, key_version)) = group else {
        return Err(AppError::NotFound(
            "This join request is for a group that is not managed on this device.".to_string(),
        ));
    };
    let secret = get_group_secret(credentials, &claims.group_id, key_version)?;
    let verified = verify_with_purpose(
        &secret,
        &claims.group_id,
        JOIN_REQUEST_SIGNING_PURPOSE,
        &claims_json,
        &signature,
    )?;
    if !verified {
        return Err(AppError::Validation(
            "Join request code is invalid or was created with an outdated group key.".to_string(),
        ));
    }

    let (actor, allow_pub) = get_local_member(connection, &claims.group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::ManageMembers,
    )?;

    let existing: Option<(String, String)> = connection
        .query_row(
            "SELECT id, status FROM sync_members WHERE group_id = ?1 AND device_id = ?2",
            params![claims.group_id, claims.device_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((existing_id, status)) = existing {
        if matches!(status.as_str(), "revoked" | "removed") {
            return Err(AppError::Conflict(
                "This device's membership was revoked and cannot rejoin with that code."
                    .to_string(),
            ));
        }
        if status == "pending" {
            connection.execute(
                "UPDATE sync_members
                 SET display_name = ?1, device_name = ?2, role = ?3,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?4",
                params![claims.display_name, claims.device_name, role, existing_id],
            )?;
        }
        return get_member_by_id(connection, &existing_id);
    }

    let collision: Option<String> = connection
        .query_row(
            "SELECT group_id FROM sync_members WHERE id = ?1",
            params![claims.member_id],
            |row| row.get(0),
        )
        .optional()?;
    if collision.is_some() {
        return Err(AppError::Conflict(
            "Join request member ID is already in use.".to_string(),
        ));
    }

    connection.execute(
        "INSERT INTO sync_members (
            id, group_id, display_name, device_id, device_name, role,
            permissions_json, status, hosting_enabled, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            '[]', 'pending', 0,
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        )",
        params![
            claims.member_id,
            claims.group_id,
            claims.display_name,
            claims.device_id,
            claims.device_name,
            role
        ],
    )?;
    record_audit(
        connection,
        &claims.group_id,
        &claims.member_id,
        &claims.device_id,
        "member.join_request_received",
        std::slice::from_ref(&claims.member_id),
        None,
        "ok",
        None,
    )?;
    get_member_by_id(connection, &claims.member_id)
}

/// Attempts to deliver a signed join request directly to one or more Owner
/// endpoints. Falls back safely to the manual join request code on failure.
pub async fn deliver_join_request(endpoints: &[String], join_request_code: &str) -> (bool, String) {
    if endpoints.is_empty() {
        return (
            false,
            "No reachable Owner PC address was included. Share the Join Request Code below with the Owner and paste it under Members → Add Join Request Code.".to_string(),
        );
    }
    let mut last_error = String::new();
    for endpoint in endpoints {
        let Ok((host, port)) = parse_endpoint(endpoint) else {
            continue;
        };
        let response = tokio::time::timeout(
            Duration::from_secs(4),
            submit_join_request(&host, port, join_request_code),
        )
        .await;
        match response {
            Ok(Ok(PeerResponse::JoinRequestAccepted { status, .. })) => {
                return (
                    true,
                    format!(
                        "Join request delivered to the Owner PC at {endpoint} ({status}). Ask the Owner to click Refresh if it is not shown yet."
                    ),
                );
            }
            Ok(Ok(PeerResponse::Error { message })) => {
                last_error = format!("{endpoint}: {message}");
            }
            Ok(Ok(_)) => {
                last_error = format!("{endpoint}: unexpected response from peer.");
            }
            Ok(Err(error)) => {
                last_error = format!("{endpoint}: {error}");
            }
            Err(_) => {
                last_error = format!("{endpoint}: connection timed out.");
            }
        }
    }
    (
        false,
        format!(
            "Could not reach the Owner PC automatically ({last_error}). Share the Join Request Code below with the Owner and paste it under Members → Add Join Request Code."
        ),
    )
}

fn local_receiver_addresses() -> Vec<String> {
    let mut addresses = Vec::new();
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        for target in ["8.8.8.8:80", "10.255.255.255:1"] {
            if socket.connect(target).is_ok() {
                if let Ok(local) = socket.local_addr() {
                    if !local.ip().is_unspecified() && !local.ip().is_loopback() {
                        let ip = local.ip().to_string();
                        if !addresses.contains(&ip) {
                            addresses.push(ip);
                        }
                        break;
                    }
                }
            }
        }
    }
    if addresses.is_empty() {
        addresses.push("127.0.0.1".to_string());
    }
    addresses
}

struct LocalSyncPeerHandler {
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
}

impl PeerRequestHandler for LocalSyncPeerHandler {
    fn handle(&self, request: PeerRequest) -> PeerResponse {
        self.db
            .with_conn(|conn| {
                Ok(handle_peer_request(
                    conn,
                    self.credentials.as_ref(),
                    request,
                ))
            })
            .unwrap_or_else(|e| PeerResponse::Error {
                message: e.to_string(),
            })
    }
}

/// Starts the background join-request receiver on the first available port in
/// 47120..=47139. It accepts only securely signed join requests.
pub fn start_sync_receiver(
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
) -> SyncReceiverInfo {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            let _ = tx.send(SyncReceiverInfo {
                listening: false,
                port: None,
                addresses: Vec::new(),
                endpoints: Vec::new(),
                message: "Unable to start the join request receiver runtime.".to_string(),
            });
            return;
        };
        runtime.block_on(async move {
            let handler = Arc::new(LocalSyncPeerHandler { db, credentials });
            let mut last_error = String::new();
            for port in 47120u16..=47139u16 {
                match start_peer_server("0.0.0.0", port, handler.clone()).await {
                    Ok(server) => {
                        let addresses = local_receiver_addresses();
                        let endpoints = addresses
                            .iter()
                            .map(|address| format!("{address}:{port}"))
                            .collect();
                        let info = SyncReceiverInfo {
                            listening: true,
                            port: Some(port),
                            addresses,
                            endpoints,
                            message: format!("Listening for signed join requests on port {port}."),
                        };
                        let _ = tx.send(info);
                        let _server = server;
                        futures_util::future::pending::<()>().await;
                        return;
                    }
                    Err(error) => last_error = error.to_string(),
                }
            }
            let _ = tx.send(SyncReceiverInfo {
                listening: false,
                port: None,
                addresses: Vec::new(),
                endpoints: Vec::new(),
                message: format!("Could not start the join request receiver: {last_error}"),
            });
        });
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or(SyncReceiverInfo {
            listening: false,
            port: None,
            addresses: Vec::new(),
            endpoints: Vec::new(),
            message: "Timed out while starting the join request receiver.".to_string(),
        })
}

fn load_shared_folders(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SharedFolderRecord>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, name, parent_id, updated_at FROM folders
         WHERE scope = 'shared' AND (sync_group_id = ?1 OR sync_group_id IS NULL)
         ORDER BY name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        Ok(SharedFolderRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            parent_id: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn load_shared_sessions(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SharedSessionRecord>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, name, host, port, protocol, username, terminal_type, timeout_seconds,
                folder_id, tacacs_credential_id, emulation, encoding, description, updated_at
         FROM sessions
         WHERE scope = 'shared' AND (sync_group_id = ?1 OR sync_group_id IS NULL)
         ORDER BY name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        Ok(SharedSessionRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            host: row.get(2)?,
            port: row.get::<_, i64>(3)? as u16,
            protocol: row.get(4)?,
            username: row.get(5)?,
            terminal_type: row.get(6)?,
            timeout_seconds: row.get::<_, i64>(7)? as u32,
            folder_id: row.get(8)?,
            tacacs_credential_id: row.get(9)?,
            emulation: row.get(10)?,
            encoding: row.get(11)?,
            description: row.get(12)?,
            updated_at: row.get(13)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn load_shared_tacacs(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SharedTacacsRecord>, AppError> {
    // Hard backend enforcement: ONLY `sync_enabled = true` entries are loaded for sync/export!
    let syncable = list_syncable_tacacs_credentials(connection, Some(group_id))?;
    Ok(syncable
        .into_iter()
        .map(|entry| SharedTacacsRecord {
            id: entry.id,
            name: entry.name,
            username: entry.username,
            sync_enabled: entry.sync_enabled,
            description: entry.description,
            // Non-secret reference hint only — NEVER a password.
            credential_reference_hint: entry.has_password.then(|| "keyring-required".to_string()),
            updated_at: entry.updated_at,
        })
        .collect())
}

fn load_tombstones(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<TombstoneRecord>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, record_id, record_type, group_id, parent_id, deletion_version,
                authorizing_member_id, created_at
         FROM sync_tombstones WHERE group_id = ?1 ORDER BY deletion_version ASC",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        Ok(TombstoneRecord {
            id: row.get(0)?,
            record_id: row.get(1)?,
            record_type: row.get(2)?,
            group_id: row.get(3)?,
            parent_id: row.get(4)?,
            deletion_version: row.get::<_, i64>(5)? as u64,
            authorizing_member_id: row.get(6)?,
            created_at: row.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Records an explicit deletion tombstone so missing records never imply deletion.
#[allow(dead_code)]
pub fn record_tombstone(
    connection: &Connection,
    group_id: &str,
    record_id: &str,
    record_type: &str,
    parent_id: Option<&str>,
) -> Result<(), AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::EditShared,
    )?;
    let current_ver: i64 = connection.query_row(
        "SELECT current_version FROM sync_groups WHERE id = ?1",
        params![group_id],
        |row| row.get(0),
    )?;
    connection.execute(
        "INSERT OR REPLACE INTO sync_tombstones (
            id, group_id, record_id, record_type, parent_id, deletion_version,
            authorizing_member_id, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![
            Uuid::new_v4().to_string(),
            group_id,
            record_id,
            record_type,
            parent_id,
            current_ver + 1,
            actor.id,
        ],
    )?;
    Ok(())
}

/// Publishes an immutable, signed official configuration version (explicit manual action).
pub fn publish_version(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
    summary: &str,
) -> Result<SignedSyncPackage, AppError> {
    let group = get_group(connection, group_id)?;
    if group.paused {
        return Err(AppError::Validation(
            "Synchronization is currently paused for this group.".to_string(),
        ));
    }
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    if let Err(err) = require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::Publish,
    ) {
        let _ = record_audit(
            connection,
            group_id,
            &actor.id,
            &actor.device_id,
            "version.publish",
            &[],
            None,
            "denied",
            Some(&err.to_string()),
        );
        return Err(err);
    }

    let secret = get_group_secret(credentials, group_id, group.key_version)?;
    let parent_version_id: Option<String> = connection
        .query_row(
            "SELECT version_id FROM sync_versions
             WHERE group_id = ?1 ORDER BY version_number DESC LIMIT 1",
            params![group_id],
            |row| row.get(0),
        )
        .optional()?;

    let folders = load_shared_folders(connection, group_id)?;
    let sessions = load_shared_sessions(connection, group_id)?;
    let tacacs_credentials = load_shared_tacacs(connection, group_id)?;
    let tombstones = load_tombstones(connection, group_id)?;

    let added_ids: Vec<String> = sessions
        .iter()
        .map(|s| s.id.clone())
        .chain(folders.iter().map(|f| f.id.clone()))
        .collect();
    let deleted_ids: Vec<String> = tombstones.iter().map(|t| t.record_id.clone()).collect();

    let next_version = group.current_version + 1;
    let version_id = format!("ver-{next_version}-{}", Uuid::new_v4());
    let now: String =
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| {
            r.get(0)
        })?;
    let clean_summary = if summary.trim().is_empty() {
        format!("Published version V{next_version}")
    } else {
        summary.trim().chars().take(240).collect()
    };

    let payload = PackagePayload {
        format: PACKAGE_FORMAT.to_string(),
        schema_version: PACKAGE_SCHEMA_VERSION,
        group_id: group_id.to_string(),
        group_name: group.name.clone(),
        version_id: version_id.clone(),
        version_number: next_version,
        parent_version_id: parent_version_id.clone(),
        incremental: false,
        publisher_member_id: actor.id.clone(),
        publisher_device_id: actor.device_id.clone(),
        key_version: group.key_version,
        summary: clean_summary.clone(),
        created_at: now.clone(),
        folders,
        sessions,
        tacacs_credentials,
        tombstones,
        manifest: ChangeManifest {
            added_ids,
            updated_ids: Vec::new(),
            moved_ids: Vec::new(),
            deleted_ids,
        },
    };

    let signed = build_signed_package(payload, &secret)?;
    let package_json = serde_json::to_string(&signed)
        .map_err(|e| AppError::Validation(format!("Unable to encode package: {e}")))?;

    let tx = connection.transaction()?;
    tx.execute(
        "INSERT INTO sync_versions (
            version_id, group_id, version_number, parent_version_id,
            publisher_member_id, publisher_device_id, schema_version, summary,
            package_json, integrity_hash, signature_hex, key_version,
            is_restore, restored_from_version_id, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, NULL, ?13)",
        params![
            version_id,
            group_id,
            next_version as i64,
            parent_version_id,
            actor.id,
            actor.device_id,
            PACKAGE_SCHEMA_VERSION as i64,
            clean_summary,
            package_json,
            signed.integrity_hash,
            signed.signature_hex,
            group.key_version as i64,
            now,
        ],
    )?;
    tx.execute(
        "UPDATE sync_groups
         SET current_version = ?1, latest_known_version = ?1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?2",
        params![next_version as i64, group_id],
    )?;
    tx.execute(
        "UPDATE sync_state SET local_applied_version = ?1, last_published_at = ?2, last_error = NULL
         WHERE group_id = ?3",
        params![next_version as i64, now, group_id],
    )?;
    record_audit(
        &tx,
        group_id,
        &actor.id,
        &actor.device_id,
        "version.published",
        &[],
        Some(&version_id),
        "ok",
        None,
    )?;
    tx.commit()?;

    Ok(signed)
}

pub fn list_versions(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SyncVersionSummary>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT version_id, group_id, version_number, parent_version_id,
                publisher_member_id, publisher_device_id, summary, integrity_hash,
                is_restore, restored_from_version_id, created_at
         FROM sync_versions WHERE group_id = ?1 ORDER BY version_number DESC",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        Ok(SyncVersionSummary {
            version_id: row.get(0)?,
            group_id: row.get(1)?,
            version_number: row.get::<_, i64>(2)? as u64,
            parent_version_id: row.get(3)?,
            publisher_member_id: row.get(4)?,
            publisher_device_id: row.get(5)?,
            summary: row.get(6)?,
            integrity_hash: row.get(7)?,
            is_restore: row.get::<_, i64>(8)? != 0,
            restored_from_version_id: row.get(9)?,
            created_at: row.get(10)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get_version_package(
    connection: &Connection,
    group_id: &str,
    version_number: u64,
) -> Result<SignedSyncPackage, AppError> {
    let raw: String = connection
        .query_row(
            "SELECT package_json FROM sync_versions WHERE group_id = ?1 AND version_number = ?2",
            params![group_id, version_number as i64],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("Version V{version_number} not found.")))?;
    serde_json::from_str(&raw)
        .map_err(|e| AppError::Database(format!("Corrupted stored version package: {e}")))
}

pub fn export_package_json(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
    version_number: Option<u64>,
    incremental: bool,
) -> Result<String, AppError> {
    let group = get_group(connection, group_id)?;
    let secret = get_group_secret(credentials, group_id, group.key_version)?;
    let target_ver = version_number.unwrap_or(group.current_version);
    if target_ver == 0 {
        return Err(AppError::Validation(
            "No published version exists yet to export. Publish a version first.".to_string(),
        ));
    }
    let mut pkg = get_version_package(connection, group_id, target_ver)?;
    // Re-enforce TACACS sync_enabled = true on export even for older stored packages.
    let syncable_ids: HashSet<String> =
        list_syncable_tacacs_credentials(connection, Some(group_id))?
            .into_iter()
            .map(|t| t.id)
            .collect();
    let mut payload = pkg.payload;
    payload
        .tacacs_credentials
        .retain(|t| t.sync_enabled && (syncable_ids.is_empty() || syncable_ids.contains(&t.id)));
    payload.incremental = incremental;
    pkg = build_signed_package(payload, &secret)?;
    serde_json::to_string_pretty(&pkg)
        .map_err(|e| AppError::Validation(format!("Unable to export package: {e}")))
}

pub fn preview_package_import(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
    package_json: &str,
) -> Result<ImportDiffPreview, AppError> {
    let group = get_group(connection, group_id)?;
    let secret = get_group_secret(credentials, group_id, group.key_version)?;
    let pkg: SignedSyncPackage = serde_json::from_str(package_json)
        .map_err(|e| AppError::Validation(format!("Invalid sync package JSON: {e}")))?;
    validate_signed_package(&pkg, Some(group_id), &secret)?;
    let local_folders = load_shared_folders(connection, group_id)?;
    let local_sessions = load_shared_sessions(connection, group_id)?;
    let local_tacacs = load_shared_tacacs(connection, group_id)?;
    Ok(compute_diff_preview(
        &pkg,
        &local_folders,
        &local_sessions,
        &local_tacacs,
    ))
}

/// Applies a verified signed package transactionally.
/// Personal sessions (`scope = 'personal'`) are NEVER modified or deleted.
pub fn apply_verified_package(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
    pkg: &SignedSyncPackage,
) -> Result<SyncGroup, AppError> {
    let group = get_group(connection, group_id)?;
    if group.paused {
        return Err(AppError::Validation(
            "Synchronization is paused for this group.".to_string(),
        ));
    }
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::Download,
    )?;
    let secret = get_group_secret(credentials, group_id, pkg.payload.key_version)?;
    validate_signed_package(pkg, Some(group_id), &secret)?;

    let package_json = serde_json::to_string(pkg)
        .map_err(|e| AppError::Validation(format!("Unable to encode package: {e}")))?;

    let deleted_ids: HashSet<&str> = pkg
        .payload
        .tombstones
        .iter()
        .map(|t| t.record_id.as_str())
        .collect();

    let tx = connection.transaction()?;

    // Apply folders (never touch personal folders).
    for folder in &pkg.payload.folders {
        if deleted_ids.contains(folder.id.as_str()) {
            continue;
        }
        tx.execute(
            "INSERT INTO folders (id, name, parent_id, scope, sync_group_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'shared', ?4, ?5, ?5)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               parent_id = excluded.parent_id,
               updated_at = excluded.updated_at
             WHERE folders.scope = 'shared'",
            params![folder.id, folder.name, folder.parent_id, group_id, folder.updated_at],
        )?;
    }

    // Apply syncable TACACS credential metadata only (never overwrites local passwords or sync=false entries).
    for entry in &pkg.payload.tacacs_credentials {
        if !entry.sync_enabled || deleted_ids.contains(entry.id.as_str()) {
            continue;
        }
        tx.execute(
            "INSERT INTO tacacs_credentials (
                id, name, username, credential_reference, sync_enabled,
                description, scope, sync_group_id, created_at, updated_at
             ) VALUES (?1, ?2, ?3, NULL, 1, ?4, 'shared', ?5, ?6, ?6)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               username = excluded.username,
               description = excluded.description,
               updated_at = excluded.updated_at
             WHERE tacacs_credentials.sync_enabled = 1 AND tacacs_credentials.scope = 'shared'",
            params![
                entry.id,
                entry.name,
                entry.username,
                entry.description,
                group_id,
                entry.updated_at
            ],
        )?;
    }

    // Apply shared sessions (never touch personal sessions).
    for session in &pkg.payload.sessions {
        if deleted_ids.contains(session.id.as_str()) {
            continue;
        }
        tx.execute(
            "INSERT INTO sessions (
                id, name, host, port, protocol, username, credential_reference,
                terminal_type, timeout_seconds, folder_id, tacacs_credential_id,
                emulation, encoding, description, scope, sync_group_id,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'shared', ?14, ?15, ?15)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               host = excluded.host,
               port = excluded.port,
               protocol = excluded.protocol,
               username = excluded.username,
               terminal_type = excluded.terminal_type,
               timeout_seconds = excluded.timeout_seconds,
               folder_id = excluded.folder_id,
               tacacs_credential_id = excluded.tacacs_credential_id,
               emulation = excluded.emulation,
               encoding = excluded.encoding,
               description = excluded.description,
               updated_at = excluded.updated_at
             WHERE sessions.scope = 'shared'",
            params![
                session.id,
                session.name,
                session.host,
                session.port as i64,
                session.protocol,
                session.username,
                session.terminal_type,
                session.timeout_seconds as i64,
                session.folder_id,
                session.tacacs_credential_id,
                session.emulation,
                session.encoding,
                session.description,
                group_id,
                session.updated_at,
            ],
        )?;
    }

    // Apply explicit deletion tombstones ONLY to shared records.
    for t in &pkg.payload.tombstones {
        tx.execute(
            "INSERT OR IGNORE INTO sync_tombstones (
                id, group_id, record_id, record_type, parent_id, deletion_version,
                authorizing_member_id, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                t.id,
                group_id,
                t.record_id,
                t.record_type,
                t.parent_id,
                t.deletion_version as i64,
                t.authorizing_member_id,
                t.created_at,
            ],
        )?;
        match t.record_type.as_str() {
            "session" => {
                tx.execute(
                    "DELETE FROM sessions WHERE id = ?1 AND scope = 'shared' AND sync_group_id = ?2",
                    params![t.record_id, group_id],
                )?;
            }
            "folder" => {
                tx.execute(
                    "DELETE FROM folders WHERE id = ?1 AND scope = 'shared' AND sync_group_id = ?2",
                    params![t.record_id, group_id],
                )?;
            }
            "tacacs_credential" => {
                tx.execute(
                    "DELETE FROM tacacs_credentials WHERE id = ?1 AND scope = 'shared' AND sync_group_id = ?2",
                    params![t.record_id, group_id],
                )?;
            }
            _ => {}
        }
    }

    // Persist the verified published version locally so this peer can host it for others!
    tx.execute(
        "INSERT OR IGNORE INTO sync_versions (
            version_id, group_id, version_number, parent_version_id,
            publisher_member_id, publisher_device_id, schema_version, summary,
            package_json, integrity_hash, signature_hex, key_version,
            is_restore, restored_from_version_id, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, NULL, ?13)",
        params![
            pkg.payload.version_id,
            group_id,
            pkg.payload.version_number as i64,
            pkg.payload.parent_version_id,
            pkg.payload.publisher_member_id,
            pkg.payload.publisher_device_id,
            pkg.payload.schema_version as i64,
            pkg.payload.summary,
            package_json,
            pkg.integrity_hash,
            pkg.signature_hex,
            pkg.payload.key_version as i64,
            pkg.payload.created_at,
        ],
    )?;

    let new_ver = pkg.payload.version_number.max(group.current_version);
    tx.execute(
        "UPDATE sync_groups
         SET current_version = ?1, latest_known_version = ?1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?2",
        params![new_ver as i64, group_id],
    )?;
    tx.execute(
        "UPDATE sync_state
         SET local_applied_version = ?1,
             last_synced_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
             last_error = NULL
         WHERE group_id = ?2",
        params![new_ver as i64, group_id],
    )?;
    record_audit(
        &tx,
        group_id,
        &actor.id,
        &actor.device_id,
        "version.synced",
        &[],
        Some(&pkg.payload.version_id),
        "ok",
        None,
    )?;
    tx.commit()?;

    get_group(connection, group_id)
}

/// Restores an earlier published version by creating a NEW immutable official version.
/// Never erases later version history.
pub fn restore_version_as_new(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    group_id: &str,
    target_version_number: u64,
) -> Result<SignedSyncPackage, AppError> {
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::RestoreVersion,
    )?;
    let old_pkg = get_version_package(connection, group_id, target_version_number)?;
    let group = get_group(connection, group_id)?;
    let secret = get_group_secret(credentials, group_id, group.key_version)?;

    let parent_version_id: Option<String> = connection
        .query_row(
            "SELECT version_id FROM sync_versions WHERE group_id = ?1 ORDER BY version_number DESC LIMIT 1",
            params![group_id],
            |row| row.get(0),
        )
        .optional()?;
    let next_ver = group.current_version + 1;
    let new_ver_id = format!("ver-{next_ver}-{}", Uuid::new_v4());
    let now: String =
        connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| {
            r.get(0)
        })?;

    let old_version_id = old_pkg.payload.version_id.clone();
    let mut payload = old_pkg.payload;
    payload.version_id = new_ver_id.clone();
    payload.version_number = next_ver;
    payload.parent_version_id = parent_version_id.clone();
    payload.publisher_member_id = actor.id.clone();
    payload.publisher_device_id = actor.device_id.clone();
    payload.key_version = group.key_version;
    payload.summary = format!("Restored from V{target_version_number}");
    payload.created_at = now.clone();

    let signed = build_signed_package(payload, &secret)?;
    let package_json = serde_json::to_string(&signed)
        .map_err(|e| AppError::Validation(format!("Unable to encode package: {e}")))?;

    let tx = connection.transaction()?;
    tx.execute(
        "INSERT INTO sync_versions (
            version_id, group_id, version_number, parent_version_id,
            publisher_member_id, publisher_device_id, schema_version, summary,
            package_json, integrity_hash, signature_hex, key_version,
            is_restore, restored_from_version_id, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 1, ?13, ?14)",
        params![
            new_ver_id,
            group_id,
            next_ver as i64,
            parent_version_id,
            actor.id,
            actor.device_id,
            PACKAGE_SCHEMA_VERSION as i64,
            signed.payload.summary,
            package_json,
            signed.integrity_hash,
            signed.signature_hex,
            group.key_version as i64,
            old_version_id,
            now,
        ],
    )?;
    tx.execute(
        "UPDATE sync_groups SET current_version = ?1, latest_known_version = ?1, updated_at = ?2 WHERE id = ?3",
        params![next_ver as i64, now, group_id],
    )?;
    record_audit(
        &tx,
        group_id,
        &actor.id,
        &actor.device_id,
        "version.restored",
        &[],
        Some(&new_ver_id),
        "ok",
        None,
    )?;
    tx.commit()?;

    Ok(signed)
}

pub fn list_audit_events(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SyncAuditEvent>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, group_id, actor_member_id, actor_device_id, event_type,
                affected_ids_json, related_version_id, result, failure_reason, created_at
         FROM sync_audit_events WHERE group_id = ?1 ORDER BY created_at DESC LIMIT 200",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        let affected_raw: String = row.get(5)?;
        Ok(SyncAuditEvent {
            id: row.get(0)?,
            group_id: row.get(1)?,
            actor_member_id: row.get(2)?,
            actor_device_id: row.get(3)?,
            event_type: row.get(4)?,
            affected_ids: serde_json::from_str(&affected_raw).unwrap_or_default(),
            related_version_id: row.get(6)?,
            result: row.get(7)?,
            failure_reason: row.get(8)?,
            created_at: row.get(9)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn list_peers(
    connection: &Connection,
    group_id: &str,
) -> Result<Vec<SyncPeerRecord>, AppError> {
    let mut stmt = connection.prepare(
        "SELECT id, group_id, member_id, device_id, address, port, latest_version,
                status, last_seen, last_served_at, peers_served
         FROM sync_peers WHERE group_id = ?1 ORDER BY address ASC, port ASC",
    )?;
    let rows = stmt.query_map(params![group_id], |row| {
        Ok(SyncPeerRecord {
            id: row.get(0)?,
            group_id: row.get(1)?,
            member_id: row.get(2)?,
            device_id: row.get(3)?,
            address: row.get(4)?,
            port: row.get::<_, i64>(5)? as u16,
            latest_version: row.get::<_, i64>(6)? as u64,
            status: row.get(7)?,
            last_seen: row.get(8)?,
            last_served_at: row.get(9)?,
            peers_served: row.get::<_, i64>(10)? as u64,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn add_peer(
    connection: &Connection,
    group_id: &str,
    address: &str,
    port: u16,
) -> Result<SyncPeerRecord, AppError> {
    let addr = validate_non_empty("Peer address", address, 255)?;
    let id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO sync_peers (id, group_id, member_id, device_id, address, port, latest_version, status)
         VALUES (?1, ?2, NULL, 'unknown', ?3, ?4, 0, 'configured')
         ON CONFLICT(group_id, address, port) DO NOTHING",
        params![id, group_id, addr, port as i64],
    )?;
    connection
        .query_row(
            "SELECT id, group_id, member_id, device_id, address, port, latest_version,
                    status, last_seen, last_served_at, peers_served
             FROM sync_peers WHERE group_id = ?1 AND address = ?2 AND port = ?3",
            params![group_id, addr, port as i64],
            |row| {
                Ok(SyncPeerRecord {
                    id: row.get(0)?,
                    group_id: row.get(1)?,
                    member_id: row.get(2)?,
                    device_id: row.get(3)?,
                    address: row.get(4)?,
                    port: row.get::<_, i64>(5)? as u16,
                    latest_version: row.get::<_, i64>(6)? as u64,
                    status: row.get(7)?,
                    last_seen: row.get(8)?,
                    last_served_at: row.get(9)?,
                    peers_served: row.get::<_, i64>(10)? as u64,
                })
            },
        )
        .map_err(Into::into)
}

/// Persists validated Owner endpoints as peer records for a joined group so
/// the member device can later pull published versions from them.
pub fn add_peer_endpoints(
    connection: &Connection,
    group_id: &str,
    endpoints: &[String],
) -> Result<(), AppError> {
    for endpoint in endpoints {
        let (host, port) = parse_endpoint(endpoint)?;
        add_peer(connection, group_id, &host, port)?;
    }
    Ok(())
}

fn update_peer_probe(
    connection: &Connection,
    group_id: &str,
    address: &str,
    port: u16,
    latest_version: u64,
    status: &str,
) -> Result<(), AppError> {
    connection.execute(
        "UPDATE sync_peers
         SET latest_version = ?1, status = ?2, last_seen = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE group_id = ?3 AND address = ?4 AND port = ?5",
        params![
            latest_version as i64,
            status,
            group_id,
            address,
            port as i64
        ],
    )?;
    Ok(())
}

/// Marks a shared configuration record (session, folder or TACACS metadata)
/// as shared with the given group, or converts it back to personal.
pub fn set_shared_scope(
    connection: &Connection,
    group_id: &str,
    record_type: &str,
    record_id: &str,
    shared: bool,
) -> Result<(), AppError> {
    let _group = get_group(connection, group_id)?;
    let (actor, allow_pub) = get_local_member(connection, group_id)?;
    let actor_role = Role::from_db(&actor.role)?;
    require_permission(
        actor_role,
        &actor.status,
        &actor.permissions,
        allow_pub,
        Permission::EditShared,
    )?;

    let table = match record_type {
        "session" => "sessions",
        "folder" => "folders",
        "tacacs_credential" => "tacacs_credentials",
        other => {
            return Err(AppError::Validation(format!(
                "Unsupported shared record type: {other}."
            )))
        }
    };
    let record_id = validate_non_empty("Record ID", record_id, 128)?;

    let current: Option<(String, Option<String>)> = connection
        .query_row(
            &format!("SELECT scope, sync_group_id FROM {table} WHERE id = ?1"),
            params![record_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((scope, sync_group_id)) = current else {
        return Err(AppError::NotFound(
            "The selected record no longer exists.".to_string(),
        ));
    };

    if shared {
        if scope == "shared"
            && sync_group_id
                .as_deref()
                .is_some_and(|existing| existing != group_id)
        {
            return Err(AppError::Conflict(
                "This record is already shared with a different Sync Group.".to_string(),
            ));
        }
        if scope == "shared" && sync_group_id.as_deref() == Some(group_id) {
            return Ok(());
        }
        connection.execute(
            &format!(
                "UPDATE {table}
                 SET scope = 'shared', sync_group_id = ?1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?2"
            ),
            params![group_id, record_id],
        )?;
    } else {
        if scope == "shared"
            && sync_group_id
                .as_deref()
                .is_some_and(|existing| existing != group_id)
        {
            return Err(AppError::Conflict(
                "This record belongs to a different Sync Group.".to_string(),
            ));
        }
        if scope == "personal" {
            return Ok(());
        }
        connection.execute(
            &format!(
                "UPDATE {table}
                 SET scope = 'personal', sync_group_id = NULL,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?1"
            ),
            params![record_id],
        )?;
    }
    Ok(())
}

/// Pulls the latest verified published version from configured peers and
/// applies it locally. A successful authenticated status response also
/// confirms the Owner approved a locally pending membership.
pub async fn pull_latest_from_peers(
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    group_id: &str,
) -> Result<SyncPullResult, AppError> {
    let (peers, member_id, device_id, member_status, group_key_version) =
        db.with_conn(|connection| {
            let group = get_group(connection, group_id)?;
            let (member, _) = get_local_member(connection, group_id)?;
            if matches!(member.status.as_str(), "revoked" | "removed") {
                return Err(AppError::Validation(
                    "Your membership is not active or has been revoked.".to_string(),
                ));
            }
            let peers = list_peers(connection, group_id)?
                .into_iter()
                .map(|peer| (peer.address, peer.port))
                .collect::<Vec<_>>();
            Ok((
                peers,
                member.id,
                member.device_id,
                member.status,
                group.key_version,
            ))
        })?;

    if peers.is_empty() {
        return Err(AppError::Validation(
            "No peer addresses are configured for this group. Add the Owner PC address under the Peers tab or join again with the one-code invitation."
                .to_string(),
        ));
    }

    let secret = credentials
        .get_secret(&group_secret_ref(group_id, group_key_version))?
        .ok_or_else(|| {
            AppError::Credential("Sync group secret is missing from the OS keyring.".to_string())
        })?;

    let auth_token = derive_device_token(&secret, group_id, &member_id, &device_id)?;
    let transport = TcpPeerTransport;
    let mut reachable = false;
    let mut candidates: Vec<(String, u16, u64)> = Vec::new();
    let mut last_error = String::new();

    for (address, port) in &peers {
        match transport
            .fetch_status(address, *port, group_id, &device_id, &auth_token)
            .await
        {
            Ok(PeerResponse::Status {
                group_id: peer_group,
                latest_version,
                hosting_enabled,
            }) if peer_group == group_id => {
                reachable = true;
                let _ = db.with_conn(|connection| {
                    update_peer_probe(
                        connection,
                        group_id,
                        address,
                        *port,
                        latest_version,
                        "online",
                    )
                });
                if hosting_enabled && latest_version > 0 {
                    candidates.push((address.clone(), *port, latest_version));
                }
            }
            Ok(PeerResponse::Error { message }) => {
                last_error = format!("{address}:{port}: {message}");
                let _ = db.with_conn(|connection| {
                    update_peer_probe(connection, group_id, address, *port, 0, "error")
                });
            }
            Ok(_) => {
                last_error = format!("{address}:{port}: unexpected response from peer.");
            }
            Err(error) => {
                last_error = format!("{address}:{port}: {error}");
                let _ = db.with_conn(|connection| {
                    update_peer_probe(connection, group_id, address, *port, 0, "offline")
                });
            }
        }
    }

    if reachable && member_status == "pending" {
        db.with_conn(|connection| {
            connection.execute(
                "UPDATE sync_members
                 SET status = 'active',
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?1 AND group_id = ?2 AND status = 'pending'",
                params![member_id, group_id],
            )?;
            record_audit(
                connection,
                group_id,
                &member_id,
                &device_id,
                "member.approved_remotely",
                std::slice::from_ref(&member_id),
                None,
                "ok",
                None,
            )?;
            Ok(())
        })?;
    }

    if candidates.is_empty() {
        if reachable {
            let group = db.with_conn(|connection| get_group(connection, group_id))?;
            return Ok(SyncPullResult {
                group,
                synced: false,
                version_number: 0,
                source: None,
                message: "Peer approved this device, but no published version is available yet. Ask the Owner to click Publish / Sync Now after sharing data.".to_string(),
            });
        }
        return Err(AppError::Network(format!(
            "Could not reach any configured peer with a valid active membership. {last_error}"
        )));
    }

    let endpoints: Vec<(String, u16)> = candidates
        .iter()
        .map(|(address, port, _)| (address.clone(), *port))
        .collect();
    let (package, source) =
        download_from_best_peer(&endpoints, group_id, &device_id, &auth_token).await?;
    let group = db.with_conn(|connection| {
        apply_verified_package(connection, credentials.as_ref(), group_id, &package)
    })?;
    if let Some((address, port, _)) = candidates
        .iter()
        .find(|(address, port, _)| format!("{address}:{port}") == source)
    {
        let _ = db.with_conn(|connection| {
            update_peer_probe(
                connection,
                group_id,
                address,
                *port,
                package.payload.version_number,
                "online",
            )
        });
    }
    let message = format!(
        "Downloaded and applied verified version V{} from {source}.",
        package.payload.version_number
    );
    Ok(SyncPullResult {
        group,
        synced: true,
        version_number: package.payload.version_number,
        source: Some(source),
        message,
    })
}

/// Authorizes an incoming peer request against membership & revocation status,
/// then serves only complete verified published versions.
#[allow(dead_code)]
pub fn handle_peer_request(
    connection: &Connection,
    credentials: &dyn CredentialStore,
    request: PeerRequest,
) -> PeerResponse {
    if let PeerRequest::JoinRequest { request_code } = &request {
        return match accept_join_request_code(connection, credentials, request_code) {
            Ok(member) => PeerResponse::JoinRequestAccepted {
                group_id: member.group_id,
                member_id: member.id,
                status: member.status,
            },
            Err(error) => PeerResponse::Error {
                message: error.to_string(),
            },
        };
    }

    let (group_id, device_id, auth_token) = match &request {
        PeerRequest::Status {
            group_id,
            device_id,
            auth_token,
        }
        | PeerRequest::FetchVersion {
            group_id,
            device_id,
            auth_token,
            ..
        }
        | PeerRequest::FetchLatest {
            group_id,
            device_id,
            auth_token,
        } => (group_id.as_str(), device_id.as_str(), auth_token.as_str()),
        PeerRequest::JoinRequest { .. } => unreachable!("handled above"),
    };

    let Ok(group) = get_group(connection, group_id) else {
        return PeerResponse::Error {
            message: "Unknown sync group.".to_string(),
        };
    };
    if !group.hosting_enabled {
        return PeerResponse::Error {
            message: "Temporary hosting is disabled on this peer.".to_string(),
        };
    }

    // Verify requesting member exists, is active, and is not revoked.
    let member_row: Option<(String, String)> = connection
        .query_row(
            "SELECT id, status FROM sync_members WHERE group_id = ?1 AND device_id = ?2",
            params![group_id, device_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((member_id, status)) = member_row else {
        return PeerResponse::Error {
            message: "Unauthorized peer device.".to_string(),
        };
    };
    if status != "active" {
        return PeerResponse::Error {
            message: "Device membership has been revoked or is not active.".to_string(),
        };
    }
    let Ok(secret) = get_group_secret(credentials, group_id, group.key_version) else {
        return PeerResponse::Error {
            message: "Group key unavailable.".to_string(),
        };
    };
    let Ok(expected_token) = derive_device_token(&secret, group_id, &member_id, device_id) else {
        return PeerResponse::Error {
            message: "Authentication error.".to_string(),
        };
    };
    if auth_token != expected_token {
        return PeerResponse::Error {
            message: "Invalid peer authentication token.".to_string(),
        };
    }

    match request {
        PeerRequest::Status { .. } => PeerResponse::Status {
            group_id: group.id,
            latest_version: group.current_version,
            hosting_enabled: group.hosting_enabled,
        },
        PeerRequest::FetchLatest { .. } => {
            if group.current_version == 0 {
                return PeerResponse::Error {
                    message: "No published version available on this peer.".to_string(),
                };
            }
            match get_version_package(connection, group_id, group.current_version) {
                Ok(pkg) => {
                    if validate_signed_package(&pkg, Some(group_id), &secret).is_ok() {
                        PeerResponse::Package {
                            package: Box::new(pkg),
                        }
                    } else {
                        PeerResponse::Error {
                            message: "Stored version failed integrity verification.".to_string(),
                        }
                    }
                }
                Err(err) => PeerResponse::Error {
                    message: err.to_string(),
                },
            }
        }
        PeerRequest::FetchVersion { version_number, .. } => {
            match get_version_package(connection, group_id, version_number) {
                Ok(pkg) => {
                    if validate_signed_package(&pkg, Some(group_id), &secret).is_ok() {
                        PeerResponse::Package {
                            package: Box::new(pkg),
                        }
                    } else {
                        PeerResponse::Error {
                            message: "Stored version failed integrity verification.".to_string(),
                        }
                    }
                }
                Err(err) => PeerResponse::Error {
                    message: err.to_string(),
                },
            }
        }
        PeerRequest::JoinRequest { .. } => unreachable!("handled above"),
    }
}
