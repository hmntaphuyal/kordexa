//! SecureCRT-compatible Send String parser for OLT/CLI TACACS buttons.
//!
//! Supported escapes:
//! - `\r` — carriage return (CR)
//! - `\n` — newline / Enter (sent as CR LF for NVT Telnet)
//! - `\t` — tab
//! - `\b` — backspace (0x08)
//! - `\e` — escape (0x1b)
//! - `\p` — pause for 1 second
//! - `\\` — literal backslash
//! - `\v` — paste clipboard text into the active session

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendStringStep {
    Text(String),
    PauseOneSecond,
}

pub fn parse_send_string(raw: &str, clipboard: Option<&str>) -> Vec<SendStringStep> {
    let mut steps = Vec::new();
    let mut current = String::new();
    let mut chars = raw.chars().peekable();

    let flush = |steps: &mut Vec<SendStringStep>, current: &mut String| {
        if !current.is_empty() {
            steps.push(SendStringStep::Text(std::mem::take(current)));
        }
    };

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.peek().copied() {
                Some('r') => {
                    chars.next();
                    current.push('\r');
                }
                Some('n') => {
                    chars.next();
                    current.push('\n');
                }
                Some('t') => {
                    chars.next();
                    current.push('\t');
                }
                Some('b') => {
                    chars.next();
                    current.push('\x08');
                }
                Some('e') => {
                    chars.next();
                    current.push('\x1b');
                }
                Some('\\') => {
                    chars.next();
                    current.push('\\');
                }
                Some('p') => {
                    chars.next();
                    flush(&mut steps, &mut current);
                    steps.push(SendStringStep::PauseOneSecond);
                }
                Some('v') => {
                    chars.next();
                    if let Some(clip) = clipboard {
                        current.push_str(clip);
                    }
                }
                _ => {
                    current.push('\\');
                }
            }
        } else {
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
        let steps = parse_send_string(r"enable\nP@ssword\n", None);
        assert_eq!(
            steps,
            vec![SendStringStep::Text("enable\nP@ssword\n".to_string())]
        );

        let with_pause =
            parse_send_string(r"kordexabyhp\n\pkordexaP@aasowrd\v\\x\t\b\e", Some("CLIP"));
        assert_eq!(
            with_pause,
            vec![
                SendStringStep::Text("kordexabyhp\n".to_string()),
                SendStringStep::PauseOneSecond,
                SendStringStep::Text("kordexaP@aasowrdCLIP\\x\t\x08\x1b".to_string()),
            ]
        );
    }
}
