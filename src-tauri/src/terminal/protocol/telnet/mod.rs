use std::collections::HashSet;

use super::traits::{ProtocolOutput, TerminalProtocol};

pub const TELNET_PROTOCOL_ID: &str = "telnet";

/// Telnet protocol bytes (RFC 854).
pub const IAC: u8 = 255;
pub const SB: u8 = 250;
pub const WILL: u8 = 251;
pub const WONT: u8 = 252;
pub const DO: u8 = 253;
pub const DONT: u8 = 254;
pub const SE: u8 = 240;

pub const OPT_BINARY: u8 = 0;
pub const OPT_ECHO: u8 = 1;
pub const OPT_SUPPRESS_GO_AHEAD: u8 = 3;
pub const OPT_TERMINAL_TYPE: u8 = 24;
pub const OPT_NAWS: u8 = 31;

const TTYPE_IS: u8 = 0;
const TTYPE_SEND: u8 = 1;

const MAX_SUBNEGOTIATION: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseState {
    Data,
    Iac,
    Negotiate(u8),
    Subnegotiation,
    SubnegotiationIac,
}

/// Incremental Telnet client protocol handler.
///
/// It understands IAC escaping, option negotiation and the TTYPE/NAWS
/// subnegotiations. It never treats negotiation bytes as terminal output.
/// The parser is independent of sockets so it can be unit tested and reused
/// across reconnects.
#[derive(Debug, Clone)]
pub struct TelnetProtocol {
    state: ParseState,
    local_enabled: HashSet<u8>,
    remote_enabled: HashSet<u8>,
    subnegotiation: Vec<u8>,
    subnegotiation_overflow: bool,
    terminal_type: String,
    cols: u16,
    rows: u16,
}

impl TelnetProtocol {
    pub fn new(terminal_type: impl Into<String>, cols: u16, rows: u16) -> Self {
        Self {
            state: ParseState::Data,
            local_enabled: HashSet::new(),
            remote_enabled: HashSet::new(),
            subnegotiation: Vec::new(),
            subnegotiation_overflow: false,
            terminal_type: sanitize_terminal_type(&terminal_type.into()),
            cols: cols.max(1),
            rows: rows.max(1),
        }
    }

    /// Parses remote bytes and returns terminal output plus negotiation frames.
    pub fn feed(&mut self, input: &[u8]) -> ProtocolOutput {
        let mut output = Vec::new();
        let mut responses = Vec::new();

        for &byte in input {
            match self.state {
                ParseState::Data => {
                    if byte == IAC {
                        self.state = ParseState::Iac;
                    } else {
                        output.push(byte);
                    }
                }
                ParseState::Iac => match byte {
                    IAC => {
                        output.push(IAC);
                        self.state = ParseState::Data;
                    }
                    WILL | WONT | DO | DONT => {
                        self.state = ParseState::Negotiate(byte);
                    }
                    SB => {
                        self.subnegotiation.clear();
                        self.subnegotiation_overflow = false;
                        self.state = ParseState::Subnegotiation;
                    }
                    // Two-byte commands (NOP, GA, AYT, EC, EL, ...) are not
                    // terminal data and are ignored by the client.
                    _ => {
                        self.state = ParseState::Data;
                    }
                },
                ParseState::Negotiate(verb) => {
                    self.handle_negotiation(verb, byte, &mut responses);
                    self.state = ParseState::Data;
                }
                ParseState::Subnegotiation => {
                    if byte == IAC {
                        self.state = ParseState::SubnegotiationIac;
                    } else {
                        self.push_subnegotiation_byte(byte);
                    }
                }
                ParseState::SubnegotiationIac => match byte {
                    SE => {
                        if !self.subnegotiation_overflow {
                            self.handle_subnegotiation(&mut responses);
                        }
                        self.subnegotiation.clear();
                        self.subnegotiation_overflow = false;
                        self.state = ParseState::Data;
                    }
                    IAC => {
                        self.push_subnegotiation_byte(IAC);
                        self.state = ParseState::Subnegotiation;
                    }
                    _ => {
                        // Malformed subnegotiation: abandon it without
                        // letting control bytes reach the terminal.
                        self.subnegotiation.clear();
                        self.subnegotiation_overflow = false;
                        self.state = ParseState::Data;
                    }
                },
            }
        }

        ProtocolOutput { output, responses }
    }

