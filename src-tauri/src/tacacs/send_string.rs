//! Kordexa Send String parser for OLT/CLI TACACS buttons.
//!
//! Supported escapes:
//! - `\r` — carriage return (CR), sent as a separate Enter step
//! - `\n` — newline / Enter (sent as a separate Enter step / CR LF for NVT Telnet)
//! - `\t` — tab
//! - `\b` — backspace (0x08)
//! - `\e` — escape (0x1b)
//! - `\p` — pause for 1 second
//! - `\\` — literal backslash
//! - `\v` — paste clipboard text into the active session
//!
//! Escapes that were double-escaped by an imported button-bar file (for
//! example `\\n` instead of `\n`) are also accepted so imports from
//! double-escaped sources play back as the intended key sequences.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendStringStep {
    Text(String),
    Enter,
    PauseOneSecond,
}

fn is_escape_code(ch: char) -> bool {
    matches!(ch, 'r' | 'n' | 't' | 'b' | 'e' | 'p' | 'v')
}

/// Collapses one redundant escaping layer before a known Send String escape.
///
/// Imported button-bar files sometimes encode newlines as `\\n` rather than
/// `\n`. Normalizing at import keeps the Edit TACACS dialog canonical while
/// the parser also accepts previously stored double-escaped values.
pub fn normalize_double_escaped(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut normalized = String::with_capacity(raw.len());
    let mut index = 0;

    while index < chars.len() {
        if chars[index] == '\\'
            && chars.get(index + 1) == Some(&'\\')
            && chars.get(index + 2).copied().is_some_and(is_escape_code)
        {
            normalized.push('\\');
            normalized.push(chars[index + 2]);
            index += 3;
        } else {
            normalized.push(chars[index]);
            index += 1;
        }
    }

    normalized
}

pub fn parse_send_string(raw: &str, clipboard: Option<&str>) -> Vec<SendStringStep> {
    let mut steps = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut index = 0;
    let mut saw_cr = false;

    let flush = |steps: &mut Vec<SendStringStep>, current: &mut String| {
        if !current.is_empty() {
            steps.push(SendStringStep::Text(std::mem::take(current)));
        }
    };

    while index < chars.len() {
        let ch = chars[index];
        if ch == '\\' {
            let mut escape_index = index + 1;

            if chars.get(index + 1) == Some(&'\\')
                && chars.get(index + 2).copied().is_some_and(is_escape_code)
            {
                escape_index = index + 2;
            }

            match chars.get(escape_index).copied() {
                Some('r') => {
                    index = escape_index + 1;
                    flush(&mut steps, &mut current);
                    steps.push(SendStringStep::Enter);
                    saw_cr = true;
                }
                Some('n') => {
                    index = escape_index + 1;
                    if saw_cr {
                        saw_cr = false;
                    } else {
                        flush(&mut steps, &mut current);
                        steps.push(SendStringStep::Enter);
                    }
                }
                Some('t') => {
                    index = escape_index + 1;
                    saw_cr = false;
                    current.push('\t');
                }
                Some('b') => {
                    index = escape_index + 1;
                    saw_cr = false;
                    current.push('\x08');
                }
                Some('e') => {
                    index = escape_index + 1;
                    saw_cr = false;
                    current.push('\x1b');
                }
                Some('p') => {
                    index = escape_index + 1;
                    saw_cr = false;
                    flush(&mut steps, &mut current);
                    steps.push(SendStringStep::PauseOneSecond);
                }
                Some('v') => {
                    index = escape_index + 1;
                    saw_cr = false;
                    if let Some(clip) = clipboard {
                        current.push_str(clip);
                    }
                }
                Some('\\') if escape_index == index + 1 => {
                    index += 2;
                    saw_cr = false;
                    current.push('\\');
                }
                _ => {
                    index += 1;
                    saw_cr = false;
                    current.push('\\');
                }
            }
        } else if ch == '\r' || ch == '\n' {
            index += 1;
            if ch == '\n' && saw_cr {
                saw_cr = false;
            } else {
                flush(&mut steps, &mut current);
                steps.push(SendStringStep::Enter);
                saw_cr = ch == '\r';
            }
        } else {
            index += 1;
            saw_cr = false;
            current.push(ch);
        }
    }
    flush(&mut steps, &mut current);
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_olt_send_string_escapes_and_pauses() {
        let steps = parse_send_string(r"enable\n<secret>\n", None);
        assert_eq!(
            steps,
            vec![
                SendStringStep::Text("enable".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("<secret>".to_string()),
                SendStringStep::Enter,
            ]
        );

        let with_pause = parse_send_string(r"user\n\ppassword\v\\x\t\b\e", Some("CLIP"));
        assert_eq!(
            with_pause,
            vec![
                SendStringStep::Text("user".to_string()),
                SendStringStep::Enter,
                SendStringStep::PauseOneSecond,
                SendStringStep::Text("passwordCLIP\\x\t\x08\x1b".to_string()),
            ]
        );
    }

    #[test]
    fn splits_newlines_and_coalesces_crlf_into_separate_enter_steps() {
        assert_eq!(
            parse_send_string(r"admin\nadmin", None),
            vec![
                SendStringStep::Text("admin".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("admin".to_string()),
            ]
        );
        assert_eq!(
            parse_send_string(r"admin\r\nadmin", None),
            vec![
                SendStringStep::Text("admin".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("admin".to_string()),
            ]
        );
        assert_eq!(
            parse_send_string("admin\nadmin", None),
            vec![
                SendStringStep::Text("admin".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("admin".to_string()),
            ]
        );
        assert_eq!(
            parse_send_string(r"\n\n", None),
            vec![SendStringStep::Enter, SendStringStep::Enter]
        );
    }

    #[test]
    fn accepts_double_escaped_newlines_from_imports() {
        assert_eq!(
            normalize_double_escaped(r"enable\\nwsn@#$0lt$#@\\n"),
            r"enable\nwsn@#$0lt$#@\n"
        );
        assert_eq!(
            parse_send_string(r"enable\\nwsn@#$0lt$#@\\n", None),
            vec![
                SendStringStep::Text("enable".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("wsn@#$0lt$#@".to_string()),
                SendStringStep::Enter,
            ]
        );
        assert_eq!(
            parse_send_string(r"admin\\r\\nadmin", None),
            vec![
                SendStringStep::Text("admin".to_string()),
                SendStringStep::Enter,
                SendStringStep::Text("admin".to_string()),
            ]
        );
        assert_eq!(
            parse_send_string(r"path\\\\n", None),
            vec![
                SendStringStep::Text("path\\".to_string()),
                SendStringStep::Enter,
            ]
        );
        assert_eq!(
            normalize_double_escaped(r"user\\n\\ppass\\t\\v"),
            r"user\n\ppass\t\v"
        );
        assert_eq!(
            parse_send_string(r"user\\n\\ppass\\t\\v", Some("CLIP")),
            vec![
                SendStringStep::Text("user".to_string()),
                SendStringStep::Enter,
                SendStringStep::PauseOneSecond,
                SendStringStep::Text("pass\tCLIP".to_string()),
            ]
        );
    }
}
