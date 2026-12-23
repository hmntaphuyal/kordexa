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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendStringStep {
    Text(String),
    Enter,
    PauseOneSecond,
}

pub fn parse_send_string(raw: &str, clipboard: Option<&str>) -> Vec<SendStringStep> {
    let mut steps = Vec::new();
    let mut current = String::new();
    let mut chars = raw.chars().peekable();
    let mut saw_cr = false;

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
                    flush(&mut steps, &mut current);
                    steps.push(SendStringStep::Enter);
                    saw_cr = true;
                }
                Some('n') => {
                    chars.next();
                    if saw_cr {
                        saw_cr = false;
                    } else {
                        flush(&mut steps, &mut current);
                        steps.push(SendStringStep::Enter);
                    }
                }
                Some('t') => {
                    chars.next();
                    saw_cr = false;
                    current.push('\t');
                }
                Some('b') => {
                    chars.next();
                    saw_cr = false;
                    current.push('\x08');
                }
                Some('e') => {
                    chars.next();
                    saw_cr = false;
                    current.push('\x1b');
                }
                Some('\\') => {
                    chars.next();
                    saw_cr = false;
                    current.push('\\');
                }
                Some('p') => {
                    chars.next();
                    saw_cr = false;
                    flush(&mut steps, &mut current);
                    steps.push(SendStringStep::PauseOneSecond);
                }
                Some('v') => {
                    chars.next();
                    saw_cr = false;
                    if let Some(clip) = clipboard {
                        current.push_str(clip);
                    }
                }
                _ => {
                    saw_cr = false;
                    current.push('\\');
                }
            }
        } else if ch == '\r' || ch == '\n' {
            if ch == '\n' && saw_cr {
                saw_cr = false;
            } else {
                flush(&mut steps, &mut current);
                steps.push(SendStringStep::Enter);
                saw_cr = ch == '\r';
            }
        } else {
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
}
