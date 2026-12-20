use keyring::{Entry, Error as KeyringError};

use crate::credentials::CredentialStore;
use crate::error::AppError;

const SERVICE_NAME: &str = "org.kordexa.desktop";

/// Operating-system credential store backed by the `keyring` crate:
/// Secret Service on Linux, Credential Manager on Windows and Keychain on
/// macOS. If the platform store is unavailable, operations return an error;
/// there is deliberately no plaintext fallback.
pub struct OsCredentialStore {
    service: String,
}

impl Default for OsCredentialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OsCredentialStore {
    pub fn new() -> Self {
        Self {
            service: SERVICE_NAME.to_string(),
        }
    }

    fn entry(&self, reference: &str) -> Result<Entry, AppError> {
        Entry::new(&self.service, reference).map_err(map_keyring_error)
    }
}

fn map_keyring_error(error: KeyringError) -> AppError {
    match error {
        KeyringError::NoEntry => AppError::Credential(
            "No saved credential exists for this session.".to_string(),
        ),
        _ => AppError::Credential(format!(
            "Secure credential storage is unavailable: {error}. Kordexa will not store passwords in plain text."
        )),
    }
}

impl CredentialStore for OsCredentialStore {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), AppError> {
        let entry = self.entry(reference)?;
        entry.set_password(secret).map_err(map_keyring_error)
    }

    fn get_secret(&self, reference: &str) -> Result<Option<String>, AppError> {
        let entry = self.entry(reference)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn delete_secret(&self, reference: &str) -> Result<(), AppError> {
        let entry = self.entry(reference)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }
}
