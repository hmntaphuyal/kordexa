use crate::error::AppError;
use crate::models::{AppSettingsPatch, FolderInput, Session, SessionInput};

pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_HOST_CHARS: usize = 255;
pub const MAX_USERNAME_CHARS: usize = 128;
pub const MAX_TERMINAL_TYPE_CHARS: usize = 64;
pub const MAX_PASSWORD_CHARS: usize = 1024;
pub const DEFAULT_TERMINAL_TYPE: &str = "xterm-256color";
pub const DEFAULT_TIMEOUT_SECONDS: u32 = 30;
pub const MIN_TIMEOUT_SECONDS: i64 = 1;
pub const MAX_TIMEOUT_SECONDS: i64 = 3600;
pub const MIN_FONT_SIZE: i64 = 11;
pub const MAX_FONT_SIZE: i64 = 20;
pub const MIN_UI_SCALE: i64 = 75;
pub const MAX_UI_SCALE: i64 = 175;

pub struct ValidatedFolderInput {
    pub name: String,
    pub parent_id: Option<String>,
}

pub struct ValidatedSessionInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub username: Option<String>,
    pub terminal_type: String,
    pub timeout_seconds: u32,
    pub folder_id: Option<String>,
}

pub enum CredentialChange {
    Keep,
    Clear,
    Set(String),
}

fn clean_single_line(label: &str, value: &str, max_chars: usize) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{label} is required.")));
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
    Ok(trimmed.to_string())
}

