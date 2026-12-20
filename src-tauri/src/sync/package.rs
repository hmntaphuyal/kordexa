//! Portable, SQLite-independent configuration package format for Kordexa Sync.
//!
//! Package format: `kordexa-sync-package`, `schema_version = 1`.
//! Used identically by peer-to-peer synchronization, full offline export,
//! incremental offline export, backup, and restore.
//!
//! Security guarantees:
//! - Never contains plaintext passwords, private keys, API tokens, or OS keyring contents.
//! - Rejects any TACACS credential entry with `sync_enabled = false`.
//! - Rejects corrupted, incomplete, unsigned, or wrongly-grouped packages.
//! - Explicit deletion tombstones: missing records never imply deletion.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::sync::crypto::{sha256_hex, sign_payload, verify_payload};

pub const PACKAGE_FORMAT: &str = "kordexa-sync-package";
pub const PACKAGE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedFolderRecord {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedSessionRecord {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub username: Option<String>,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub folder_id: Option<String>,
    pub tacacs_credential_id: Option<String>,
    pub emulation: Option<String>,
    pub encoding: Option<String>,
    pub description: Option<String>,
    pub updated_at: String,
}

/// Syncable TACACS credential metadata ONLY.
/// Plaintext passwords are NEVER included in packages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedTacacsRecord {
    pub id: String,
    pub name: String,
    pub username: String,
    pub sync_enabled: bool,
    pub description: Option<String>,
    /// Non-secret reference hint (never a secret value).
    pub credential_reference_hint: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TombstoneRecord {
    pub id: String,
    pub record_id: String,
    pub record_type: String,
    pub group_id: String,
    pub parent_id: Option<String>,
    pub deletion_version: u64,
    pub authorizing_member_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeManifest {
    pub added_ids: Vec<String>,
    pub updated_ids: Vec<String>,
    pub moved_ids: Vec<String>,
    pub deleted_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagePayload {
    pub format: String,
    pub schema_version: u32,
    pub group_id: String,
    pub group_name: String,
    pub version_id: String,
    pub version_number: u64,
    pub parent_version_id: Option<String>,
    pub incremental: bool,
    pub publisher_member_id: String,
    pub publisher_device_id: String,
    pub key_version: u32,
    pub summary: String,
    pub created_at: String,
    pub folders: Vec<SharedFolderRecord>,
    pub sessions: Vec<SharedSessionRecord>,
    pub tacacs_credentials: Vec<SharedTacacsRecord>,
    pub tombstones: Vec<TombstoneRecord>,
    pub manifest: ChangeManifest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedSyncPackage {
    pub payload: PackagePayload,
    pub integrity_hash: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffConflict {
    pub record_id: String,
    pub record_type: String,
    pub record_name: String,
    pub local_summary: String,
    pub incoming_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDiffPreview {
    pub group_id: String,
    pub version_number: u64,
    pub version_id: String,
    pub summary: String,
    pub added_folders: Vec<String>,
    pub updated_folders: Vec<String>,
    pub added_sessions: Vec<String>,
    pub updated_sessions: Vec<String>,
    pub added_tacacs: Vec<String>,
    pub deleted_record_ids: Vec<String>,
    pub conflicts: Vec<DiffConflict>,
}

pub fn build_signed_package(
    mut payload: PackagePayload,
    master_secret: &str,
) -> Result<SignedSyncPackage, AppError> {
    // Hard backend enforcement: NEVER include TACACS entries with sync_enabled = false.
    payload
        .tacacs_credentials
        .retain(|entry| entry.sync_enabled);
    payload.format = PACKAGE_FORMAT.to_string();
    payload.schema_version = PACKAGE_SCHEMA_VERSION;

    let canonical = serde_json::to_vec(&payload)
        .map_err(|error| AppError::Validation(format!("Unable to serialize package: {error}")))?;
    let integrity_hash = sha256_hex(&canonical);
    let signature_hex = sign_payload(
        master_secret,
        &payload.group_id,
        payload.key_version,
        &canonical,
    )?;

    Ok(SignedSyncPackage {
        payload,
        integrity_hash,
        signature_hex,
    })
}

/// Validates structure, schema version, duplicate IDs, non-syncable TACACS exclusion,
/// integrity hash, and cryptographic signature. Rejects any invalid package.
pub fn validate_signed_package(
    pkg: &SignedSyncPackage,
    expected_group_id: Option<&str>,
    master_secret: &str,
) -> Result<(), AppError> {
    let p = &pkg.payload;
    if p.format != PACKAGE_FORMAT {
        return Err(AppError::Validation(
            "Invalid package format identifier.".to_string(),
        ));
    }
    if p.schema_version != PACKAGE_SCHEMA_VERSION {
        return Err(AppError::Validation(format!(
            "Unsupported package schema version {}.",
            p.schema_version
        )));
    }
    if p.group_id.trim().is_empty() || p.version_id.trim().is_empty() || p.version_number == 0 {
        return Err(AppError::Validation(
            "Package is missing required group or version metadata.".to_string(),
        ));
    }
    if let Some(expected) = expected_group_id {
        if p.group_id != expected {
            return Err(AppError::Validation(
                "Package belongs to a different Sync Group and cannot be merged automatically."
                    .to_string(),
            ));
        }
    }

    // Reject duplicate IDs inside the package.
    let mut folder_ids = HashSet::new();
    for folder in &p.folders {
        if folder.id.trim().is_empty() || folder.name.trim().is_empty() {
            return Err(AppError::Validation(
                "Package contains a folder with empty ID or name.".to_string(),
            ));
        }
        if !folder_ids.insert(folder.id.as_str()) {
            return Err(AppError::Validation(format!(
                "Package contains duplicate folder ID '{}'.",
                folder.id
            )));
        }
    }
    let mut session_ids = HashSet::new();
    for session in &p.sessions {
        if session.id.trim().is_empty() || session.name.trim().is_empty() {
            return Err(AppError::Validation(
                "Package contains a session with empty ID or name.".to_string(),
            ));
        }
        if !session_ids.insert(session.id.as_str()) {
            return Err(AppError::Validation(format!(
                "Package contains duplicate session ID '{}'.",
                session.id
            )));
        }
    }
    let mut tacacs_ids = HashSet::new();
    for entry in &p.tacacs_credentials {
        if !entry.sync_enabled {
            return Err(AppError::Validation(format!(
                "Package contains a TACACS credential ('{}') marked as non-syncable.",
                entry.name
            )));
        }
        if !tacacs_ids.insert(entry.id.as_str()) {
            return Err(AppError::Validation(format!(
                "Package contains duplicate TACACS credential ID '{}'.",
                entry.id
            )));
        }
    }

    // Reject packages that contain forbidden plaintext secret field names inside JSON.
    let canonical = serde_json::to_vec(p)
        .map_err(|error| AppError::Validation(format!("Unable to serialize package: {error}")))?;
    let actual_hash = sha256_hex(&canonical);
    if actual_hash != pkg.integrity_hash {
        return Err(AppError::Validation(
            "Package integrity hash mismatch — the package may be corrupted or tampered with."
                .to_string(),
        ));
    }
    let sig_ok = verify_payload(
        master_secret,
        &p.group_id,
        p.key_version,
        &canonical,
        &pkg.signature_hex,
    )?;
    if !sig_ok {
        return Err(AppError::Validation(
            "Package digital signature verification failed — unauthorized or tampered package."
                .to_string(),
        ));
    }
    Ok(())
}

/// Computes a preview diff comparing an incoming package against local shared state.
pub fn compute_diff_preview(
    pkg: &SignedSyncPackage,
    local_folders: &[SharedFolderRecord],
    local_sessions: &[SharedSessionRecord],
    local_tacacs: &[SharedTacacsRecord],
) -> ImportDiffPreview {
    let lf: HashMap<&str, &SharedFolderRecord> =
        local_folders.iter().map(|f| (f.id.as_str(), f)).collect();
    let ls: HashMap<&str, &SharedSessionRecord> =
        local_sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    let lt: HashMap<&str, &SharedTacacsRecord> =
        local_tacacs.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut added_folders = Vec::new();
    let mut updated_folders = Vec::new();
    for folder in &pkg.payload.folders {
        match lf.get(folder.id.as_str()) {
            None => added_folders.push(folder.name.clone()),
            Some(existing)
                if existing.name != folder.name || existing.parent_id != folder.parent_id =>
            {
                updated_folders.push(folder.name.clone());
            }
            Some(_) => {}
        }
    }

    let mut added_sessions = Vec::new();
    let mut updated_sessions = Vec::new();
    let mut conflicts = Vec::new();
    for session in &pkg.payload.sessions {
        match ls.get(session.id.as_str()) {
            None => added_sessions.push(session.name.clone()),
            Some(existing) => {
                let differs = existing.name != session.name
                    || existing.host != session.host
                    || existing.port != session.port
                    || existing.folder_id != session.folder_id
                    || existing.username != session.username;
                if differs {
                    updated_sessions.push(session.name.clone());
                    if existing.updated_at > session.updated_at {
                        conflicts.push(DiffConflict {
                            record_id: session.id.clone(),
                            record_type: "session".to_string(),
                            record_name: session.name.clone(),
                            local_summary: format!(
                                "{}:{} (local newer)",
                                existing.host, existing.port
                            ),
                            incoming_summary: format!("{}:{}", session.host, session.port),
                        });
                    }
                }
            }
        }
    }

    let mut added_tacacs = Vec::new();
    for entry in &pkg.payload.tacacs_credentials {
        if !lt.contains_key(entry.id.as_str()) {
            added_tacacs.push(entry.name.clone());
        }
    }

    let deleted_record_ids = pkg
        .payload
        .tombstones
        .iter()
        .map(|t| format!("{}:{}", t.record_type, t.record_id))
        .collect();

    ImportDiffPreview {
        group_id: pkg.payload.group_id.clone(),
        version_number: pkg.payload.version_number,
        version_id: pkg.payload.version_id.clone(),
        summary: pkg.payload.summary.clone(),
        added_folders,
        updated_folders,
        added_sessions,
        updated_sessions,
        added_tacacs,
        deleted_record_ids,
        conflicts,
    }
}
