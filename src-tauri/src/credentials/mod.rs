#[cfg(test)]
use std::collections::HashMap;

use crate::error::AppError;

pub mod os;

pub use os::OsCredentialStore;

/// Abstraction over the operating system's secure credential storage.
///
/// Implementations must never write secrets to SQLite, log files, local
/// storage or a plaintext fallback file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BulkCredentialCleanup {
    pub deleted: u64,
    pub failed: u64,
}

pub trait CredentialStore: Send + Sync {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), AppError>;
    fn get_secret(&self, reference: &str) -> Result<Option<String>, AppError>;
    fn delete_secret(&self, reference: &str) -> Result<(), AppError>;

    /// Removes every credential entry positively identified as belonging to
    /// Kordexa. Stores that cannot enumerate or positively identify entries
    /// must return an error so the caller can report manual cleanup honestly.
    fn delete_all_owned_secrets(&self) -> Result<BulkCredentialCleanup, AppError> {
        Err(AppError::Credential(
            "This credential store cannot enumerate application-owned entries. Check your OS credential manager and remove entries for Kordexa manually."
                .to_string(),
        ))
    }
}

/// Test-only in-memory credential store. Never used by the application.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryCredentialStore {
    secrets: std::sync::Mutex<HashMap<String, String>>,
}

#[cfg(test)]
impl MemoryCredentialStore {
    pub fn snapshot(&self) -> HashMap<String, String> {
        self.secrets
            .lock()
            .expect("credential store lock should be available")
            .clone()
    }
}

#[cfg(test)]
impl CredentialStore for MemoryCredentialStore {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), AppError> {
        self.secrets
            .lock()
            .map_err(|_| AppError::Credential("Memory credential store lock failed.".to_string()))?
            .insert(reference.to_string(), secret.to_string());
        Ok(())
    }

    fn get_secret(&self, reference: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .secrets
            .lock()
            .map_err(|_| AppError::Credential("Memory credential store lock failed.".to_string()))?
            .get(reference)
            .cloned())
    }

    fn delete_secret(&self, reference: &str) -> Result<(), AppError> {
        self.secrets
            .lock()
            .map_err(|_| AppError::Credential("Memory credential store lock failed.".to_string()))?
            .remove(reference);
        Ok(())
    }

    fn delete_all_owned_secrets(
        &self,
    ) -> Result<crate::credentials::BulkCredentialCleanup, AppError> {
        let mut secrets = self.secrets.lock().map_err(|_| {
            AppError::Credential("Memory credential store lock failed.".to_string())
        })?;
        let deleted = secrets.len() as u64;
        secrets.clear();
        Ok(crate::credentials::BulkCredentialCleanup { deleted, failed: 0 })
    }
}
