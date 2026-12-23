pub mod telnet;
pub mod traits;

pub use traits::TerminalProtocol;

use crate::error::AppError;

/// Protocol identifiers supported by the current native terminal core.
pub const SUPPORTED_PROTOCOLS: &[&str] = &[telnet::TELNET_PROTOCOL_ID];

pub fn normalize_protocol(protocol: &str) -> Result<String, AppError> {
    let normalized = protocol.trim().to_ascii_lowercase();
    if SUPPORTED_PROTOCOLS.contains(&normalized.as_str()) {
        Ok(normalized)
    } else {
        Err(AppError::Validation(format!(
            "The {} protocol is not supported for connections.",
            normalized.to_uppercase()
        )))
    }
}

/// Constructs a protocol parser for a terminal session.
pub fn create(
    protocol: &str,
    terminal_type: &str,
    cols: u16,
    rows: u16,
) -> Result<Box<dyn TerminalProtocol>, AppError> {
    match normalize_protocol(protocol)?.as_str() {
        telnet::TELNET_PROTOCOL_ID => Ok(Box::new(telnet::TelnetProtocol::new(
            terminal_type,
            cols,
            rows,
        ))),
        _ => Err(AppError::Validation(
            "The requested terminal protocol is not supported.".to_string(),
        )),
    }
}

/// Encodes terminal input using the stateless protocol encoding rules so input
/// routing does not need to lock or share the connection's parser state.
pub fn encode_input(protocol: &str, input: &str) -> Result<Vec<u8>, AppError> {
    match normalize_protocol(protocol)?.as_str() {
        telnet::TELNET_PROTOCOL_ID => Ok(telnet::encode_input(input)),
        _ => Err(AppError::Validation(
            "The requested terminal protocol is not supported.".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_telnet_protocol_and_rejects_unknown_protocols() {
        let protocol = create(" Telnet ", "vt100", 80, 24).expect("telnet should be supported");
        assert_eq!(protocol.protocol_id(), "telnet");
        assert!(normalize_protocol("ssh").is_err());
        assert!(create("ssh", "xterm-256color", 80, 24).is_err());
        assert!(encode_input("ssh", "x").is_err());
    }

    #[test]
    fn encodes_input_through_protocol_interface() {
        assert_eq!(
            encode_input("telnet", "show ver\x7f\r").expect("telnet input"),
            b"show ver\x08\r\n"
        );
    }
}