fn clean_optional_text(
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

fn clean_id(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

pub fn validate_folder_input(input: &FolderInput) -> Result<ValidatedFolderInput, AppError> {
    Ok(ValidatedFolderInput {
        name: clean_single_line("Folder name", &input.name, MAX_NAME_CHARS)?,
        parent_id: clean_id(input.parent_id.clone()),
    })
}

pub fn validate_session_input(
    input: &SessionInput,
    existing: Option<&Session>,
) -> Result<(ValidatedSessionInput, CredentialChange), AppError> {
    let name = clean_single_line("Session name", &input.name, MAX_NAME_CHARS)?;

    let existing_protocol = existing
        .map(|session| session.protocol.to_ascii_lowercase())
        .unwrap_or_else(|| "telnet".to_string());
    let protocol = match &input.protocol {
        Some(value) => value.trim().to_ascii_lowercase(),
        None => existing_protocol.clone(),
    };
    if protocol.is_empty() || protocol.chars().count() > 32 {
        return Err(AppError::Validation(
            "Protocol name must be between 1 and 32 characters.".to_string(),
        ));
    }
    let editing_unsupported_imported =
        existing.is_some_and(|session| !session.supported && protocol == existing_protocol);
    if protocol != "telnet" && !editing_unsupported_imported {
        return Err(AppError::Validation(
            "Only the Telnet protocol is currently supported for connections. Imported sessions using other protocols cannot be converted to Telnet.".to_string(),
        ));
    }

    let host = input.host.trim();
    if host.chars().count() > MAX_HOST_CHARS {
        return Err(AppError::Validation(format!(
            "Host must be {MAX_HOST_CHARS} characters or fewer."
        )));
    }
    if host.chars().any(char::is_control) {
        return Err(AppError::Validation(
            "Host must not contain control characters.".to_string(),
        ));
    }
    if host.chars().any(char::is_whitespace) {
        return Err(AppError::Validation(
            "Host must not contain spaces.".to_string(),
        ));
    }
    if protocol == "telnet" && host.is_empty() {
        return Err(AppError::Validation("Host is required.".to_string()));
    }
    if protocol == "telnet" && !(1..=65535).contains(&input.port) {
        return Err(AppError::Validation(
            "Port must be a whole number between 1 and 65535.".to_string(),
        ));
    }
    if protocol != "telnet" && !(0..=65535).contains(&input.port) {
        return Err(AppError::Validation(
            "Port must be a whole number between 0 and 65535.".to_string(),
        ));
    }

    let username = clean_optional_text("Username", input.username.clone(), MAX_USERNAME_CHARS)?;
    let terminal_type = match &input.terminal_type {
        Some(value) => clean_single_line("Terminal type", value, MAX_TERMINAL_TYPE_CHARS)?,
        None => existing
            .map(|session| session.terminal_type.clone())
            .unwrap_or_else(|| DEFAULT_TERMINAL_TYPE.to_string()),
    };
    let timeout_seconds = match input.timeout_seconds {
        Some(value) => {
            if !(MIN_TIMEOUT_SECONDS..=MAX_TIMEOUT_SECONDS).contains(&value) {
                return Err(AppError::Validation(
                    "Timeout must be between 1 and 3600 seconds.".to_string(),
                ));
            }
            value as u32
        }
        None => existing
            .map(|session| session.timeout_seconds)
            .unwrap_or(DEFAULT_TIMEOUT_SECONDS),
    };

    let clear_credential = input.clear_credential.unwrap_or(false);
    let password = input.password.as_deref().filter(|value| !value.is_empty());
    if clear_credential && password.is_some() {
        return Err(AppError::Validation(
            "Choose either a new password or remove the saved credential, not both.".to_string(),
        ));
    }
    if let Some(secret) = password {
        if secret.chars().count() > MAX_PASSWORD_CHARS {
            return Err(AppError::Validation(format!(
                "Password must be {MAX_PASSWORD_CHARS} characters or fewer."
            )));
        }
        if secret.contains('\0') {
            return Err(AppError::Validation(
                "Password must not contain NUL characters.".to_string(),
            ));
        }
    }
    if clear_credential && !existing.is_some_and(|session| session.has_credential) {
        return Err(AppError::Validation(
            "There is no saved credential to remove.".to_string(),
        ));
    }

    let credential_change = if clear_credential {
        CredentialChange::Clear
    } else if let Some(secret) = password {
        CredentialChange::Set(secret.to_string())
    } else {
        CredentialChange::Keep
    };

    Ok((
        ValidatedSessionInput {
            name,
            host: host.to_string(),
            port: input.port as u16,
            protocol,
            username,
            terminal_type,
            timeout_seconds,
            folder_id: clean_id(input.folder_id.clone()),
        },
        credential_change,
    ))
}

pub fn validate_credential_secret(secret: &str) -> Result<(), AppError> {
    if secret.is_empty() {
        return Err(AppError::Validation(
            "Password must not be empty.".to_string(),
        ));
    }
    if secret.chars().count() > MAX_PASSWORD_CHARS {
        return Err(AppError::Validation(format!(
            "Password must be {MAX_PASSWORD_CHARS} characters or fewer."
        )));
    }
    if secret.contains('\0') {
        return Err(AppError::Validation(
            "Password must not contain NUL characters.".to_string(),
        ));
    }
    Ok(())
}

type ValidatedSettingsPatch = (Option<String>, Option<u32>, Option<u32>);

pub fn validate_settings_patch(
    patch: &AppSettingsPatch,
) -> Result<ValidatedSettingsPatch, AppError> {
    let theme = match &patch.theme {
        Some(value) if value == "dark" || value == "light" => Some(value.clone()),
        Some(_) => {
            return Err(AppError::Validation(
                "Theme must be either 'dark' or 'light'.".to_string(),
            ));
        }
        None => None,
    };
    let font_size = match patch.terminal_font_size {
        Some(value) if (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&value) => Some(value as u32),
        Some(_) => {
            return Err(AppError::Validation(format!(
                "Terminal font size must be between {MIN_FONT_SIZE} and {MAX_FONT_SIZE}."
            )));
        }
        None => None,
    };
    let ui_scale = match patch.ui_scale {
        Some(value) if (MIN_UI_SCALE..=MAX_UI_SCALE).contains(&value) => Some(value as u32),
        Some(_) => {
            return Err(AppError::Validation(format!(
                "Display scale must be between {MIN_UI_SCALE} and {MAX_UI_SCALE} percent."
            )));
        }
        None => None,
    };
    Ok((theme, font_size, ui_scale))
}