    /// Updates the negotiated NAWS window size. Returns a NAWS frame when the
    /// server has enabled NAWS; otherwise `None`.
    pub fn update_window_size(&mut self, cols: u16, rows: u16) -> Option<Vec<u8>> {
        self.cols = cols.max(1);
        self.rows = rows.max(1);
        if self.local_enabled.contains(&OPT_NAWS) {
            Some(build_naws_frame(self.cols, self.rows))
        } else {
            None
        }
    }

    #[allow(dead_code)]
    pub fn remote_echo(&self) -> bool {
        self.remote_enabled.contains(&OPT_ECHO)
    }

    fn push_subnegotiation_byte(&mut self, byte: u8) {
        if self.subnegotiation.len() < MAX_SUBNEGOTIATION {
            self.subnegotiation.push(byte);
        } else {
            self.subnegotiation_overflow = true;
        }
    }

    fn handle_negotiation(&mut self, verb: u8, option: u8, responses: &mut Vec<u8>) {
        match verb {
            DO => {
                // The server asks us to enable a local option.
                if supports_local_option(option) {
                    if self.local_enabled.insert(option) {
                        responses.extend_from_slice(&[IAC, WILL, option]);
                        match option {
                            OPT_NAWS => {
                                responses
                                    .extend_from_slice(&build_naws_frame(self.cols, self.rows));
                            }
                            OPT_TERMINAL_TYPE => {
                                // RFC 1091: wait for the server's TTYPE SEND
                                // subnegotiation before sending TTYPE IS.
                            }
                            _ => {}
                        }
                    }
                } else {
                    responses.extend_from_slice(&[IAC, WONT, option]);
                }
            }
            DONT => {
                // The server asks us to disable a local option.
                if self.local_enabled.remove(&option) {
                    responses.extend_from_slice(&[IAC, WONT, option]);
                }
            }
            WILL => {
                // The server offers to enable a remote option.
                if supports_remote_option(option) {
                    if self.remote_enabled.insert(option) {
                        responses.extend_from_slice(&[IAC, DO, option]);
                    }
                } else {
                    responses.extend_from_slice(&[IAC, DONT, option]);
                }
            }
            WONT if self.remote_enabled.remove(&option) => {
                responses.extend_from_slice(&[IAC, DONT, option]);
            }
            _ => {}
        }
    }

    fn handle_subnegotiation(&mut self, responses: &mut Vec<u8>) {
        if self.subnegotiation.first().copied() == Some(OPT_TERMINAL_TYPE)
            && self.subnegotiation.get(1).copied() == Some(TTYPE_SEND)
        {
            let mut payload = Vec::with_capacity(self.terminal_type.len() + 6);
            payload.extend_from_slice(&[IAC, SB, OPT_TERMINAL_TYPE, TTYPE_IS]);
            append_escaped(&mut payload, self.terminal_type.as_bytes());
            payload.extend_from_slice(&[IAC, SE]);
            responses.extend_from_slice(&payload);
        }
    }
}

impl TerminalProtocol for TelnetProtocol {
    fn protocol_id(&self) -> &'static str {
        TELNET_PROTOCOL_ID
    }

    fn feed(&mut self, input: &[u8]) -> ProtocolOutput {
        TelnetProtocol::feed(self, input)
    }

    fn encode_input(&self, input: &str) -> Vec<u8> {
        encode_input(input)
    }

    fn update_window_size(&mut self, cols: u16, rows: u16) -> Option<Vec<u8>> {
        TelnetProtocol::update_window_size(self, cols, rows)
    }
}

fn supports_local_option(option: u8) -> bool {
    matches!(option, OPT_SUPPRESS_GO_AHEAD | OPT_TERMINAL_TYPE | OPT_NAWS)
}

fn supports_remote_option(option: u8) -> bool {
    matches!(option, OPT_BINARY | OPT_ECHO | OPT_SUPPRESS_GO_AHEAD)
}

fn append_escaped(destination: &mut Vec<u8>, bytes: &[u8]) {
    for &byte in bytes {
        destination.push(byte);
        if byte == IAC {
            destination.push(IAC);
        }
    }
}

