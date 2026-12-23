/// Bytes emitted by a protocol parser for the renderer and any protocol-level
/// responses that must be written back to the remote host.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProtocolOutput {
    pub output: Vec<u8>,
    pub responses: Vec<u8>,
}

/// Protocol-independent terminal protocol interface.
///
/// `TerminalManager` and sessions depend only on this trait, so future
/// protocols (SSH, serial, ...) can be added under `protocol/` without
/// changing connection lifecycle, input routing, buffering or renderer code.
pub trait TerminalProtocol: Send {
    fn protocol_id(&self) -> &'static str;

    /// Parses remote bytes incrementally and returns clean terminal data and
    /// any protocol negotiation responses that must be sent to the host.
    fn feed(&mut self, input: &[u8]) -> ProtocolOutput;

    /// Encodes user input for transmission over this protocol.
    #[allow(dead_code)]
    fn encode_input(&self, input: &str) -> Vec<u8>;

    /// Updates the negotiated terminal size and returns a resize frame when
    /// the protocol supports/needs one.
    fn update_window_size(&mut self, cols: u16, rows: u16) -> Option<Vec<u8>>;
}
