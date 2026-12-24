use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;

use super::buffer::{BoundedOutputBuffer, DEFAULT_OUTPUT_BUFFER_BYTES};

/// Maximum raw bytes coalesced into one output IPC event before flushing.
pub const OUTPUT_BATCH_MAX_BYTES: usize = 8 * 1024;
/// Maximum delay before a partial output batch is flushed to the renderer.
pub const OUTPUT_BATCH_INTERVAL_MS: u64 = 20;
/// Upper bound on a single native captured-output search query.
pub const MAX_SEARCH_QUERY_CHARS: usize = 256;
/// Default and maximum number of matches returned by captured-output search.
#[allow(dead_code)]
pub const DEFAULT_SEARCH_RESULTS: usize = 50;
pub const MAX_SEARCH_RESULTS: usize = 200;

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

/// One match in the bounded native output history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSearchMatch {
    /// Byte offset into the retained history.
    pub offset: usize,
    /// Zero-based line number.
    pub line: usize,
    /// Zero-based byte column within the line.
    pub column: usize,
    /// Truncated surrounding line content for display.
    pub preview: String,
}

/// Search result over the bounded native output buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSearchResult {
    pub query: String,
    pub total_matches: usize,
    pub returned_matches: usize,
    pub truncated: bool,
    pub scanned_bytes: usize,
    pub dropped_bytes: u64,
    pub matches: Vec<TerminalSearchMatch>,
}

fn byte_matches(haystack: &[u8], needle: &[u8], case_sensitive: bool) -> bool {
    if case_sensitive {
        haystack == needle
    } else {
        haystack.eq_ignore_ascii_case(needle)
    }
}

fn line_preview(bytes: &[u8], match_start: usize, match_len: usize) -> String {
    let line_start = bytes[..match_start]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |index| index + 1);
    let line_end = bytes[match_start..]
        .iter()
        .position(|&byte| byte == b'\n' || byte == b'\r')
        .map_or(bytes.len(), |index| match_start + index);
    let line = String::from_utf8_lossy(&bytes[line_start..line_end]).replace('\t', " ");
    let column_in_line = match_start.saturating_sub(line_start);
    // Keep a window around the match for very long lines.
    const PREVIEW_RADIUS: usize = 80;
    let safe_column = line
        .get(..column_in_line.min(line.len()))
        .map(|prefix| prefix.chars().count())
        .unwrap_or(0);
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= PREVIEW_RADIUS * 2 + match_len {
        return line;
    }
    let start = safe_column.saturating_sub(PREVIEW_RADIUS);
    let end = (safe_column + match_len + PREVIEW_RADIUS).min(chars.len());
    let mut preview = String::new();
    if start > 0 {
        preview.push('…');
    }
    preview.extend(&chars[start..end]);
    if end < chars.len() {
        preview.push('…');
    }
    preview
}

/// Searches retained terminal output without decoding ANSI or modifying bytes.
/// Matching is byte-oriented and ASCII case-insensitive when requested, so
/// returned offsets always refer to the unmodified captured stream.
pub fn search_bytes(
    bytes: &[u8],
    query: &str,
    case_sensitive: bool,
    max_results: usize,
) -> (usize, Vec<TerminalSearchMatch>) {
    let needle = query.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return (0, Vec::new());
    }
    let max_results = max_results.clamp(1, MAX_SEARCH_RESULTS);
    let mut line_starts = vec![0usize];
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            line_starts.push(index + 1);
        }
    }
    let mut matches = Vec::new();
    let mut total = 0usize;
    let mut index = 0usize;
    let scan_limit = bytes.len() - needle.len() + 1;
    while index < scan_limit {
        if byte_matches(&bytes[index..index + needle.len()], needle, case_sensitive) {
            total += 1;
            if matches.len() < max_results {
                let line = line_starts
                    .partition_point(|&start| start <= index)
                    .saturating_sub(1);
                let line_start = line_starts[line];
                matches.push(TerminalSearchMatch {
                    offset: index,
                    line,
                    column: index - line_start,
                    preview: line_preview(bytes, index, needle.len()),
                });
            }
            index += needle.len();
        } else {
            index += 1;
        }
    }
    (total, matches)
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

    pub fn search(
        &self,
        query: &str,
        case_sensitive: bool,
        max_results: usize,
    ) -> TerminalSearchResult {
        let raw = self.buffer.snapshot();
        let (total_matches, matches) = search_bytes(&raw, query, case_sensitive, max_results);
        TerminalSearchResult {
            query: query.to_string(),
            total_matches,
            returned_matches: matches.len(),
            truncated: total_matches > matches.len(),
            scanned_bytes: raw.len(),
            dropped_bytes: self.buffer.dropped_bytes(),
            matches,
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

    #[test]
    fn searches_retained_output_with_line_and_column_metadata() {
        let mut output = TerminalOutput::new();
        output.record(b"Interface Gi0/1 is UP\r\nInterface Gi0/2 is DOWN\r\n");
        let result = output.search("interface", false, 10);
        assert_eq!(result.total_matches, 2);
        assert_eq!(result.returned_matches, 2);
        assert!(!result.truncated);
        assert_eq!(result.matches[0].line, 0);
        assert_eq!(result.matches[0].column, 0);
        assert_eq!(result.matches[1].line, 1);
        assert_eq!(result.matches[1].column, 0);
        assert!(result.matches[1].preview.contains("Gi0/2 is DOWN"));

        let case_sensitive = output.search("Interface", true, 1);
        assert_eq!(case_sensitive.total_matches, 2);
        assert_eq!(case_sensitive.returned_matches, 1);
        assert!(case_sensitive.truncated);

        let missing = output.search("GigabitEthernet", false, 10);
        assert_eq!(missing.total_matches, 0);
        assert!(missing.matches.is_empty());
        assert_eq!(output.search("", false, 10).total_matches, 0);
    }

    #[test]
    fn search_offsets_handle_multiple_matches_on_one_line_and_bounded_history() {
        let mut output = TerminalOutput::new();
        output.record(b"up down up\nup again");
        let result = output.search("up", true, 10);
        assert_eq!(result.total_matches, 3);
        assert_eq!(
            result
                .matches
                .iter()
                .map(|item| (item.offset, item.line, item.column))
                .collect::<Vec<_>>(),
            vec![(0, 0, 0), (8, 0, 8), (11, 1, 0)]
        );
    }
}
