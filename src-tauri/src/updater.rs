use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

use crate::error::AppError;
use crate::state::AppState;

/// Event emitted for every meaningful updater state/progress transition.
pub const UPDATER_EVENT_NAME: &str = "updater:event";
/// Network timeout for checking the release manifest.
pub const UPDATER_CHECK_TIMEOUT_SECS: u64 = 25;
/// Download operation timeout (large installers on slow links).
pub const UPDATER_DOWNLOAD_TIMEOUT_SECS: u64 = 600;
const MAX_RELEASE_NOTES_CHARS: usize = 16_000;
const PROGRESS_EMIT_STEP_BYTES: u64 = 128 * 1024;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdaterState {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Installing,
    Error,
}

/// Secret-free description of an update announced by the release endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    pub version: String,
    pub notes: Option<String>,
    pub published_at_ms: Option<i64>,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterSnapshot {
    pub current_version: String,
    pub state: UpdaterState,
    pub update: Option<AvailableUpdate>,
    pub progress: Option<DownloadProgress>,
    pub error: Option<String>,
    pub last_checked_at_ms: Option<u64>,
}

impl Default for UpdaterSnapshot {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            state: UpdaterState::Idle,
            update: None,
            progress: None,
            error: None,
            last_checked_at_ms: None,
        }
    }
}

struct UpdaterInner {
    snapshot: UpdaterSnapshot,
    pending_update: Option<Update>,
    busy: bool,
}

/// Small state machine guarding update checks and installs so concurrent
/// commands cannot overlap or install an update that was not checked.
pub struct UpdaterManager {
    inner: Mutex<UpdaterInner>,
}

