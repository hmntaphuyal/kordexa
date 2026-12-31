use tauri::State;

use crate::error::AppError;
use crate::state::AppState;
use crate::sync::package::{ImportDiffPreview, SignedSyncPackage};
use crate::sync::{
    accept_join_request_code, add_peer, add_peer_endpoints, apply_verified_package,
    approve_or_revoke_member, build_join_request_code, create_group, delete_group,
    deliver_join_request, encode_invitation_code, export_package_json, group_invitation,
    join_group_request, list_audit_events, list_groups, list_members, list_peers, list_versions,
    normalize_endpoints, parse_invitation_code, preview_package_import, publish_version,
    pull_latest_from_peers, restore_version_as_new, rotate_group_key, set_group_hosting,
    set_group_paused, set_shared_scope, transfer_ownership, CreateGroupInput, CreateGroupResult,
    GroupInvitation, JoinByCodeInput, JoinGroupInput, JoinGroupResult, SyncAuditEvent, SyncGroup,
    SyncMember, SyncPeerRecord, SyncPullResult, SyncReceiverInfo, SyncVersionSummary,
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
pub async fn sync_join_group(
    state: State<'_, AppState>,
    input: JoinGroupInput,
) -> Result<JoinGroupResult, AppError> {
    let endpoints = normalize_endpoints(input.owner_address.as_deref())?;
    let (group, join_request_code) = state.service.with_db_and_credentials(|conn, creds| {
        let group = join_group_request(conn, creds, &input)?;
        add_peer_endpoints(conn, &group.id, &endpoints)?;
        let code = build_join_request_code(conn, creds, &group.id)?;
        Ok((group, code))
    })?;
    let (delivered, delivery_message) = deliver_join_request(&endpoints, &join_request_code).await;
    Ok(JoinGroupResult {
        group,
        delivered,
        delivery_message,
        join_request_code,
    })
}

#[tauri::command]
pub async fn sync_join_group_by_code(
    state: State<'_, AppState>,
    input: JoinByCodeInput,
) -> Result<JoinGroupResult, AppError> {
    let parsed = parse_invitation_code(&input.code)?;
    let endpoints = parsed.endpoints.clone();
    let join_input = JoinGroupInput {
        group_id: parsed.group_id,
        group_name: parsed.group_name,
        group_secret: parsed.group_secret,
        display_name: input.display_name,
        device_name: input.device_name,
        role: input.role,
        key_version: Some(parsed.key_version),
        owner_address: None,
    };
    let (group, join_request_code) = state.service.with_db_and_credentials(|conn, creds| {
        let group = join_group_request(conn, creds, &join_input)?;
        add_peer_endpoints(conn, &group.id, &endpoints)?;
        let code = build_join_request_code(conn, creds, &group.id)?;
        Ok((group, code))
    })?;
    let (delivered, delivery_message) = deliver_join_request(&endpoints, &join_request_code).await;
    Ok(JoinGroupResult {
        group,
        delivered,
        delivery_message,
        join_request_code,
    })
}

#[tauri::command]
pub fn sync_import_join_request_code(
    state: State<'_, AppState>,
    code: String,
) -> Result<SyncMember, AppError> {
    state
        .service
        .with_db_and_credentials(|conn, creds| accept_join_request_code(conn, creds, &code))
}

#[tauri::command]
pub fn sync_invitation_code(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<String, AppError> {
    let invitation = state
        .service
        .with_db_and_credentials(|conn, creds| group_invitation(conn, creds, &group_id))?;
    let endpoints = state
        .sync_receiver
        .lock()
        .map(|receiver| receiver.endpoints.clone())
        .unwrap_or_default();
    encode_invitation_code(&invitation, &endpoints)
}

#[tauri::command]
pub fn sync_receiver_info(state: State<'_, AppState>) -> Result<SyncReceiverInfo, AppError> {
    state
        .sync_receiver
        .lock()
        .map(|receiver| receiver.clone())
        .map_err(|_| {
            AppError::Database("The sync receiver status lock is unavailable.".to_string())
        })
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

#[tauri::command]
pub async fn sync_pull_latest(
    state: State<'_, AppState>,
    group_id: String,
) -> Result<SyncPullResult, AppError> {
    let database = state.service.database();
    let credentials = state.service.credentials();
    pull_latest_from_peers(database, credentials, &group_id).await
}

#[tauri::command]
pub fn sync_set_shared_scope(
    state: State<'_, AppState>,
    group_id: String,
    record_type: String,
    record_id: String,
    shared: bool,
) -> Result<(), AppError> {
    state.service.with_db_and_credentials(|conn, _| {
        set_shared_scope(conn, &group_id, &record_type, &record_id, shared)
    })
}
