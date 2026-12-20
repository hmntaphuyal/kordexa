//! Role-based access control and backend authorization for Kordexa Sync.
//!
//! All permissions are enforced in the Rust backend — UI visibility alone is
//! never relied upon.

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Editor,
    Viewer,
    TempHost,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Editor => "editor",
            Self::Viewer => "viewer",
            Self::TempHost => "temp_host",
        }
    }

    pub fn from_db(value: &str) -> Result<Self, AppError> {
        match value {
            "owner" => Ok(Self::Owner),
            "admin" => Ok(Self::Admin),
            "editor" => Ok(Self::Editor),
            "viewer" => Ok(Self::Viewer),
            "temp_host" => Ok(Self::TempHost),
            other => Err(AppError::Validation(format!("Unknown sync role: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Publish,
    ApproveMembers,
    ManageMembers,
    ManageGroup,
    TransferOwnership,
    RotateKeys,
    PauseResume,
    RestoreVersion,
    DeleteGroup,
    EditShared,
    Download,
    Host,
    ViewAudit,
}

pub fn role_has_permission(
    role: Role,
    explicit_permissions: &[Permission],
    allow_member_publish: bool,
    permission: Permission,
) -> bool {
    if role == Role::Owner {
        return true;
    }
    if explicit_permissions.contains(&permission) {
        return true;
    }
    match permission {
        Permission::Download => true,
        Permission::Host => matches!(role, Role::Admin | Role::TempHost | Role::Editor),
        Permission::EditShared => matches!(role, Role::Admin | Role::Editor),
        Permission::Publish => allow_member_publish && matches!(role, Role::Admin | Role::Editor),
        Permission::ViewAudit => matches!(role, Role::Admin | Role::Editor),
        Permission::ApproveMembers | Permission::ManageMembers | Permission::RestoreVersion => {
            false
        }
        Permission::ManageGroup
        | Permission::TransferOwnership
        | Permission::RotateKeys
        | Permission::PauseResume
        | Permission::DeleteGroup => false,
    }
}

pub fn require_permission(
    role: Role,
    status: &str,
    explicit_permissions: &[Permission],
    allow_member_publish: bool,
    permission: Permission,
) -> Result<(), AppError> {
    if status != "active" {
        return Err(AppError::Validation(
            "Your membership is not active or has been revoked.".to_string(),
        ));
    }
    if !role_has_permission(role, explicit_permissions, allow_member_publish, permission) {
        return Err(AppError::Validation(format!(
            "Permission denied: role '{}' cannot perform {:?}.",
            role.as_str(),
            permission
        )));
    }
    Ok(())
}

pub fn parse_permissions_json(raw: &str) -> Vec<Permission> {
    serde_json::from_str::<Vec<Permission>>(raw).unwrap_or_default()
}
