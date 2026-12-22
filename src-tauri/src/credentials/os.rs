use std::collections::HashMap;

use keyring::{Entry, Error as KeyringError};
use keyring_core::Entry as CoreEntry;

use crate::credentials::{BulkCredentialCleanup, CredentialStore};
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

fn outstanding_error_hint() -> &'static str {
    "Secure credential storage is unavailable. Kordexa will not store passwords in plain text."
}

fn search_owned_entries(service: &str) -> Result<Vec<CoreEntry>, AppError> {
    if let Err(error) = keyring::Entry::store_status() {
        return Err(AppError::Credential(format!(
            "{}{error}",
            outstanding_error_hint()
        )));
    }

    #[cfg(target_os = "windows")]
    {
        let pattern = format!(r"\.{}$", regex_escape(service));
        let spec = HashMap::from([("pattern", pattern.as_str())]);
        CoreEntry::search(&spec).map_err(|error| {
            AppError::Credential(format!("Unable to list Kordexa credentials: {error}"))
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let spec = HashMap::from([("service", service)]);
        CoreEntry::search(&spec).map_err(|error| {
            AppError::Credential(format!("Unable to list Kordexa credentials: {error}"))
        })
    }
}

#[cfg(target_os = "windows")]
fn regex_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() * 2);
    for character in value.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '-') {
            escaped.push(character);
        } else {
            escaped.push('\\');
            escaped.push(character);
        }
    }
    escaped
}

/// Kordexa credential references always identify the record they belong to.
/// On Windows the Credential Manager target name is built as
/// `{reference}.{service}`, so checking both sides of that mapping prevents a
/// differently segmented target from being mistaken for a Kordexa entry.
#[cfg(any(target_os = "windows", test))]
fn is_kordexa_reference(reference: &str) -> bool {
    reference.starts_with("session:")
        || reference.starts_with("tacacs:")
        || reference.starts_with("sync-group:")
}

fn entry_is_owned(entry: &CoreEntry, service: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        let suffix = format!(".{service}");
        entry
            .get_attributes()
            .ok()
            .and_then(|attributes| attributes.get("target_name").cloned())
            .and_then(|target| target.strip_suffix(&suffix).map(str::to_string))
            .is_some_and(|reference| is_kordexa_reference(&reference))
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some((entry_service, _)) = entry.get_specifiers() {
            return entry_service == service;
        }
        entry
            .get_attributes()
            .ok()
            .and_then(|attributes| attributes.get("service").cloned())
            .is_some_and(|entry_service| entry_service == service)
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

    fn delete_all_owned_secrets(&self) -> Result<BulkCredentialCleanup, AppError> {
        let entries = search_owned_entries(&self.service)?;
        let mut cleanup = BulkCredentialCleanup::default();
        for entry in entries {
            if !entry_is_owned(&entry, &self.service) {
                // On Windows the search pattern can match a differently
                // segmented target from another application; leave it alone.
                // On other platforms the search already required our exact
                // service attribute, so an unverifiable entry is reported as
                // failed rather than silently omitted.
                #[cfg(not(target_os = "windows"))]
                {
                    cleanup.failed += 1;
                }
                continue;
            }
            match entry.delete_credential() {
                Ok(()) => cleanup.deleted += 1,
                Err(keyring_core::Error::NoEntry) => {}
                Err(_) => cleanup.failed += 1,
            }
        }
        Ok(cleanup)
    }
}

#[cfg(test)]
mod tests {
    use super::is_kordexa_reference;

    #[test]
    fn owned_reference_prefixes_are_recognised() {
        assert!(is_kordexa_reference("session:abc:def"));
        assert!(is_kordexa_reference("tacacs:abc:def"));
        assert!(is_kordexa_reference("sync-group:abc:v1"));
        assert!(!is_kordexa_reference(""));
        assert!(!is_kordexa_reference("other:abc"));
        assert!(!is_kordexa_reference("session"));
    }
}
