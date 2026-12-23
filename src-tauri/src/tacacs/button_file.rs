//! Import parser and transactional importer for TACACS button-bar text
//! files.
//!
//! Supported format:
//! ```text
//! Z:"Default"=00000014
//!  SEND,enable\n<password>\n,My Button,,,0,1,
//! Z:"Login Detail"=00000001
//!  SEND,user\nsecret\n,Login,,,0,2,
//! ```
//!
//! Only non-secret metadata (label, button bar, color) is ever returned in a
//! preview. Send strings are stored exclusively in the OS keyring through the
//! credential store and are never written to SQLite or logs.

use std::collections::HashSet;

use rusqlite::{params, Connection};
use serde::Serialize;
use uuid::Uuid;

use crate::credentials::CredentialStore;
use crate::error::AppError;
use crate::tacacs::send_string::normalize_double_escaped;
use crate::tacacs::{list_tacacs_credentials, validate_label, validate_password};
use crate::validation::MAX_NAME_CHARS;

pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMPORT_ENTRIES: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTacacsEntry {
    pub name: String,
    pub secret: String,
    pub button_bar: String,
    pub icon_color: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTacacsFile {
    pub entries: Vec<ParsedTacacsEntry>,
    pub warnings: Vec<String>,
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacacsImportPreviewEntry {
    pub name: String,
    pub button_bar: String,
    pub icon_color: String,
    pub has_secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacacsImportPreview {
    pub entries: Vec<TacacsImportPreviewEntry>,
    pub warnings: Vec<String>,
    pub skipped: usize,
}

impl TacacsImportPreview {
    pub fn from_parsed(parsed: &ParsedTacacsFile) -> Self {
        Self {
            entries: parsed
                .entries
                .iter()
                .map(|entry| TacacsImportPreviewEntry {
                    name: entry.name.clone(),
                    button_bar: entry.button_bar.clone(),
                    icon_color: entry.icon_color.clone(),
                    has_secret: !entry.secret.is_empty(),
                })
                .collect(),
            warnings: parsed.warnings.clone(),
            skipped: parsed.skipped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacacsImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

fn sanitize_button_bar(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .trim_matches('"')
        .chars()
        .filter(|ch| !ch.is_control())
        .take(64)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Default".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_section_header(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed
        .get(..2)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Z:"))
    {
        let rest = &trimmed[2..];
        let name_part = rest.split('=').next().unwrap_or(rest).trim();
        let name = name_part.trim_matches('"').trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        let name = trimmed[1..trimmed.len() - 1].trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

fn parse_csv_fields(input: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '"' {
            if in_quotes {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else if current.trim().is_empty() {
                current.clear();
                in_quotes = true;
            } else {
                current.push('"');
            }
            continue;
        }
        if ch == ',' && !in_quotes {
            fields.push(std::mem::take(&mut current));
            continue;
        }
        current.push(ch);
    }

    if in_quotes {
        return Err("unterminated quoted field".to_string());
    }
    fields.push(current);
    Ok(fields)
}

fn parse_icon_color(raw: &str) -> &'static str {
    let trimmed = raw.trim();
    if let Ok(index) = trimmed.parse::<u32>() {
        return match index {
            0 => "green",
            1 => "blue",
            2 => "red",
            3 => "yellow",
            4 => "magenta",
            5 => "cyan",
            6 => "gray",
            7 => "black",
            _ => "green",
        };
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "green" => "green",
        "blue" => "blue",
        "red" => "red",
        "yellow" => "yellow",
        "magenta" | "pink" => "magenta",
        "cyan" => "cyan",
        "gray" | "grey" => "gray",
        "black" => "black",
        _ => "green",
    }
}

fn derive_label(secret: &str, index: usize) -> String {
    let first = secret.split("\\n").next().unwrap_or("").trim();
    let cleaned: String = first
        .chars()
        .filter(|ch| !ch.is_control())
        .take(60)
        .collect();
    if cleaned.trim().is_empty() {
        format!("Imported button {index}")
    } else {
        cleaned.trim().to_string()
    }
}

/// Parses a TACACS/button-bar text file into validated entries.
///
/// Invalid or duplicate lines are skipped and reported as non-secret warnings.
/// An error is returned only when the file is too large, has no usable entries,
/// or exceeds the entry limit.
pub fn parse_tacacs_button_file(
    content: &str,
    default_button_bar: Option<&str>,
) -> Result<ParsedTacacsFile, AppError> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(AppError::Validation(
            "The TACACS file is larger than the 5 MB import limit.".to_string(),
        ));
    }

    let normalized = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut current_bar = sanitize_button_bar(default_button_bar.unwrap_or("Default"));
    let mut entries: Vec<ParsedTacacsEntry> = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped = 0usize;
    let mut seen_names: HashSet<String> = HashSet::new();

    for (index, raw_line) in normalized.lines().enumerate() {
        let line_no = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(section) = parse_section_header(line) {
            current_bar = sanitize_button_bar(&section);
            continue;
        }

        if line.len() >= 5 && line.as_bytes()[..5].eq_ignore_ascii_case(b"SEND,") {
            let fields = match parse_csv_fields(&line[5..]) {
                Ok(fields) => fields,
                Err(message) => {
                    warnings.push(format!("Line {line_no}: {message}; entry skipped."));
                    skipped += 1;
                    continue;
                }
            };

            let secret = fields
                .first()
                .map(|value| normalize_double_escaped(value))
                .unwrap_or_default();
            if secret.is_empty() {
                warnings.push(format!("Line {line_no}: empty send string; entry skipped."));
                skipped += 1;
                continue;
            }
            if let Err(error) = validate_password(&secret) {
                warnings.push(format!("Line {line_no}: {error}"));
                skipped += 1;
                continue;
            }

            let raw_label = fields.get(1).map(String::as_str).unwrap_or("");
            let candidate = if raw_label.trim().is_empty() {
                derive_label(&secret, entries.len() + 1)
            } else {
                raw_label.trim().to_string()
            };
            let name = match validate_label("Label", &candidate, MAX_NAME_CHARS) {
                Ok(name) => name,
                Err(error) => {
                    warnings.push(format!("Line {line_no}: {error}"));
                    skipped += 1;
                    continue;
                }
            };

            let key = name.to_lowercase();
            if !seen_names.insert(key) {
                warnings.push(format!(
                    "Line {line_no}: duplicate label “{name}”; entry skipped."
                ));
                skipped += 1;
                continue;
            }

            if entries.len() >= MAX_IMPORT_ENTRIES {
                return Err(AppError::Validation(format!(
                    "A TACACS import may contain at most {MAX_IMPORT_ENTRIES} entries."
                )));
            }

            let icon_color = fields
                .get(5)
                .map(|value| parse_icon_color(value))
                .unwrap_or("green");

            entries.push(ParsedTacacsEntry {
                name,
                secret,
                button_bar: sanitize_button_bar(&current_bar),
                icon_color: icon_color.to_string(),
            });
            continue;
        }

        warnings.push(format!(
            "Line {line_no}: ignored unsupported line (expected SEND entry)."
        ));
    }

    if entries.is_empty() {
        return Err(AppError::Validation(
            "No valid SEND entries were found in the TACACS file.".to_string(),
        ));
    }

    Ok(ParsedTacacsFile {
        entries,
        warnings,
        skipped,
    })
}

struct PreparedEntry<'a> {
    id: String,
    reference: String,
    entry: &'a ParsedTacacsEntry,
    sort_order: i64,
}

/// Imports parsed entries transactionally. All OS-keyring secrets are prepared
/// first; if any secret write or database insert fails, created secrets are
/// removed and the SQLite transaction is rolled back.
pub fn import_tacacs_credentials(
    connection: &mut Connection,
    credentials: &dyn CredentialStore,
    parsed: &ParsedTacacsFile,
) -> Result<TacacsImportResult, AppError> {
    let mut warnings = parsed.warnings.clone();
    let mut skipped = parsed.skipped;
    let existing_names: HashSet<String> = list_tacacs_credentials(connection)?
        .into_iter()
        .map(|entry| entry.name.to_lowercase())
        .collect();
    let max_sort_order: i64 = connection.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) FROM tacacs_credentials",
        [],
        |row| row.get(0),
    )?;
    let mut next_sort_order = max_sort_order.saturating_add(1);
    let mut selected: Vec<(&ParsedTacacsEntry, i64)> = Vec::new();

    for entry in &parsed.entries {
        if existing_names.contains(&entry.name.to_lowercase()) {
            warnings.push(format!(
                "Skipped “{}”: a TACACS button with that label already exists.",
                entry.name
            ));
            skipped += 1;
            continue;
        }
        selected.push((entry, next_sort_order));
        next_sort_order = next_sort_order.saturating_add(1);
    }

    let mut prepared: Vec<PreparedEntry<'_>> = Vec::new();
    for (entry, sort_order) in selected {
        let id = Uuid::new_v4().to_string();
        let reference = format!("tacacs:{id}:{}", Uuid::new_v4());
        if let Err(error) = credentials.set_secret(&reference, &entry.secret) {
            for created in &prepared {
                let _ = credentials.delete_secret(&created.reference);
            }
            return Err(error);
        }
        prepared.push(PreparedEntry {
            id,
            reference,
            entry,
            sort_order,
        });
    }

    let insert_result = (|| -> Result<(), AppError> {
        let transaction = connection.transaction()?;
        for item in &prepared {
            transaction.execute(
                "INSERT INTO tacacs_credentials (
                    id, name, username, credential_reference, sync_enabled,
                    description, scope, sync_group_id,
                    function_type, icon_color, button_bar, disable_tooltip, sort_order,
                    created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, 1,
                    NULL, 'personal', NULL,
                    'send_string', ?5, ?6, 0, ?7,
                    strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                    strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                )",
                params![
                    item.id,
                    item.entry.name,
                    "send-string",
                    item.reference,
                    item.entry.icon_color,
                    item.entry.button_bar,
                    item.sort_order,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    })();

    if let Err(error) = insert_result {
        for created in &prepared {
            let _ = credentials.delete_secret(&created.reference);
        }
        return Err(error);
    }

    Ok(TacacsImportResult {
        imported: prepared.len(),
        skipped,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Z:\"Default\"=00000003\n SEND,fixture-user\\nfixture-pass\\n,OWNER,,,0,0,\n SEND,\"user,with,comma\\nsecret\\n\",\"Support, NOC\",,,0,1,\n SEND,enable\\nfixture-secret\\n,eB,,,0,4,\nZ:\"Login Detail\"=00000001\n SEND,admin\\nfixture-login\\n,Login-b1,,,0,2,\n";

    #[test]
    fn parses_sections_quoted_fields_and_colors() {
        let parsed = parse_tacacs_button_file(SAMPLE, None).expect("sample should parse");
        assert_eq!(parsed.entries.len(), 4);
        assert_eq!(parsed.skipped, 0);
        assert!(parsed.warnings.is_empty());

        let first = &parsed.entries[0];
        assert_eq!(first.name, "OWNER");
        assert_eq!(first.secret, r"fixture-user\nfixture-pass\n");
        assert_eq!(first.button_bar, "Default");
        assert_eq!(first.icon_color, "green");

        let quoted = &parsed.entries[1];
        assert_eq!(quoted.name, "Support, NOC");
        assert_eq!(quoted.secret, r"user,with,comma\nsecret\n");
        assert_eq!(quoted.icon_color, "blue");

        let paused = &parsed.entries[2];
        assert_eq!(paused.icon_color, "magenta");

        let login = &parsed.entries[3];
        assert_eq!(login.button_bar, "Login Detail");
        assert_eq!(login.icon_color, "red");
    }

    #[test]
    fn parses_section_headers_without_assignment_values() {
        let content = concat!(
            "Z:\"Default\"=00000014\n",
            " SEND,one\\npass\\n,A,,,0,0,\n",
            "Z:\"Login Detail\"\n",
            " SEND,two\\npass\\n,B,,,0,1,\n",
            "Z:\"Other\"\n",
            " SEND,three\\npass\\n,C,,,0,2,\n",
        );
        let parsed = parse_tacacs_button_file(content, None).expect("content should parse");
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].button_bar, "Default");
        assert_eq!(parsed.entries[1].button_bar, "Login Detail");
        assert_eq!(parsed.entries[2].button_bar, "Other");
    }

    #[test]
    fn strips_bom_and_handles_crlf_and_duplicates() {
        let content = "\u{feff}Z:\"Default\"=2\r\nSEND,enable\\npass\\n,First,,,0,0,\r\nSEND,enable\\npass\\n,first,,,0,0,\r\nunsupported line\r\n";
        let parsed = parse_tacacs_button_file(content, None).expect("content should parse");
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.skipped, 1);
        assert_eq!(parsed.warnings.len(), 2);
        assert!(parsed.warnings.iter().any(|w| w.contains("duplicate")));
        assert!(parsed.warnings.iter().any(|w| w.contains("unsupported")));
        assert!(!parsed.warnings.join(" ").contains("pass"));
    }

    #[test]
    fn preview_never_exposes_send_strings() {
        let parsed = parse_tacacs_button_file(SAMPLE, None).expect("sample should parse");
        let preview = TacacsImportPreview::from_parsed(&parsed);
        let serialized = serde_json::to_string(&preview).expect("preview should serialize");
        assert!(!serialized.contains("fixture-pass"));
        assert!(!serialized.contains("fixture-secret"));
        assert_eq!(preview.entries.len(), 4);
        assert!(preview.entries.iter().all(|entry| entry.has_secret));
    }

    #[test]
    fn normalizes_double_escaped_import_send_strings() {
        let content = concat!(
            "Z:\"Default\"=1\n",
            " SEND,enable\\\\nwsn@#$0lt$#@\\\\n,Double,,,0,0,\n",
        );
        let parsed = parse_tacacs_button_file(content, None).expect("content should parse");
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].name, "Double");
        assert_eq!(parsed.entries[0].secret, r"enable\nwsn@#$0lt$#@\n");
        assert_eq!(
            crate::tacacs::send_string::parse_send_string(&parsed.entries[0].secret, None),
            vec![
                crate::tacacs::send_string::SendStringStep::Text("enable".to_string()),
                crate::tacacs::send_string::SendStringStep::Enter,
                crate::tacacs::send_string::SendStringStep::Text("wsn@#$0lt$#@".to_string()),
                crate::tacacs::send_string::SendStringStep::Enter,
            ]
        );
    }

    #[test]
    fn rejects_files_without_usable_send_entries() {
        let error = parse_tacacs_button_file("Z:\"Default\"=0\nnot a send entry\n", None)
            .expect_err("file should be rejected");
        assert!(matches!(error, AppError::Validation(_)));
    }
}
