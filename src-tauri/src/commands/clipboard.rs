use crate::error::AppError;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::process::{Command, Stdio};

/// Reads plain text directly from the operating system clipboard so pasting
/// text copied *outside* Kordexa works reliably even when the webview's
/// `navigator.clipboard.readText()` API is restricted or empty.
#[tauri::command]
pub fn clipboard_read_text() -> Result<String, AppError> {
    #[cfg(target_os = "linux")]
    {
        if let Some(text) = try_read_cmd("wl-paste", &["--no-newline"]) {
            return Ok(text);
        }
        if let Some(text) = try_read_cmd("xclip", &["-o", "-selection", "clipboard"]) {
            return Ok(text);
        }
        if let Some(text) = try_read_cmd("xsel", &["--clipboard", "--output"]) {
            return Ok(text);
        }
        Err(AppError::Validation(
            "Unable to read system clipboard. Install wl-clipboard or xclip if needed.".to_string(),
        ))
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(text) = windows_clipboard::read_text() {
            return Ok(text);
        }
        Err(AppError::Validation(
            "Unable to read Windows clipboard.".to_string(),
        ))
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(text) = try_read_cmd("pbpaste", &[]) {
            return Ok(text);
        }
        Err(AppError::Validation(
            "Unable to read macOS clipboard.".to_string(),
        ))
    }
}

/// Writes plain text directly to the operating system clipboard.
#[tauri::command]
pub fn clipboard_write_text(text: String) -> Result<(), AppError> {
    if text.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        if try_write_cmd("wl-copy", &[], &text) {
            return Ok(());
        }
        if try_write_cmd("xclip", &["-i", "-selection", "clipboard"], &text) {
            return Ok(());
        }
        if try_write_cmd("xsel", &["--clipboard", "--input"], &text) {
            return Ok(());
        }
        Err(AppError::Validation(
            "Unable to write system clipboard.".to_string(),
        ))
    }

    #[cfg(target_os = "windows")]
    {
        if windows_clipboard::write_text(&text).is_ok() {
            return Ok(());
        }
        Err(AppError::Validation(
            "Unable to write Windows clipboard.".to_string(),
        ))
    }

    #[cfg(target_os = "macos")]
    {
        if try_write_cmd("pbcopy", &[], &text) {
            return Ok(());
        }
        Err(AppError::Validation(
            "Unable to write macOS clipboard.".to_string(),
        ))
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn try_read_cmd(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Some(text)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn try_write_cmd(program: &str, args: &[&str], text: &str) -> bool {
    use std::io::Write;
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(text.as_bytes()).is_err() {
            let _ = child.wait();
            return false;
        }
    }
    child.wait().map(|status| status.success()).unwrap_or(false)
}

/// Native Win32 clipboard access for Windows.
///
/// Previously this spawned `powershell.exe`, which briefly opened a console
/// window on every copy/paste. Calling the Win32 clipboard APIs directly keeps
/// clipboard operations in-process and completely silent.
#[cfg(target_os = "windows")]
mod windows_clipboard {
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{GlobalFree, HANDLE};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Ole::{CF_TEXT, CF_UNICODETEXT};

    struct ClipboardGuard;

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    fn open_clipboard() -> bool {
        for attempt in 0..10 {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return true;
            }
            if attempt < 9 {
                thread::sleep(Duration::from_millis(5));
            }
        }
        false
    }

    fn read_handle(handle: HANDLE, wide: bool) -> Option<String> {
        if handle.is_null() {
            return None;
        }
        unsafe {
            let locked = GlobalLock(handle);
            if locked.is_null() {
                return None;
            }
            let size = GlobalSize(handle);
            let text = if wide {
                let units = size / std::mem::size_of::<u16>();
                let slice = std::slice::from_raw_parts(locked.cast::<u16>(), units);
                let end = slice.iter().position(|&unit| unit == 0).unwrap_or(units);
                String::from_utf16_lossy(&slice[..end])
            } else {
                let slice = std::slice::from_raw_parts(locked.cast::<u8>(), size);
                let end = slice.iter().position(|&byte| byte == 0).unwrap_or(size);
                String::from_utf8_lossy(&slice[..end]).into_owned()
            };
            let _ = GlobalUnlock(handle);
            Some(text)
        }
    }

    pub fn read_text() -> Option<String> {
        if !open_clipboard() {
            return None;
        }
        let _guard = ClipboardGuard;
        unsafe {
            if let Some(text) = read_handle(GetClipboardData(u32::from(CF_UNICODETEXT)), true) {
                return Some(text);
            }
            if let Some(text) = read_handle(GetClipboardData(u32::from(CF_TEXT)), false) {
                return Some(text);
            }
        }
        // The clipboard is readable but does not contain plain text.
        Some(String::new())
    }

    pub fn write_text(text: &str) -> Result<(), ()> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();
        if !open_clipboard() {
            return Err(());
        }
        let _guard = ClipboardGuard;
        unsafe {
            if EmptyClipboard() == 0 {
                return Err(());
            }
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if handle.is_null() {
                return Err(());
            }
            let locked = GlobalLock(handle);
            if locked.is_null() {
                let _ = GlobalFree(handle);
                return Err(());
            }
            ptr::copy_nonoverlapping(wide.as_ptr(), locked.cast::<u16>(), wide.len());
            let _ = GlobalUnlock(handle);
            if SetClipboardData(u32::from(CF_UNICODETEXT), handle).is_null() {
                let _ = GlobalFree(handle);
                return Err(());
            }
            // On success the system owns the HGLOBAL and frees it later.
        }
        Ok(())
    }
}
