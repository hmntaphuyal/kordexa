use crate::error::AppError;

pub(crate) fn manager_unavailable() -> AppError {
    AppError::Network("The terminal manager is unavailable.".to_string())
}

pub(crate) fn connection_inactive() -> AppError {
    AppError::Network("The terminal connection is no longer active.".to_string())
}

pub(crate) fn invalid_terminal_id() -> AppError {
    AppError::Validation("Invalid terminal identifier.".to_string())
}