impl Default for UpdaterManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(UpdaterInner {
                snapshot: UpdaterSnapshot::default(),
                pending_update: None,
                busy: false,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, UpdaterInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn snapshot(&self) -> UpdaterSnapshot {
        self.lock().snapshot.clone()
    }

    fn emit_current(&self, app: &AppHandle) {
        let snapshot = self.snapshot();
        let _ = app.emit(UPDATER_EVENT_NAME, snapshot);
    }

    fn set_error(&self, message: String) {
        let mut inner = self.lock();
        inner.busy = false;
        inner.snapshot.state = UpdaterState::Error;
        inner.snapshot.error = Some(message);
        inner.snapshot.progress = None;
    }

    /// Checks the configured HTTPS release manifest. Never installs anything.
    pub async fn check(&self, app: &AppHandle) -> Result<UpdaterSnapshot, AppError> {
        {
            let mut inner = self.lock();
            if inner.busy {
                return Err(AppError::Conflict(
                    "An update operation is already in progress.".to_string(),
                ));
            }
            inner.busy = true;
            inner.snapshot.state = UpdaterState::Checking;
            inner.snapshot.error = None;
            inner.snapshot.progress = None;
            inner.snapshot.last_checked_at_ms = Some(now_ms());
        }
        self.emit_current(app);

        let result = async {
            let updater = app
                .updater_builder()
                .timeout(Duration::from_secs(UPDATER_CHECK_TIMEOUT_SECS))
                .build()
                .map_err(|error| describe_updater_error(&error))?;
            updater
                .check()
                .await
                .map_err(|error| describe_updater_error(&error))
        }
        .await;

        match result {
            Ok(Some(mut update)) => {
                // The plugin leaves per-update download timeout unset; set a
                // generous bound so a stalled connection cannot hang forever.
                update.timeout = Some(Duration::from_secs(UPDATER_DOWNLOAD_TIMEOUT_SECS));
                let current = app.package_info().version.clone();
                let available = match validate_release_metadata(
                    &current,
                    &update.version,
                    update.download_url.as_str(),
                    &update.signature,
                ) {
                    Ok(version) => AvailableUpdate {
                        version: version.to_string(),
                        notes: update
                            .body
                            .as_deref()
                            .map(|body| truncate_notes(body, MAX_RELEASE_NOTES_CHARS)),
                        published_at_ms: update
                            .date
                            .map(|date| date.unix_timestamp().saturating_mul(1000)),
                        target: update.target.clone(),
                    },
                    Err(message) => {
                        self.set_error(message);
                        self.emit_current(app);
                        return Ok(self.snapshot());
                    }
                };
                {
                    let mut inner = self.lock();
                    inner.busy = false;
                    inner.pending_update = Some(update);
                    inner.snapshot.state = UpdaterState::Available;
                    inner.snapshot.update = Some(available);
                    inner.snapshot.progress = None;
                    inner.snapshot.error = None;
                    inner.snapshot.last_checked_at_ms = Some(now_ms());
                }
            }
            Ok(None) => {
                let mut inner = self.lock();
                inner.busy = false;
                inner.pending_update = None;
                inner.snapshot.state = UpdaterState::UpToDate;
                inner.snapshot.update = None;
                inner.snapshot.progress = None;
                inner.snapshot.error = None;
                inner.snapshot.last_checked_at_ms = Some(now_ms());
            }
            Err(message) => {
                let mut inner = self.lock();
                inner.busy = false;
                // Keep an update discovered by a previous successful check so
                // a transient failed refresh does not hide a valid release.
                if inner.pending_update.is_none() {
                    inner.snapshot.update = None;
                }
                inner.snapshot.state = UpdaterState::Error;
                inner.snapshot.error = Some(message);
                inner.snapshot.progress = None;
                inner.snapshot.last_checked_at_ms = Some(now_ms());
            }
        }
        self.emit_current(app);
        Ok(self.snapshot())
    }

    /// Downloads, verifies and installs the update found by [`Self::check`].
    ///
    /// `force` must only be true after the user explicitly confirms the
    /// active-session warning (or when no terminal sessions are active).
    pub async fn download_and_install(
        &self,
        app: &AppHandle,
        state: &AppState,
        force: bool,
    ) -> Result<UpdaterSnapshot, AppError> {
        let active_sessions = state.terminal.active_count();
        if !force && active_sessions > 0 {
            return Err(AppError::Conflict(format!(
                "{active_sessions} active terminal session(s) will be disconnected when Kordexa restarts. Confirm to continue installing the update."
            )));
        }
        let update = {
            let mut inner = self.lock();
            if inner.busy {
                return Err(AppError::Conflict(
                    "An update operation is already in progress.".to_string(),
                ));
            }
            let Some(update) = inner.pending_update.clone() else {
                return Err(AppError::Conflict(
                    "No verified update is available. Check for updates first.".to_string(),
                ));
            };
            let current = app.package_info().version.clone();
            if let Err(message) = validate_release_metadata(
                &current,
                &update.version,
                update.download_url.as_str(),
                &update.signature,
            ) {
                inner.snapshot.state = UpdaterState::Error;
                inner.snapshot.error = Some(message);
                drop(inner);
                self.emit_current(app);
                return Ok(self.snapshot());
            }
            inner.busy = true;
            inner.snapshot.state = UpdaterState::Downloading;
            inner.snapshot.error = None;
            inner.snapshot.progress = Some(DownloadProgress {
                downloaded_bytes: 0,
                total_bytes: None,
                percent: Some(0.0),
            });
            update
        };
        self.emit_current(app);

        let progress_app = app.clone();
        let progress_sink = |snapshot: UpdaterSnapshot| {
            let _ = progress_app.emit(UPDATER_EVENT_NAME, snapshot);
        };
        let mut downloaded = 0u64;
        let mut last_emitted = 0u64;
        let mut total_bytes: Option<u64> = None;
        let mut last_progress = DownloadProgress {
            downloaded_bytes: 0,
            total_bytes: None,
            percent: Some(0.0),
        };
        let download_result = update
            .download(
                |chunk_len, total| {
                    let chunk_len = chunk_len as u64;
                    downloaded = downloaded.saturating_add(chunk_len);
                    total_bytes = total;
                    if downloaded.saturating_sub(last_emitted) >= PROGRESS_EMIT_STEP_BYTES
                        || total.is_some_and(|total| downloaded >= total)
                    {
                        last_emitted = downloaded;
                        let percent = total_bytes
                            .filter(|total| *total > 0)
                            .map(|total| ((downloaded as f64 / total as f64) * 100.0).min(100.0));
                        last_progress = DownloadProgress {
                            downloaded_bytes: downloaded,
                            total_bytes,
                            percent,
                        };
                        let snapshot = {
                            let mut inner = self.lock();
                            if inner.snapshot.state == UpdaterState::Downloading {
                                inner.snapshot.progress = Some(last_progress.clone());
                                Some(inner.snapshot.clone())
                            } else {
                                None
                            }
                        };
                        if let Some(snapshot) = snapshot {
                            progress_sink(snapshot);
                        }
                    }
                },
                || {},
            )
            .await;

        let bytes = match download_result {
            Ok(bytes) => bytes,
            Err(error) => {
                self.set_error(describe_updater_error(&error));
                self.emit_current(app);
                return Ok(self.snapshot());
            }
        };

        // Defense in depth: download already verifies the signature, but check
        // again immediately before handing bytes to the installer.
        if let Err(error) = update.verify(&bytes) {
            self.set_error(describe_updater_error(&error));
            self.emit_current(app);
            return Ok(self.snapshot());
        }

        {
            let mut inner = self.lock();
            inner.snapshot.state = UpdaterState::Installing;
            inner.snapshot.progress = Some(DownloadProgress {
                downloaded_bytes: downloaded,
                total_bytes: total_bytes.or(Some(downloaded)),
                percent: Some(100.0),
            });
            inner.snapshot.error = None;
        }
        self.emit_current(app);

        // Close active terminal connections before the installer/restart path.
        state.terminal.shutdown_all();

        match update.install(&bytes) {
            Ok(()) => {
                {
                    let mut inner = self.lock();
                    inner.busy = false;
                }
                self.emit_current(app);
                // On Linux/macOS install returns after replacing the package;
                // on Windows the NSIS installer may already have launched the
                // restart path. `restart()` does not return.
                app.restart();
            }
            Err(error) => {
                self.set_error(describe_updater_error(&error));
                self.emit_current(app);
                Ok(self.snapshot())
            }
        }
    }
}

/// Validates a release announced by the update endpoint before exposing it to
/// the UI or allowing it to be downloaded. This is defense in depth on top of
/// the plugin's own semver comparison and minisign signature verification.
pub fn validate_release_metadata(
    current: &Version,
    announced_version: &str,
    download_url: &str,
    signature: &str,
) -> Result<Version, String> {
    let version = Version::parse(announced_version.trim_start_matches('v'))
        .map_err(|_| "The update service announced an invalid version.".to_string())?;
    if version <= *current {
        return Err(format!(
            "The update service did not announce a newer release (announced {version}, running {current})."
        ));
    }
    if !download_url.starts_with("https://") {
        return Err(
            "The update download URL is not HTTPS. Kordexa refuses to download updates over an insecure connection."
                .to_string(),
        );
    }
    if signature.trim().is_empty() {
        return Err(
            "The update service did not provide a package signature. Kordexa refuses to install an unsigned update."
                .to_string(),
        );
    }
    Ok(version)
}

pub fn truncate_notes(notes: &str, max_chars: usize) -> String {
    if notes.chars().count() <= max_chars {
        return notes.to_string();
    }
    let mut truncated: String = notes.chars().take(max_chars).collect();
    truncated.push_str("\n… (release notes truncated)");
    truncated
}

/// Converts updater plugin errors into actionable user-facing messages
/// without exposing sensitive request details.
pub fn describe_updater_error(error: &UpdaterError) -> String {
    match error {
        UpdaterError::ReleaseNotFound => {
            "The update service did not return a valid release manifest. Try again later."
                .to_string()
        }
        UpdaterError::Network(message) => format!(
            "Could not reach the update service. Check your network connection or proxy, then try again. ({message})"
        ),
        UpdaterError::Reqwest(error) if error.is_timeout() => {
            "The update service request timed out. Check your network connection and try again."
                .to_string()
        }
        UpdaterError::Reqwest(_) | UpdaterError::Http(_) | UpdaterError::UrlParse(_) => {
            "Could not reach the update service. Check your network connection or proxy, then try again."
                .to_string()
        }
        UpdaterError::InsecureTransportProtocol => {
            "The update endpoint is not HTTPS. Kordexa refuses to check for updates over an insecure connection."
                .to_string()
        }
        UpdaterError::SignatureUtf8(_)
        | UpdaterError::Base64(_)
        | UpdaterError::Minisign(_) => {
            "The update package signature is invalid. Kordexa refused to install the update."
                .to_string()
        }
        UpdaterError::SignedVersionMismatch { .. } | UpdaterError::MissingSignedVersion => {
            format!(
                "The update package signature is not valid for the announced version. Kordexa refused to install it. ({error})"
            )
        }
        UpdaterError::AuthenticationFailed => {
            "Administrator authentication was cancelled or failed. The update was not installed."
                .to_string()
        }
        UpdaterError::DebInstallFailed | UpdaterError::PackageInstallFailed => {
            "The downloaded update could not be installed by the system package manager. The existing version was left in place; retry or install the downloaded package manually."
                .to_string()
        }
        UpdaterError::InvalidUpdaterFormat => {
            "The downloaded update is not a valid package for this platform.".to_string()
        }
        UpdaterError::TargetNotFound(target) => {
            format!("No update package is available for this platform ({target}).")
        }
        UpdaterError::TargetsNotFound(_) => {
            "No update package is available for this platform or architecture.".to_string()
        }
        UpdaterError::UnsupportedOs | UpdaterError::UnsupportedArch => {
            "Automatic updates are not supported on this platform.".to_string()
        }
        _ => format!("The update could not be completed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_validation_requires_newer_https_signed_release() {
        let current = Version::parse("0.4.0").expect("valid version");
        let https = "https://github.com/hmntaphuyal/kordexa/releases/download/v0.4.1/Kordexa_0.4.1_amd64.deb";
        assert_eq!(
            validate_release_metadata(&current, "0.4.1", https, "sig").expect("valid update"),
            Version::parse("0.4.1").expect("valid version")
        );
        assert_eq!(
            validate_release_metadata(&current, "v0.5.0", https, "sig").expect("prefixed version"),
            Version::parse("0.5.0").expect("valid version")
        );
        for invalid_version in ["0.4.0", "0.3.9", "not-a-version"] {
            assert!(validate_release_metadata(&current, invalid_version, https, "sig").is_err());
        }
        assert!(
            validate_release_metadata(&current, "0.4.1", "http://example.test/a.deb", "sig")
                .is_err()
        );
        assert!(validate_release_metadata(&current, "0.4.1", https, "   ").is_err());
        assert!(validate_release_metadata(&current, "0.4.1", https, "sig").is_ok());
    }

    #[test]
    fn snapshot_serializes_camel_case_and_never_contains_secrets() {
        let snapshot = UpdaterSnapshot {
            current_version: "0.4.0".to_string(),
            state: UpdaterState::Available,
            update: Some(AvailableUpdate {
                version: "0.4.1".to_string(),
                notes: Some("Fixes".to_string()),
                published_at_ms: Some(1_700_000_000_000),
                target: "linux-x86_64-deb".to_string(),
            }),
            progress: Some(DownloadProgress {
                downloaded_bytes: 10,
                total_bytes: Some(100),
                percent: Some(10.0),
            }),
            error: None,
            last_checked_at_ms: Some(1_700_000_000_000),
        };
        let json = serde_json::to_value(&snapshot).expect("snapshot serializes");
        assert_eq!(json["currentVersion"], "0.4.0");
        assert_eq!(json["state"], "available");
        assert_eq!(json["update"]["version"], "0.4.1");
        assert_eq!(json["update"]["publishedAtMs"], 1_700_000_000_000i64);
        assert_eq!(json["progress"]["percent"], 10.0);
        assert_eq!(json["lastCheckedAtMs"], 1_700_000_000_000i64);
    }

    #[test]
    fn signature_and_install_errors_are_actionable() {
        let signature = UpdaterError::SignatureUtf8("bad".to_string());
        let message = describe_updater_error(&signature);
        assert!(message.contains("signature is invalid"));
        assert!(message.contains("refused"));

        let auth = UpdaterError::AuthenticationFailed;
        assert!(describe_updater_error(&auth).contains("cancelled or failed"));

        let target = UpdaterError::TargetNotFound("windows-x86_64".to_string());
        assert!(describe_updater_error(&target).contains("windows-x86_64"));

        let timeout = UpdaterError::Network("timed out".to_string());
        assert!(describe_updater_error(&timeout).contains("network"));
    }

    #[test]
    fn notes_are_bounded_and_manager_starts_idle() {
        let long = "x".repeat(100);
        let truncated = truncate_notes(&long, 20);
        assert!(truncated.starts_with("xxxxxxxxxxxxxxxxxxxx"));
        assert!(truncated.contains("truncated"));
        assert_eq!(truncate_notes("short", 20), "short");

        let manager = UpdaterManager::new();
        let snapshot = manager.snapshot();
        assert_eq!(snapshot.state, UpdaterState::Idle);
        assert_eq!(snapshot.current_version, env!("CARGO_PKG_VERSION"));
        assert!(snapshot.update.is_none());
        assert!(snapshot.error.is_none());
        assert!(snapshot.last_checked_at_ms.is_none());
    }
}
