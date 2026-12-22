use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::sync::package::{ImportDiffPreview, SignedSyncPackage};
use crate::sync::{
    add_peer, apply_verified_package, approve_or_revoke_member, create_group, delete_group,
    export_package_json, group_invitation, join_group_request, list_audit_events, list_groups,
    list_members, list_peers, list_versions, preview_package_import, publish_version,
    restore_version_as_new, rotate_group_key, set_group_hosting, set_group_paused,
    transfer_ownership, CreateGroupInput, CreateGroupResult, GroupInvitation, JoinGroupInput,
    SyncAuditEvent, SyncGroup, SyncMember, SyncPeerRecord, SyncVersionSummary,
};

#[tauri::command]
pub fn sync_list_groups(state: State<'_, AppState>) -> Result<Vec<SyncGroup>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_groups(conn))
}

#[tauri::command]
pub fn sync_create_group(
    state: State<'_, AppState>,
    input: CreateGroupInput,
) -> Result<CreateGroupResult, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| create_group(conn, creds, &input))
}

#[tauri::command]
pub fn sync_join_group(
    state: State<'_, AppState>,
    input: JoinGroupInput,
) -> Result<SyncGroup, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| join_group_request(conn, creds, &input))
}

#[tauri::command]
pub fn sync_list_members(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<Vec<SyncMember>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_members(conn, &group_id))
}

#[tauri::command]
pub fn sync_update_member(
    state: State<'_, AppState>,
    group_id: String,
    member_id: String,
    status: String,
    role: Option<String>,
) -> Result<SyncMember, AppError> {
    state.service.with_db_and_credentials(|conn, _| {
        approve_or_revoke_member(conn, &group_id, &member_id, &status, role.as_deref())
    })
}

#[tauri::command]
pub fn sync_transfer_ownership(
    state: State<'_, AppState>,
    group_id: String,
    new_owner_member_id: String,
) -> Result<SyncGroup, AppError> {
    state.service.with_db_and_credentials(|conn, _| {
        transfer_ownership(conn, &group_id, &new_owner_member_id)
    })
}

#[tauri::command]
pub fn sync_set_paused(
    state: State<'_, AppState>,
    group_id: String,
    paused: bool,
) -> Result<SyncGroup, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| set_group_paused(conn, &group_id, paused))
}

#[tauri::command]
pub fn sync_set_hosting(
    state: State<'_, AppState>,
    group_id: String,
    hosting_enabled: bool,
) -> Result<SyncGroup, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| set_group_hosting(conn, &group_id, hosting_enabled))
}

#[tauri::command]
pub fn sync_group_invitation(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupInvitation, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| group_invitation(conn, creds, &group_id))
}

#[tauri::command]
pub fn sync_rotate_key(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<GroupInvitation, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| rotate_group_key(conn, creds, &group_id))
}

#[tauri::command]
pub fn sync_delete_group(state: State<'_, AppState>, group_id: String) -> Result<(), AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| delete_group(conn, creds, &group_id))
}

#[tauri::command]
pub fn sync_publish_version(
    state: State<'_, AppState>,
    group_id: String,
    summary: String,
) -> Result<SignedSyncPackage, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| publish_version(conn, creds, &group_id, &summary))
}

#[tauri::command]
pub fn sync_list_versions(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<Vec<SyncVersionSummary>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_versions(conn, &group_id))
}

#[tauri::command]
pub fn sync_restore_version(
    state: State<'_, AppState>,
    group_id: String,
    version_number: u64,
) -> Result<SignedSyncPackage, AppError> {
    state.service.with_db_and_credentials(|conn, creds| {
        restore_version_as_new(conn, creds, &group_id, version_number)
    })
}

#[tauri::command]
pub fn sync_export_package(
    state: State<'_, AppState>,
    group_id: String,
    version_number: Option<u64>,
    incremental: Option<bool>,
) -> Result<String, AppError> {
    state.service.with_db_and_credentials(|conn, creds| {
        export_package_json(
            conn,
            creds,
            &group_id,
            version_number,
            incremental.unwrap_or(false),
        )
    })
}

#[tauri::command]
pub fn sync_preview_import(
    state: State<'_, AppState>,
    group_id: String,
    package_json: String,
) -> Result<ImportDiffPreview, AppError> {
    state.service.with_db_and_credentials(|conn, creds| {
        preview_package_import(conn, creds, &group_id, &package_json)
    })
}

#[tauri::command]
pub fn sync_apply_import(
    state: State<'_, AppState>,
    group_id: String,
    package_json: String,
) -> Result<SyncGroup, AppError> {
    let pkg: SignedSyncPackage = serde_json::from_str(&package_json)
        .map_err(|e| AppError::Validation(format!("Invalid sync package JSON: {e}")))?;
    state
        .service
        .with_db_and_credentials(|conn, creds| apply_verified_package(conn, creds, &group_id, &pkg))
}

#[tauri::command]
pub fn sync_list_audit(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<Vec<SyncAuditEvent>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_audit_events(conn, &group_id))
}

#[tauri::command]
pub fn sync_list_peers(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<Vec<SyncPeerRecord>, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| list_peers(conn, &group_id))
}

#[tauri::command]
pub fn sync_add_peer(
    state: State<'_, AppState>,
    group_id: String,
    address: String,
    port: u16,
) -> Result<SyncPeerRecord, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, _| add_peer(conn, &group_id, &address, port))
}
