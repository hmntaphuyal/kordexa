use serde::ser::{Serialize, SerializeStruct, Serializer};
use thiserror::Error;

/// Typed application error returned by commands and service operations.
///
/// Errors are serialized as `{ code, message }` for the frontend. Messages are
/// written to avoid including credentials or raw SQL statements.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("A database error occurred: {0}")]
    Database(String),
    #[error("{0}")]
    Credential(String),
    #[error("{0}")]
    Network(String),
    #[error("{0}")]
    Io(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::Database(_) => "database",
            Self::Credential(_) => "credential",
            Self::Network(_) => "network",
            Self::Io(_) => "io",
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("CommandError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_code_and_message() {
        let json = serde_json::to_value(AppError::Validation("Name is required.".into()))
            .expect("error should serialize");
        assert_eq!(json["code"], "validation");
        assert_eq!(json["message"], "Name is required.");
    }
}
