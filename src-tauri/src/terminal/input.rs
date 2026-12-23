use crate::error::AppError;

/// Upper bound for a single terminal input invocation (typed text or paste).
/// Large enough for long configuration pastes while preventing unbounded IPC
/// allocations.
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;

pub fn validate_input(input: &str) -> Result<(), AppError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(AppError::Validation(format!(
            "Terminal input must be {MAX_INPUT_BYTES} bytes or fewer."
        )));
    }
    Ok(())
}
