use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;

const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XmlImportReport {
    pub imported_sessions: usize,
    pub skipped_sessions: usize,
    pub created_folders: usize,
    pub reused_folders: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct ParsedSession {
    name: String,
    folder_path: Vec<String>,
    fields: BTreeMap<String, String>,
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let Some(semi) = after.find(';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            num if num.starts_with("#x") || num.starts_with("#X") => {
                if let Ok(code) = u32::from_str_radix(&num[2..], 16) {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
            }
            num if num.starts_with('#') => {
                if let Ok(code) = num[1..].parse::<u32>() {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
            }
            _ => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = attrs.find(&needle)? + needle.len();
    let end = attrs[start..].find('"')? + start;
    Some(decode_entities(&attrs[start..end]))
}

fn is_sensitive_field(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("password")
        || lower.contains("passphrase")
        || lower.contains("secret")
        || lower.contains("credential")
        || lower.contains("private key")
        || lower.contains("token")
}

/// Lightweight, safe parser for SecureCRT `<VanDyke><key name="Sessions">` XML
/// exports. Skips `Global`/`Security`, never imports or logs passwords, and
/// preserves nested folder structure.
fn parse_securecrt_sessions(xml: &str) -> Result<Vec<ParsedSession>, AppError> {
    if !xml.contains("<VanDyke") {
        return Err(AppError::Validation(
            "Selected file is not a SecureCRT XML export (missing <VanDyke> root).".to_string(),
        ));
    }

    let mut sessions = Vec::new();
    let mut stack: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut in_sessions = false;
    let mut sessions_depth = 0usize;
    let mut rest = xml;

    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        if rest.starts_with("!--") {
            let Some(end) = rest.find("-->") else { break };
            rest = &rest[end + 3..];
            continue;
        }
        if rest.starts_with('?') || rest.starts_with('!') {
            let Some(gt) = rest.find('>') else { break };
            rest = &rest[gt + 1..];
            continue;
        }
        let Some(gt) = rest.find('>') else {
            return Err(AppError::Validation("Malformed XML tag.".to_string()));
        };
        let raw_tag = &rest[..gt];
        rest = &rest[gt + 1..];

        let trimmed = raw_tag.trim();
        if let Some(stripped) = trimmed.strip_prefix('/') {
            let tag_name = stripped.trim();
            if tag_name == "key" && in_sessions {
                if let Some((name, fields)) = stack.pop() {
                    if stack.len() == sessions_depth {
                        in_sessions = false;
                    } else if fields.contains_key("Is Session") {
                        let folder_path: Vec<String> = stack
                            .iter()
                            .skip(sessions_depth + 1)
                            .map(|(folder, _)| folder.clone())
                            .collect();
                        sessions.push(ParsedSession {
                            name,
                            folder_path,
                            fields,
                        });
                    }
                }
            }
            continue;
        }

        let self_closing = trimmed.ends_with('/');
        let tag_body = trimmed.trim_end_matches('/').trim();
        let (tag_name, attrs) = match tag_body.find(char::is_whitespace) {
            Some(idx) => (&tag_body[..idx], &tag_body[idx..]),
            None => (tag_body, ""),
        };

        if tag_name == "key" {
            let Some(key_name) = extract_attr(attrs, "name") else {
                continue;
            };
            if !in_sessions {
                if key_name == "Sessions" && !self_closing {
                    in_sessions = true;
                    sessions_depth = stack.len();
                    stack.push((key_name, BTreeMap::new()));
                }
                continue;
            }
            if !self_closing {
                stack.push((key_name, BTreeMap::new()));
            }
            continue;
        }

        if !in_sessions {
            continue;
        }

        if matches!(tag_name, "string" | "dword") && !self_closing {
            let field_name = extract_attr(attrs, "name");
            let close_tag = format!("</{tag_name}>");
            let Some(close_pos) = rest.find(&close_tag) else {
                continue;
            };
            let raw_val = &rest[..close_pos];
            rest = &rest[close_pos + close_tag.len()..];
            if let Some(fname) = field_name {
                if is_sensitive_field(&fname) || raw_val.trim_start().starts_with("03:") {
                    continue;
                }
                if let Some((_, fields)) = stack.last_mut() {
                    fields.insert(fname, decode_entities(raw_val).trim().to_string());
                }
            }
        }
    }

    Ok(sessions)
}

#[tauri::command]
pub fn import_sessions_xml(
    state: State<'_, AppState>,
    xml: String,
) -> Result<XmlImportReport, AppError> {
    if xml.len() as u64 > MAX_XML_BYTES {
        return Err(AppError::Validation(
            "XML file exceeds the 64 MB import limit.".to_string(),
        ));
    }
    let parsed = parse_securecrt_sessions(&xml)?;
    if parsed.is_empty() {
        return Err(AppError::Validation(
            "No sessions were found inside the <Sessions> tree of the XML file.".to_string(),
        ));
    }

    state.service.with_db_and_credentials(|conn, _| {
        let tx = conn.transaction()?;
        let mut folder_cache: HashMap<(Option<String>, String), String> = HashMap::new();
        let mut created_folders = 0usize;
        let mut reused_folders = 0usize;
        let mut imported_sessions = 0usize;
        let mut skipped_sessions = 0usize;
        let mut warnings = Vec::new();
        let mut saw_credentials_omitted = false;
        let mut saw_unsupported_protocol = false;

        for session in parsed {
            let protocol_raw = session
                .fields
                .get("Protocol Name")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "telnet".to_string());
            let protocol = match protocol_raw.as_str() {
                "telnet" => "telnet",
                "ssh2" | "ssh" => {
                    saw_unsupported_protocol = true;
                    "ssh2"
                }
                "serial" => {
                    saw_unsupported_protocol = true;
                    "serial"
                }
                _ => {
                    saw_unsupported_protocol = true;
                    "telnet"
                }
            };
            if protocol != "telnet" {
                warnings.push(format!(
                    "Skipped '{}' (protocol '{}' is not yet supported for connections).",
                    session.name, protocol_raw
                ));
                skipped_sessions += 1;
                continue;
            }

            let host = session
                .fields
                .get("Hostname")
                .map(|s| s.trim())
                .unwrap_or("");
            if host.is_empty() || host.len() > 255 || host.chars().any(char::is_whitespace) {
                skipped_sessions += 1;
                continue;
            }

            let port: i64 = session
                .fields
                .get("Port")
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|p| (1..=65535).contains(p))
                .unwrap_or(23);

            let name = session.name.trim();
            if name.is_empty() || name.len() > 120 {
                skipped_sessions += 1;
                continue;
            }

            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM sessions WHERE name = ?1 COLLATE NOCASE",
                    params![name],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_some() {
                skipped_sessions += 1;
                continue;
            }

            let mut parent_id: Option<String> = None;
            for segment in &session.folder_path {
                let seg = segment.trim();
                if seg.is_empty() || seg.len() > 120 {
                    continue;
                }
                let key = (parent_id.clone(), seg.to_ascii_lowercase());
                if let Some(cached) = folder_cache.get(&key) {
                    parent_id = Some(cached.clone());
                    continue;
                }
                let existing_folder: Option<String> = match &parent_id {
                    Some(pid) => tx
                        .query_row(
                            "SELECT id FROM folders WHERE parent_id = ?1 AND name = ?2 COLLATE NOCASE",
                            params![pid, seg],
                            |row| row.get(0),
                        )
                        .optional()?,
                    None => tx
                        .query_row(
                            "SELECT id FROM folders WHERE parent_id IS NULL AND name = ?1 COLLATE NOCASE",
                            params![seg],
                            |row| row.get(0),
                        )
                        .optional()?,
                };
                let folder_id = if let Some(id) = existing_folder {
                    reused_folders += 1;
                    id
                } else {
                    let id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO folders (id, name, parent_id, scope, created_at, updated_at)
                         VALUES (?1, ?2, ?3, 'personal',
                             strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                             strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                        params![id, seg, parent_id],
                    )?;
                    created_folders += 1;
                    id
                };
                folder_cache.insert(key, folder_id.clone());
                parent_id = Some(folder_id);
            }

            let username = session
                .fields
                .get("Username")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && s.len() <= 128);
            let terminal_type = session
                .fields
                .get("Emulation")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && s.len() <= 64)
                .unwrap_or("xterm-256color");

            let session_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO sessions (
                    id, name, host, port, protocol, username, credential_reference,
                    terminal_type, timeout_seconds, folder_id, scope,
                    created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, 'telnet', ?5, NULL, ?6, 30, ?7, 'personal',
                     strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                     strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                params![session_id, name, host, port, username, terminal_type, parent_id],
            )?;
            imported_sessions += 1;
            saw_credentials_omitted = true;
        }

        tx.commit()?;
        if saw_credentials_omitted {
            warnings.push(
                "SecureCRT encrypted/saved passwords are never imported; enter passwords in Kordexa to store them in your OS keyring."
                    .to_string(),
            );
        }
        if saw_unsupported_protocol {
            warnings.push(
                "Non-Telnet sessions were skipped and never silently converted to Telnet."
                    .to_string(),
            );
        }
        Ok(XmlImportReport {
            imported_sessions,
            skipped_sessions,
            created_folders,
            reused_folders,
            warnings,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_securecrt_sessions_and_omits_passwords() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<VanDyke version="9.0">
  <key name="Global"><string name="Password">secret</string></key>
  <key name="Sessions">
    <key name="OLTs &amp; Core">
      <key name="Core-OLT-1">
        <dword name="Is Session">1</dword>
        <string name="Hostname">10.10.10.1</string>
        <string name="Protocol Name">Telnet</string>
        <dword name="Port">23</dword>
        <string name="Username">noc</string>
        <string name="Password V2">03:encrypted</string>
      </key>
    </key>
  </key>
</VanDyke>"#;
        let sessions = parse_securecrt_sessions(xml).expect("parse xml");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].name, "Core-OLT-1");
        assert_eq!(sessions[0].folder_path, vec!["OLTs & Core"]);
        assert_eq!(
            sessions[0].fields.get("Hostname").map(String::as_str),
            Some("10.10.10.1")
        );
        assert!(!sessions[0].fields.contains_key("Password V2"));
    }
}
