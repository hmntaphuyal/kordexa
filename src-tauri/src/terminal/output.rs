use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;

use super::buffer::{BoundedOutputBuffer, DEFAULT_OUTPUT_BUFFER_BYTES};

/// Ready-to-emit output event payload and native retention snapshot.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutputSnapshot {
    /// Base64-encoded output bytes.
    pub data: String,
    pub bytes: usize,
    pub dropped_bytes: u64,
    pub total_bytes: u64,
}

pub fn encode_output(data: &[u8]) -> String {
    BASE64.encode(data)
}

/// Native per-terminal output pipeline: bounded retention plus event encoding.
#[derive(Debug)]
pub struct TerminalOutput {
    buffer: BoundedOutputBuffer,
}

impl Default for TerminalOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalOutput {
    pub fn new() -> Self {
        Self {
            buffer: BoundedOutputBuffer::new(DEFAULT_OUTPUT_BUFFER_BYTES),
        }
    }

    pub fn record(&mut self, data: &[u8]) {
        self.buffer.push(data);
    }

    pub fn bytes(&self) -> usize {
        self.buffer.len()
    }

    pub fn dropped_bytes(&self) -> u64 {
        self.buffer.dropped_bytes()
    }

    pub fn snapshot(&self) -> TerminalOutputSnapshot {
        let raw = self.buffer.snapshot();
        TerminalOutputSnapshot {
            data: encode_output(&raw),
            bytes: raw.len(),
            dropped_bytes: self.buffer.dropped_bytes(),
            total_bytes: self.buffer.total_bytes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_output_for_events_and_snapshot() {
        assert_eq!(encode_output(b"hello"), "aGVsbG8=");

        let mut output = TerminalOutput::new();
        assert_eq!(output.bytes(), 0);
        assert_eq!(output.dropped_bytes(), 0);
        output.record(b"hello");
        let snapshot = output.snapshot();
        assert_eq!(snapshot.data, "aGVsbG8=");
        assert_eq!(snapshot.bytes, 5);
        assert_eq!(snapshot.dropped_bytes, 0);
        assert_eq!(snapshot.total_bytes, 5);
    }
}
