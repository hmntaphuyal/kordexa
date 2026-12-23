use std::collections::VecDeque;

/// Default native retained output per terminal session (1 MiB).
pub const DEFAULT_OUTPUT_BUFFER_BYTES: usize = 1024 * 1024;

/// Fixed-capacity byte buffer retaining the most recent terminal output.
///
/// Output continues to flow to the renderer even when the retention limit is
/// reached; only the native search/readback history is truncated oldest-first.
#[derive(Debug, Clone)]
pub struct BoundedOutputBuffer {
    capacity: usize,
    bytes: VecDeque<u8>,
    dropped_bytes: u64,
    total_bytes: u64,
}

impl BoundedOutputBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            bytes: VecDeque::new(),
            dropped_bytes: 0,
            total_bytes: 0,
        }
    }

    pub fn push(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.total_bytes = self.total_bytes.saturating_add(data.len() as u64);

        if data.len() >= self.capacity {
            let keep_from = data.len() - self.capacity;
            let dropped_from_existing = self.bytes.len();
            let dropped_from_incoming = keep_from;
            self.dropped_bytes = self
                .dropped_bytes
                .saturating_add((dropped_from_existing + dropped_from_incoming) as u64);
            self.bytes.clear();
            self.bytes.extend(&data[keep_from..]);
            return;
        }

        let allowed_existing = self.capacity - data.len();
        if self.bytes.len() > allowed_existing {
            let overflow = self.bytes.len() - allowed_existing;
            self.bytes.drain(..overflow);
            self.dropped_bytes = self.dropped_bytes.saturating_add(overflow as u64);
        }
        self.bytes.extend(data);
    }

    pub fn snapshot(&self) -> Vec<u8> {
        self.bytes.iter().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn dropped_bytes(&self) -> u64 {
        self.dropped_bytes
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_tail_when_over_capacity() {
        let mut buffer = BoundedOutputBuffer::new(8);
        assert!(buffer.is_empty());
        buffer.push(b"abc");
        assert_eq!(buffer.snapshot(), b"abc");
        assert_eq!(buffer.len(), 3);
        assert_eq!(buffer.dropped_bytes(), 0);
        assert_eq!(buffer.total_bytes(), 3);

        buffer.push(b"defgh");
        assert_eq!(buffer.snapshot(), b"abcdefgh");
        assert_eq!(buffer.len(), 8);
        assert_eq!(buffer.dropped_bytes(), 0);
        assert_eq!(buffer.total_bytes(), 8);

        buffer.push(b"0123456789");
        assert_eq!(buffer.snapshot(), b"23456789");
        assert_eq!(buffer.dropped_bytes(), 10);
        assert_eq!(buffer.total_bytes(), 18);
    }

    #[test]
    fn ignores_empty_chunks_and_handles_zero_capacity_limit() {
        let mut buffer = BoundedOutputBuffer::new(0);
        buffer.push(b"");
        assert!(buffer.is_empty());
        assert_eq!(buffer.total_bytes(), 0);

        buffer.push(b"xy");
        assert_eq!(buffer.snapshot(), b"y");
        assert_eq!(buffer.dropped_bytes(), 1);
        assert_eq!(buffer.total_bytes(), 2);
    }
}
