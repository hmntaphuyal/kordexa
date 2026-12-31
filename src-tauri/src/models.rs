use serde::{Deserialize, Serialize};

/// Persisted session returned to the frontend.
///
/// The OS credential reference is intentionally not serialized; the frontend
/// only needs to know whether a credential is stored. Imported session
/// metadata is stored in SQLite for preservation but not sent in list payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub supported: bool,
    pub is_imported: bool,
    pub username: Option<String>,
    #[serde(skip_serializing)]
    pub credential_reference: Option<String>,
    pub has_credential: bool,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub folder_id: Option<String>,
    pub emulation: Option<String>,
    pub encoding: Option<String>,
    pub description: Option<String>,
    #[serde(skip_serializing)]
    pub import_metadata: Option<String>,
    pub scope: String,
    pub sync_group_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInput {
    pub name: String,
    pub host: String,
    pub port: i64,
    pub protocol: Option<String>,
    pub username: Option<String>,
    /// Optional new password. Never persisted in SQLite or local storage.
    pub password: Option<String>,
    pub clear_credential: Option<bool>,
    pub terminal_type: Option<String>,
    pub timeout_seconds: Option<i64>,
    pub folder_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub scope: String,
    pub sync_group_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInput {
    pub name: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderDeleteResult {
    pub deleted_folder_id: String,
    pub moved_folder_ids: Vec<String>,
    pub moved_session_ids: Vec<String>,
    pub new_parent_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: Option<String>,
    pub terminal_font_size: Option<u32>,
    pub ui_scale: Option<u32>,
    pub terminal_font_family: Option<String>,
    pub terminal_font_weight: Option<u32>,
    pub terminal_line_height: Option<f64>,
    pub terminal_ligatures: Option<bool>,
    pub semantic_highlighting: Option<bool>,
    pub automatic_update_checks: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPatch {
    pub theme: Option<String>,
    pub terminal_font_size: Option<i64>,
    pub ui_scale: Option<i64>,
    pub terminal_font_family: Option<String>,
    pub terminal_font_weight: Option<i64>,
    pub terminal_line_height: Option<f64>,
    pub terminal_ligatures: Option<bool>,
    pub semantic_highlighting: Option<bool>,
    pub automatic_update_checks: Option<bool>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetCredentialInput {
    pub session_id: String,
    pub secret: String,
}

impl std::fmt::Debug for SessionInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionInput")
            .field("name", &self.name)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("protocol", &self.protocol)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("clear_credential", &self.clear_credential)
            .field("terminal_type", &self.terminal_type)
            .field("timeout_seconds", &self.timeout_seconds)
            .field("folder_id", &self.folder_id)
            .finish()
    }
}

impl std::fmt::Debug for SetCredentialInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetCredentialInput")
            .field("session_id", &self.session_id)
            .field("secret", &"[redacted]")
            .finish()
    }
}