fn build_naws_frame(cols: u16, rows: u16) -> Vec<u8> {
    let mut frame = Vec::with_capacity(9);
    frame.extend_from_slice(&[IAC, SB, OPT_NAWS]);
    append_escaped(&mut frame, &cols.to_be_bytes());
    append_escaped(&mut frame, &rows.to_be_bytes());
    frame.extend_from_slice(&[IAC, SE]);
    frame
}

fn sanitize_terminal_type(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(|c| c.is_control() || c == '\u{7f}')
        || trimmed.len() > 64
    {
        "xterm-256color".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Encodes typed terminal input for NVT transmission.
///
/// Bare carriage returns and line feeds become CR LF, DEL (`0x7F`, the key
/// xterm.js emits for Backspace) becomes Telnet Backspace (`0x08`) which OLTs
/// and routers recognize for erasing characters, and 0xFF is escaped as IAC
/// IAC. No logging or echoing happens here so passwords never enter logs.
pub fn encode_input(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut encoded = Vec::with_capacity(bytes.len() + 8);
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                encoded.push(b'\r');
                if bytes.get(index + 1) == Some(&b'\n') {
                    encoded.push(b'\n');
                    index += 2;
                } else {
                    encoded.push(b'\n');
                    index += 1;
                }
            }
            b'\n' => {
                encoded.extend_from_slice(b"\r\n");
                index += 1;
            }
            b'\x7f' => {
                encoded.push(0x08);
                index += 1;
            }
            IAC => {
                encoded.extend_from_slice(&[IAC, IAC]);
                index += 1;
            }
            byte => {
                encoded.push(byte);
                index += 1;
            }
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_negotiation_and_answers_naws_and_ttype() {
        let mut protocol = TelnetProtocol::new("vt100", 120, 40);
        let outcome = protocol.feed(&[IAC, DO, OPT_NAWS]);
        assert!(outcome.output.is_empty());
        // WILL NAWS followed by the 120x40 NAWS frame.
        assert_eq!(
            outcome.responses,
            vec![IAC, WILL, OPT_NAWS, IAC, SB, OPT_NAWS, 0, 120, 0, 40, IAC, SE]
        );

        // Duplicate DO NAWS is ignored to prevent negotiation loops.
        let duplicate = protocol.feed(&[IAC, DO, OPT_NAWS]);
        assert!(duplicate.responses.is_empty());

        let ttype = protocol.feed(&[IAC, DO, OPT_TERMINAL_TYPE]);
        assert_eq!(ttype.responses, vec![IAC, WILL, OPT_TERMINAL_TYPE]);
        let send = protocol.feed(&[IAC, SB, OPT_TERMINAL_TYPE, TTYPE_SEND, IAC, SE]);
        assert_eq!(send.responses, b"\xff\xfa\x18\x00vt100\xff\xf0".to_vec());
    }

    #[test]
    fn rejects_unsupported_options_without_looping() {
        let mut protocol = TelnetProtocol::new("xterm-256color", 80, 24);
        let outcome = protocol.feed(&[IAC, DO, 39]);
        assert_eq!(outcome.responses, vec![IAC, WONT, 39]);
        let outcome = protocol.feed(&[IAC, WILL, 99]);
        assert_eq!(outcome.responses, vec![IAC, DONT, 99]);
        assert!(outcome.output.is_empty());
    }

    #[test]
    fn handles_remote_echo_and_disable_handshake() {
        let mut protocol = TelnetProtocol::new("xterm-256color", 80, 24);
        let outcome = protocol.feed(&[IAC, WILL, OPT_ECHO]);
        assert_eq!(outcome.responses, vec![IAC, DO, OPT_ECHO]);
        assert!(protocol.remote_echo());
        let outcome = protocol.feed(&[IAC, WONT, OPT_ECHO]);
        assert_eq!(outcome.responses, vec![IAC, DONT, OPT_ECHO]);
        assert!(!protocol.remote_echo());
        let outcome = protocol.feed(&[IAC, DONT, OPT_NAWS]);
        assert!(outcome.responses.is_empty());
    }

    #[test]
    fn passes_data_and_escaped_iac_across_chunk_boundaries() {
        let mut protocol = TelnetProtocol::new("xterm-256color", 80, 24);
        let first = protocol.feed(b"hello\xff");
        assert_eq!(first.output, b"hello");
        let second = protocol.feed(b"\xffworld\xff\xfd\x03rest");
        // The leading IAC IAC is a literal 0xFF; IAC DO SGA is negotiation.
        assert_eq!(second.output, b"\xffworldrest".to_vec());
        assert_eq!(second.responses, vec![IAC, WILL, OPT_SUPPRESS_GO_AHEAD]);

        let split = protocol.feed(&[IAC]);
        assert!(split.output.is_empty());
        let split2 = protocol.feed(&[DO, OPT_SUPPRESS_GO_AHEAD]);
        assert!(split2.responses.is_empty()); // already enabled
        let literal = protocol.feed(b"\xff\xffok");
        assert_eq!(literal.output, b"\xffok".to_vec());
    }

    #[test]
    fn strips_subnegotiation_and_handles_split_iac_se() {
        let mut protocol = TelnetProtocol::new("xterm-256color", 80, 24);
        let outcome = protocol.feed(&[b'a', IAC, SB, OPT_NAWS, 0, 80, 0, 24, IAC]);
        assert_eq!(outcome.output, b"a");
        let rest = protocol.feed(&[SE, b'b']);
        assert_eq!(rest.output, b"b");
    }

    #[test]
    fn updates_naws_only_when_enabled() {
        let mut protocol = TelnetProtocol::new("xterm-256color", 80, 24);
        assert!(protocol.update_window_size(100, 30).is_none());
        protocol.feed(&[IAC, DO, OPT_NAWS]);
        let frame = protocol
            .update_window_size(255, 24)
            .expect("NAWS frame expected");
        // 255 must be escaped inside the subnegotiation.
        assert_eq!(frame, vec![IAC, SB, OPT_NAWS, 0, 255, 255, 0, 24, IAC, SE]);
    }

    #[test]
    fn encodes_input_line_endings_and_iac() {
        assert_eq!(encode_input("show ver\r"), b"show ver\r\n");
        assert_eq!(encode_input("a\nb\r\nc"), b"a\r\nb\r\nc");
        assert_eq!(encode_input("x\u{ff}"), "x\u{ff}".as_bytes());
        assert_eq!(encode_input("\u{1b}[A"), b"\x1b[A");
    }

    #[test]
    fn encodes_backspace_as_telnet_bs_and_preserves_long_input() {
        // xterm.js sends DEL (0x7f) for Backspace; Telnet devices expect BS.
        assert_eq!(encode_input("show ver\x7f"), b"show ver\x08");
        assert_eq!(encode_input("\x7f\x7f\x08"), b"\x08\x08\x08");

        let long_command = format!("interface {}\r", "gpon-onu_1/1/1:".repeat(512));
        let encoded = encode_input(&long_command);
        assert_eq!(encoded.len(), long_command.len() + 1);
        assert!(encoded.starts_with(b"interface gpon-onu_1/1/1:"));
        assert!(encoded.ends_with(b"\r\n"));
    }

    #[test]
    fn trait_implementation_forwards_protocol_behavior() {
        let mut protocol = TelnetProtocol::new("vt100", 80, 24);
        assert_eq!(protocol.protocol_id(), "telnet");
        assert_eq!(protocol.encode_input("ls\r"), b"ls\r\n");
        let outcome = TerminalProtocol::feed(&mut protocol, &[IAC, DO, OPT_NAWS]);
        assert!(outcome.responses.starts_with(&[IAC, WILL, OPT_NAWS]));
        assert!(TerminalProtocol::update_window_size(&mut protocol, 100, 30).is_some());
    }

    #[test]
    fn parses_incrementally_one_byte_at_a_time() {
        let mut protocol = TelnetProtocol::new("vt100", 80, 24);
        let wire = vec![
            b'o',
            b'k',
            IAC,
            WILL,
            OPT_ECHO,
            IAC,
            DO,
            OPT_NAWS,
            IAC,
            DO,
            OPT_TERMINAL_TYPE,
        ];
        let mut output = Vec::new();
        let mut responses = Vec::new();
        for byte in wire {
            let outcome = protocol.feed(&[byte]);
            output.extend(outcome.output);
            responses.extend(outcome.responses);
        }
        assert_eq!(output, b"ok");
        assert!(responses.windows(3).any(|w| w == [IAC, WILL, OPT_NAWS]));
        assert!(responses
            .windows(3)
            .any(|w| w == [IAC, WILL, OPT_TERMINAL_TYPE]));
    }
}
