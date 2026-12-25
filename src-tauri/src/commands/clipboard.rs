use std::sync::{Mutex, MutexGuard};

use arboard::Clipboard;
use tauri::{AppHandle, Manager};

use crate::error::AppError;

/// Process-wide system clipboard access through `arboard`.
///
/// The clipboard implementation is kept alive for the lifetime of the
/// application so copied terminal selections remain available to desktop
/// clipboard managers. All access happens on a blocking worker thread:
/// Linux/X11 and Wayland clipboard reads can wait for another process (such
/// as the app's own WebKitGTK webview) to answer a selection request, which
/// would deadlock if run on the UI/main thread.
pub struct ClipboardManager {
    clipboard: Mutex<Option<Clipboard>>,
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            clipboard: Mutex::new(None),
        }
    }

    fn access(&self) -> Result<MutexGuard<'_, Option<Clipboard>>, AppError> {
        let mut guard = self
            .clipboard
            .lock()
            .map_err(|_| AppError::Io("System clipboard lock is unavailable.".to_string()))?;
        if guard.is_none() {
            match Clipboard::new() {
                Ok(clipboard) => *guard = Some(clipboard),
                Err(error) => {
                    return Err(AppError::Validation(format!(
                        "Unable to access the system clipboard: {error}"
                    )));
                }
            }
        }
        Ok(guard)
    }

    pub fn read_text(&self) -> Result<String, AppError> {
        let mut guard = self.access()?;
        let clipboard = guard
            .as_mut()
            .ok_or_else(|| AppError::Validation("System clipboard is unavailable.".to_string()))?;
        read_text_result(clipboard.get_text())
    }

    pub fn write_text(&self, text: &str) -> Result<(), AppError> {
        let mut guard = self.access()?;
        let clipboard = guard
            .as_mut()
            .ok_or_else(|| AppError::Validation("System clipboard is unavailable.".to_string()))?;
        clipboard.set_text(text).map_err(|error| {
            AppError::Validation(format!("Unable to write to the system clipboard: {error}"))
        })
    }

    /// Releases clipboard ownership cleanly on application exit so Linux
    /// clipboard managers can take over the last copied value.
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.clipboard.lock() {
            guard.take();
        }
    }
}

impl Default for ClipboardManager {
    fn default() -> Self {
        Self::new()
    }
}

fn read_text_result(result: Result<String, arboard::Error>) -> Result<String, AppError> {
    match result {
        Ok(text) => Ok(text),
        // An empty clipboard or non-text contents (for example an image) are
        // valid clipboard states rather than clipboard failures. Returning an
        // empty string lets callers avoid pasting stale fallback text.
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        Err(error) => Err(AppError::Validation(format!(
            "Unable to read from the system clipboard: {error}"
        ))),
    }
}

/// Reads plain text directly from the operating system clipboard.
///
/// Runs on a blocking worker thread so webview/GTK-owned clipboard data can
/// be served by the main loop while the native read is in progress.
#[tauri::command]
pub async fn clipboard_read_text(app: AppHandle) -> Result<String, AppError> {
    tauri::async_runtime::spawn_blocking(move || app.state::<ClipboardManager>().read_text())
        .await
        .map_err(|error| AppError::Io(format!("Clipboard read task failed: {error}")))?
}

/// Writes plain text directly to the operating system clipboard.
#[tauri::command]
pub async fn clipboard_write_text(app: AppHandle, text: String) -> Result<(), AppError> {
    if text.is_empty() {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || app.state::<ClipboardManager>().write_text(&text))
        .await
        .map_err(|error| AppError::Io(format!("Clipboard write task failed: {error}")))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn empty_clipboard_manager_starts_without_initializing_native_clipboard() {
        let manager = ClipboardManager::new();
        assert!(manager.clipboard.lock().expect("lock").is_none());
        manager.shutdown();
    }

    #[test]
    fn clipboard_manager_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Arc<ClipboardManager>>();
    }

    #[test]
    fn unavailable_clipboard_content_reads_as_empty_text() {
        assert_eq!(
            read_text_result(Err(arboard::Error::ContentNotAvailable)).expect("empty clipboard"),
            ""
        );
    }

    #[test]
    fn other_clipboard_read_failures_surface_as_validation_errors() {
        let error = read_text_result(Err(arboard::Error::ClipboardOccupied))
            .expect_err("occupied clipboard should fail");
        assert!(matches!(error, AppError::Validation(_)));
        assert!(error
            .to_string()
            .contains("Unable to read from the system clipboard"));
    }
}
