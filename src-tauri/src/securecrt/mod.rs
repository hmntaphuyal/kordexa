pub mod parser;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::error::AppError;
use crate::validation::DEFAULT_TIMEOUT_SECONDS;

use parser::{parse_securecrt_xml, ParsedExport, ParsedField, ParsedSession};

const SOURCE_NAME: &str = "securecrt";
const MAPPED_FIELDS: &[&str] = &[
    "Is Session",
    "Hostname",
    "Port",
    "Protocol Name",
    "Username",
    "Emulation",
    "Output Transformer Name",
    "Enable Xterm-256color",
    "Terminal Type",
    "Use Terminal Type",
    "Description",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub total_sessions: usize,
    pub importable_sessions: usize,
    pub invalid_sessions: usize,
    pub supported_sessions: usize,
    pub unsupported_sessions: usize,
    pub folder_count: usize,
    pub new_folder_count: usize,
    pub existing_folder_count: usize,
    pub conflict_count: usize,
    pub unsupported_property_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSessionPreview {
    pub name: String,
    pub folder_path: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub supported: bool,
    pub status: String,
    pub message: Option<String>,
    pub conflict_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportConflict {
    pub id: String,
    pub name: String,
    pub imported_count: usize,
    pub existing_in_database: bool,
    pub folders: Vec<String>,
    pub default_action: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedProperty {
    pub name: String,
    pub category: String,
    pub sessions_present: usize,
    pub sessions_with_value: usize,
    pub handling: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureSummary {
    pub id: String,
    pub label: String,
    pub count: usize,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub source_version: String,
    pub summary: ImportSummary,
    pub sessions: Vec<ImportSessionPreview>,
    pub conflicts: Vec<ImportConflict>,
    pub existing_folders: Vec<String>,
    pub unsupported_properties: Vec<UnsupportedProperty>,
    pub features: Vec<FeatureSummary>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    /// Map of conflict id (normalised session name) to `skip` or `rename`.
    #[serde(default)]
    pub conflict_resolutions: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSkippedItem {
    pub name: String,
    pub folder_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub source_version: String,
    pub imported_sessions: usize,
    pub skipped_sessions: usize,
    pub created_folders: usize,
    pub reused_folders: usize,
    pub imported_by_protocol: BTreeMap<String, usize>,
    pub supported_sessions_imported: usize,
    pub unsupported_sessions_imported: usize,
    pub conflicts_resolved: usize,
    pub skipped: Vec<ImportSkippedItem>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

struct AnalyzedSession {
    name: String,
    folder_path: Vec<String>,
    folder_display: String,
    host: String,
    port: u16,
    protocol: String,
    supported: bool,
    username: Option<String>,
    terminal_type: String,
    timeout_seconds: u32,
    emulation: Option<String>,
    encoding: Option<String>,
    description: Option<String>,
    import_metadata: String,
    validation_error: Option<String>,
    conflict_id: Option<String>,
}

struct Analysis {
    source_version: String,
    folders: Vec<Vec<String>>,
    sessions: Vec<AnalyzedSession>,
    conflicts: Vec<ImportConflict>,
    existing_folder_paths: Vec<String>,
    new_folder_count: usize,
    existing_folder_count: usize,
    unsupported_properties: Vec<UnsupportedProperty>,
    features: Vec<FeatureSummary>,
    warnings: Vec<String>,
}

struct NormalizedParsed {
    source_version: String,
    folders: Vec<Vec<String>>,
    sessions: Vec<NormalizedSession>,
    unsupported_properties: Vec<UnsupportedProperty>,
    features: Vec<FeatureSummary>,
    warnings: Vec<String>,
}

struct NormalizedSession {
    name: String,
    folder_path: Vec<String>,
    folder_display: String,
    host: String,
    port: u16,
    protocol: String,
    #[allow(dead_code)]
    original_protocol: String,
    supported: bool,
    username: Option<String>,
    terminal_type: String,
    emulation: Option<String>,
    encoding: Option<String>,
    description: Option<String>,
    import_metadata: String,
    validation_error: Option<String>,
}

fn import_error(message: &str) -> AppError {
    AppError::Validation(format!("SecureCRT import: {message}"))
}

fn validate_name(label: &str, raw: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} is missing."));
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("{label} exceeds {max_chars} characters."));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters."));
    }
    Ok(trimmed.to_string())
}

fn validate_folder_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(import_error("a folder name is empty."));
    }
    if trimmed.chars().count() > 120 {
        return Err(import_error("a folder name exceeds 120 characters."));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(import_error("a folder name contains control characters."));
    }
    Ok(trimmed.to_string())
}

fn normalize_protocol(raw: &str) -> (String, bool, String) {
    let original = if raw.trim().is_empty() {
        "Telnet".to_string()
    } else {
        raw.trim().to_string()
    };
    let lower = original.to_ascii_lowercase();
    let (protocol, supported) = match lower.as_str() {
        "telnet" => ("telnet".to_string(), true),
        "ssh2" | "ssh" => ("ssh2".to_string(), false),
        "serial" => ("serial".to_string(), false),
        "local shell" | "localshell" | "local-shell" => ("local-shell".to_string(), false),
        _ => {
            let slug: String = lower
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect();
            let collapsed = slug.trim_matches('-').to_string();
            let value = if collapsed.is_empty() {
                "other".to_string()
            } else {
                collapsed.chars().take(32).collect()
            };
            (value, false)
        }
    };
    (protocol, supported, original)
}

fn map_terminal_type(fields: &ParsedSession) -> String {
    if fields.field_trimmed("Use Terminal Type") == Some("1") {
        if let Some(explicit) = fields.field_trimmed("Terminal Type") {
            return explicit.chars().take(64).collect();
        }
    }
    let emulation = fields.field_trimmed("Emulation").unwrap_or("xterm");
    let enable_256 = fields.field_trimmed("Enable Xterm-256color") == Some("1");
    let mapped = match emulation.to_ascii_lowercase().as_str() {
        "xterm" | "xterm-256color" => {
            if enable_256 {
                "xterm-256color"
            } else {
                "xterm"
            }
        }
        "vt100" => "vt100",
        "vt220" => "vt220",
        "vt52" => "vt52",
        "ansi" => "ansi",
        "dumb" => "dumb",
        _ => "",
    };
    if !mapped.is_empty() {
        return mapped.to_string();
    }
    let sanitized: String = emulation
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .take(64)
        .collect();
    if sanitized.is_empty() {
        "xterm-256color".to_string()
    } else {
        sanitized
    }
}

fn field_has_value(field: &ParsedField) -> bool {
    if field.tag == "array" {
        return field.has_children;
    }
    let trimmed = field.value.trim();
    !trimmed.is_empty() && !(field.tag == "dword" && trimmed == "0")
}

fn is_sensitive_field_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "password",
        "passphrase",
        "secret",
        "credential",
        "privatekey",
        "private key",
        "api key",
        "token",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn property_category(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if is_sensitive_field_name(name) {
        return "credential";
    }
    if lower.contains("tacacs") {
        return "tacacs";
    }
    if lower.contains("login script")
        || lower.contains("use login")
        || lower.contains("script filename")
        || lower.contains("script arguments")
        || lower.contains("use script")
        || lower.contains("wait for prompt")
        || lower.contains("waitfor")
        || lower.contains("prompt")
    {
        return "login-script-automation";
    }
    if lower.contains("ssh2")
        || lower.contains("gssapi")
        || lower.contains("kerberos")
        || lower.contains("ntlm")
        || lower.contains("public key")
        || lower.contains("keyboard interactive")
        || lower.contains("certificate")
        || lower.contains("x11")
        || lower.contains("sftp")
        || lower.contains("port forward")
    {
        return "ssh-authentication";
    }
    if lower.contains("serial")
        || lower.contains("com port")
        || lower.contains("baud")
        || lower.contains("parity")
        || lower.contains("stop bits")
        || lower.contains("data bits")
    {
        return "serial";
    }
    if lower.contains("log") {
        return "logging";
    }
    if lower.contains("keymap")
        || lower.contains("color")
        || lower.contains("font")
        || lower.contains("cursor")
        || lower.contains("ansi")
        || lower.contains("xterm")
        || lower.contains("terminal")
        || lower.contains("emulation")
        || lower.contains("transform")
        || lower.contains("scrollback")
        || lower.contains("bell")
        || lower.contains("printer")
        || lower.contains("print")
        || lower.contains("wrap")
        || lower.contains("window")
        || lower.contains("mouse")
        || lower.contains("blink")
    {
        return "terminal-appearance";
    }
    "session-option"
}

fn property_handling(name: &str) -> (&'static str, &'static str) {
    let lower = name.to_ascii_lowercase();
    if is_sensitive_field_name(name) {
        return (
            "omitted-credential",
            "Credential/secret values are never imported, decrypted or logged. Enter credentials in Kordexa to store them in the OS keyring.",
        );
    }
    if lower.contains("login script")
        || lower.contains("use login")
        || lower.contains("script filename")
        || lower.contains("script arguments")
        || lower.contains("use script")
    {
        return (
            "metadata-only-not-executed",
            "Preserved as session metadata only. SecureCRT scripts are not executed; external script files are not included in the export.",
        );
    }
    if lower.contains("tacacs") {
        return (
            "metadata-only",
            "Preserved as metadata only. TACACS configuration is not interpreted or used.",
        );
    }
    (
        "preserved-metadata",
        "Preserved in the imported session metadata; not used by the current Telnet engine.",
    )
}

fn build_metadata(
    source_version: &str,
    session: &ParsedSession,
    folder_path: &[String],
    original_protocol: &str,
    emulation: Option<&str>,
    encoding: Option<&str>,
    terminal_type: &str,
) -> String {
    let mut field_map = Map::new();
    let mut truncated_fields = Vec::new();
    for (name, field) in &session.fields {
        if field.tag == "array" {
            continue;
        }
        let value = field.value.trim();
        if value.is_empty() || (field.tag == "dword" && value == "0") {
            continue;
        }
        if value.len() > 65_536 {
            truncated_fields.push(name.clone());
            continue;
        }
        field_map.insert(name.clone(), Value::String(value.to_string()));
    }

    let mut fields = Map::new();
    fields.insert("fields".to_string(), Value::Object(field_map));
    fields.insert(
        "omittedFields".to_string(),
        Value::Array(
            session
                .omitted_fields
                .iter()
                .map(|name| Value::String(name.clone()))
                .collect(),
        ),
    );
    fields.insert(
        "nonEmptyArrayFields".to_string(),
        Value::Array(
            session
                .nonempty_arrays
                .iter()
                .map(|name| Value::String(name.clone()))
                .collect(),
        ),
    );
    if !truncated_fields.is_empty() {
        fields.insert(
            "truncatedFields".to_string(),
            Value::Array(truncated_fields.into_iter().map(Value::String).collect()),
        );
    }

    let use_login_script = session.field_trimmed("Use Login Script") == Some("1");
    let use_script_file = session.field_trimmed("Use Script File") == Some("1");
    let script_filename_present = session.field_trimmed("Script Filename V2").is_some();
    let tacacs_fields: Vec<Value> = session
        .fields
        .keys()
        .filter(|name| name.to_ascii_lowercase().contains("tacacs"))
        .map(|name| Value::String(name.clone()))
        .collect();
    let has_embedded_script = session
        .nonempty_arrays
        .iter()
        .any(|name| name.to_ascii_lowercase().contains("login script"));

    let mut metadata = Map::new();
    metadata.insert("source".to_string(), json!("securecrt-xml"));
    metadata.insert("sourceVersion".to_string(), json!(source_version));
    metadata.insert("folderPath".to_string(), json!(folder_path));
    metadata.insert("originalProtocol".to_string(), json!(original_protocol));
    metadata.insert("emulation".to_string(), json!(emulation));
    metadata.insert("encoding".to_string(), json!(encoding));
    metadata.insert("terminalType".to_string(), json!(terminal_type));
    metadata.insert(
        "loginScript".to_string(),
        json!({
            "useLoginScript": use_login_script,
            "useScriptFile": use_script_file,
            "scriptFilenamePresent": script_filename_present,
            "embeddedScriptPresent": has_embedded_script,
            "imported": false,
            "reason": "Login scripts and automation are not executed or imported as runnable scripts."
        }),
    );
    metadata.insert("tacacsFields".to_string(), Value::Array(tacacs_fields));
    for (key, value) in fields {
        metadata.insert(key, value);
    }
    serde_json::to_string(&Value::Object(metadata)).unwrap_or_else(|_| "{}".to_string())
}

fn canonicalize_folders(parsed: &ParsedExport) -> Result<Vec<Vec<String>>, AppError> {
    let mut all_paths: Vec<Vec<String>> = Vec::new();
    for path in &parsed.folders {
        all_paths.push(path.clone());
    }
    for session in &parsed.sessions {
        for depth in 1..=session.folder_path.len() {
            all_paths.push(session.folder_path[..depth].to_vec());
        }
    }
    let mut seen: HashSet<Vec<String>> = HashSet::new();
    let mut canonical: Vec<Vec<String>> = Vec::new();
    for path in all_paths {
        let mut normalized = Vec::with_capacity(path.len());
        for segment in &path {
            normalized.push(validate_folder_name(segment)?);
        }
        let key: Vec<String> = normalized
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect();
        if seen.insert(key) {
            canonical.push(normalized);
        }
    }
    canonical.sort_by(|left, right| {
        left.len().cmp(&right.len()).then_with(|| {
            let left_key: Vec<String> = left.iter().map(|s| s.to_ascii_lowercase()).collect();
            let right_key: Vec<String> = right.iter().map(|s| s.to_ascii_lowercase()).collect();
            left_key.cmp(&right_key)
        })
    });
    Ok(canonical)
}

fn analyze_session(
    source_version: &str,
    session: &ParsedSession,
    folder_path: &[String],
) -> NormalizedSession {
    let folder_display = folder_path.join(" / ");
    let mut validation_error: Option<String> = None;

    let name = match validate_name("Session name", &session.name, 120) {
        Ok(value) => value,
        Err(error) => {
            validation_error = Some(error);
            session.name.trim().to_string()
        }
    };

    let raw_protocol = session.field_trimmed("Protocol Name").unwrap_or("Telnet");
    let (protocol, supported, original_protocol) = normalize_protocol(raw_protocol);

    let host = session
        .field_trimmed("Hostname")
        .map(str::to_string)
        .unwrap_or_default();
    if host.chars().count() > 255 {
        validation_error.get_or_insert_with(|| "Hostname exceeds 255 characters.".to_string());
    } else if host.chars().any(char::is_control) {
        validation_error.get_or_insert_with(|| "Hostname contains control characters.".to_string());
    } else if host.chars().any(char::is_whitespace) {
        validation_error.get_or_insert_with(|| "Hostname contains spaces.".to_string());
    } else if supported && host.is_empty() {
        validation_error.get_or_insert_with(|| {
            "Missing Hostname; Telnet session cannot be imported.".to_string()
        });
    }

    let port_raw = if protocol == "telnet" {
        session.field_trimmed("Port")
    } else {
        session
            .field_trimmed("[SSH2] Port")
            .or_else(|| session.field_trimmed("Port"))
    };
    let port: u16 = match port_raw {
        Some(raw) => match raw.parse::<u32>() {
            Ok(value) if value <= 65_535 && (supported && value >= 1 || !supported) => value as u16,
            _ => {
                validation_error.get_or_insert_with(|| "Port value is invalid.".to_string());
                0
            }
        },
        None => {
            if supported {
                23
            } else if protocol == "ssh2" {
                22
            } else {
                0
            }
        }
    };

    let username = session
        .field_trimmed("Username")
        .map(str::to_string)
        .filter(|value| !value.is_empty())
        .and_then(|value| {
            if value.chars().count() > 128 || value.chars().any(char::is_control) {
                validation_error.get_or_insert_with(|| {
                    "Username is invalid (maximum 128 characters, no control characters)."
                        .to_string()
                });
                None
            } else {
                Some(value)
            }
        });

    let emulation = session
        .field_trimmed("Emulation")
        .map(|value| value.chars().take(64).collect::<String>())
        .filter(|value| !value.is_empty());
    let encoding = session
        .field_trimmed("Output Transformer Name")
        .map(|value| value.chars().take(64).collect::<String>())
        .filter(|value| !value.is_empty());
    let terminal_type = map_terminal_type(session);
    let description = session
        .field_trimmed("Description")
        .map(|value| value.chars().take(4096).collect::<String>())
        .filter(|value| !value.is_empty());

    let import_metadata = build_metadata(
        source_version,
        session,
        folder_path,
        &original_protocol,
        emulation.as_deref(),
        encoding.as_deref(),
        &terminal_type,
    );

    NormalizedSession {
        name,
        folder_path: folder_path.to_vec(),
        folder_display,
        host,
        port,
        protocol,
        original_protocol,
        supported,
        username,
        terminal_type,
        emulation,
        encoding,
        description,
        import_metadata,
        validation_error,
    }
}

fn build_unsupported_properties(parsed: &ParsedExport) -> Vec<UnsupportedProperty> {
    struct Aggregate {
        present: usize,
        with_value: usize,
        omitted: bool,
    }
    let mut properties: BTreeMap<String, Aggregate> = BTreeMap::new();
    for session in &parsed.sessions {
        let mut seen_in_session = HashSet::new();
        for name in session.fields.keys() {
            if MAPPED_FIELDS.contains(&name.as_str()) {
                continue;
            }
            if !seen_in_session.insert(name.clone()) {
                continue;
            }
            let field = &session.fields[name];
            let entry = properties.entry(name.clone()).or_insert(Aggregate {
                present: 0,
                with_value: 0,
                omitted: false,
            });
            entry.present += 1;
            if field_has_value(field) {
                entry.with_value += 1;
            }
        }
        for name in &session.omitted_fields {
            if MAPPED_FIELDS.contains(&name.as_str()) {
                continue;
            }
            if !seen_in_session.insert(name.clone()) {
                continue;
            }
            let entry = properties.entry(name.clone()).or_insert(Aggregate {
                present: 0,
                with_value: 0,
                omitted: false,
            });
            entry.present += 1;
            entry.with_value += 1;
            entry.omitted = true;
        }
    }
    let mut list: Vec<UnsupportedProperty> = properties
        .into_iter()
        .map(|(name, aggregate)| {
            let (handling, note) = if aggregate.omitted {
                (
                    "omitted-credential",
                    "Credential/encrypted value was discarded during import and is never stored or logged.",
                )
            } else {
                property_handling(&name)
            };
            UnsupportedProperty {
                category: property_category(&name).to_string(),
                name,
                sessions_present: aggregate.present,
                sessions_with_value: aggregate.with_value,
                handling: handling.to_string(),
                note: note.to_string(),
            }
        })
        .collect();
    list.sort_by(|left, right| {
        right
            .sessions_with_value
            .cmp(&left.sessions_with_value)
            .then_with(|| right.sessions_present.cmp(&left.sessions_present))
            .then_with(|| left.name.cmp(&right.name))
    });
    list
}

fn build_features(parsed: &ParsedExport) -> Vec<FeatureSummary> {
    let mut protocol_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut login_script = 0usize;
    let mut use_script_file = 0usize;
    let mut external_script_refs = 0usize;
    let mut embedded_scripts = 0usize;
    let mut credential_sessions = 0usize;
    let mut credential_fields: BTreeSet<String> = BTreeSet::new();
    let mut tacacs_fields: BTreeSet<String> = BTreeSet::new();
    let mut xterm_256 = 0usize;
    let mut vt100 = 0usize;

    for session in &parsed.sessions {
        let raw_protocol = session.field_trimmed("Protocol Name").unwrap_or("Telnet");
        match raw_protocol.to_ascii_lowercase().as_str() {
            "telnet" => {}
            _ => *protocol_counts.entry(raw_protocol.to_string()).or_insert(0) += 1,
        }
        if session.field_trimmed("Use Login Script") == Some("1") {
            login_script += 1;
        }
        if session.field_trimmed("Use Script File") == Some("1") {
            use_script_file += 1;
        }
        if session.field_trimmed("Script Filename V2").is_some() {
            external_script_refs += 1;
        }
        if session
            .nonempty_arrays
            .iter()
            .any(|name| name.to_ascii_lowercase().contains("login script"))
        {
            embedded_scripts += 1;
        }
        if !session.omitted_fields.is_empty() {
            credential_sessions += 1;
            for field in &session.omitted_fields {
                credential_fields.insert(field.clone());
            }
        }
        for name in session.fields.keys() {
            if name.to_ascii_lowercase().contains("tacacs") {
                tacacs_fields.insert(name.clone());
            }
        }
        if session.field_trimmed("Emulation") == Some("Xterm")
            && session.field_trimmed("Enable Xterm-256color") == Some("1")
        {
            xterm_256 += 1;
        }
        if session.field_trimmed("Emulation") == Some("VT100") {
            vt100 += 1;
        }
    }

    let mut features = Vec::new();
    if !protocol_counts.is_empty() {
        let summary = protocol_counts
            .iter()
            .map(|(protocol, count)| format!("{protocol}: {count}"))
            .collect::<Vec<_>>()
            .join(", ");
        let count = protocol_counts.values().sum();
        features.push(FeatureSummary {
            id: "unsupported-protocols".to_string(),
            label: "Unsupported protocols preserved".to_string(),
            count,
            note: format!(
                "{summary}. These sessions are imported with their original protocol metadata, clearly labelled unsupported, and cannot be connected until those protocols are implemented."
            ),
        });
    }
    features.push(FeatureSummary {
        id: "login-scripts".to_string(),
        label: "Login scripts / automation".to_string(),
        count: login_script,
        note: format!(
            "{login_script} sessions enable login scripts, {use_script_file} enable script files, {external_script_refs} reference external script files, and {embedded_scripts} contain embedded non-empty Login Script arrays in this export. Script contents and external files are not imported or executed; settings are preserved as metadata only."
        ),
    });
    features.push(FeatureSummary {
        id: "credentials".to_string(),
        label: "Credential / encrypted fields".to_string(),
        count: credential_sessions,
        note: format!(
            "{} sessions contain {}, {}, {}. SecureCRT encrypted/obfuscated values are never decrypted, imported, stored or logged. Imported sessions have no saved credential; enter passwords in Kordexa to store them in the OS keyring.",
            credential_sessions,
            credential_fields.iter().cloned().collect::<Vec<_>>().join(", "),
            "Monitor Password V2",
            "Local Shell Command Pre-connect V2"
        ),
    });
    features.push(FeatureSummary {
        id: "tacacs".to_string(),
        label: "TACACS configuration".to_string(),
        count: 0,
        note: if tacacs_fields.is_empty() {
            "No TACACS settings were found in the Sessions tree of this export. TACACS server, authentication or accounting configuration is not represented in these session records and nothing is invented or imported. Per-session username/auth metadata is preserved separately.".to_string()
        } else {
            format!(
                "TACACS-related fields found: {}. They are preserved as metadata only and are not interpreted or used.",
                tacacs_fields.into_iter().collect::<Vec<_>>().join(", ")
            )
        },
    });
    features.push(FeatureSummary {
        id: "emulation".to_string(),
        label: "Emulation / encoding".to_string(),
        count: xterm_256 + vt100,
        note: format!(
            "Xterm 256-colour sessions: {xterm_256}; VT100 sessions: {vt100}. Emulation and Output Transformer encoding are preserved; terminal type is mapped from Emulation (Xterm → xterm/xterm-256color, VT100 → vt100) and encoding is stored as metadata."
        ),
    });
    features
}

fn normalize_parsed(parsed: &ParsedExport) -> Result<NormalizedParsed, AppError> {
    let folders = canonicalize_folders(parsed)?;
    let mut sessions = Vec::with_capacity(parsed.sessions.len());
    for raw in &parsed.sessions {
        let mut folder_path = Vec::with_capacity(raw.folder_path.len());
        for segment in &raw.folder_path {
            folder_path.push(validate_folder_name(segment)?);
        }
        sessions.push(analyze_session(&parsed.source_version, raw, &folder_path));
    }
    let unsupported_properties = build_unsupported_properties(parsed);
    let features = build_features(parsed);
    let warnings = build_warnings(&features);
    Ok(NormalizedParsed {
        source_version: parsed.source_version.clone(),
        folders,
        sessions,
        unsupported_properties,
        features,
        warnings,
    })
}

fn build_warnings(features: &[FeatureSummary]) -> Vec<String> {
    let mut warnings = Vec::new();
    for feature in features {
        match feature.id.as_str() {
            "unsupported-protocols" if feature.count > 0 => warnings.push(
                "Unsupported protocol sessions are kept as metadata-only sessions and are not converted to Telnet.".to_string(),
            ),
            "login-scripts" if feature.count > 0 => warnings.push(
                "Login script / automation settings are preserved as metadata only; external scripts are not included and no scripts are executed.".to_string(),
            ),
            "credentials" if feature.count > 0 => warnings.push(
                "Credential and encrypted SecureCRT fields are never decrypted or imported. Imported sessions require you to enter any needed password into Kordexa's OS keyring.".to_string(),
            ),
            "tacacs" => warnings.push(
                "No TACACS settings are imported; TACACS server/auth configuration is not part of the session records in this export.".to_string(),
            ),
            _ => {}
        }
    }
    warnings
}

fn load_existing_session_names(connection: &Connection) -> Result<HashSet<String>, AppError> {
    let mut statement = connection.prepare("SELECT name FROM sessions")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut names = HashSet::new();
    for row in rows {
        names.insert(row?.to_ascii_lowercase());
    }
    Ok(names)
}

fn load_existing_folder_paths(connection: &Connection) -> Result<HashSet<Vec<String>>, AppError> {
    let mut statement = connection.prepare("SELECT id, name, parent_id FROM folders")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut records: HashMap<String, (String, Option<String>)> = HashMap::new();
    for row in rows {
        let (id, name, parent_id) = row?;
        records.insert(id, (name, parent_id));
    }
    let mut cache: HashMap<String, Vec<String>> = HashMap::new();
    let ids: Vec<String> = records.keys().cloned().collect();
    for id in ids {
        if cache.contains_key(&id) {
            continue;
        }
        let mut chain = Vec::new();
        let mut cursor = Some(id.clone());
        let mut visited = HashSet::new();
        while let Some(current) = cursor {
            if let Some(cached) = cache.get(&current) {
                chain.extend(cached.iter().cloned());
                break;
            }
            if !visited.insert(current.clone()) {
                break;
            }
            let Some((name, parent)) = records.get(&current) else {
                break;
            };
            chain.push(name.to_ascii_lowercase());
            cursor = parent.clone();
        }
        chain.reverse();
        cache.insert(id, chain);
    }
    Ok(cache.into_values().collect())
}

fn analyze(
    normalized: NormalizedParsed,
    existing_names: &HashSet<String>,
    existing_folders: &HashSet<Vec<String>>,
) -> Analysis {
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, session) in normalized.sessions.iter().enumerate() {
        if session.validation_error.is_none() {
            groups
                .entry(session.name.to_ascii_lowercase())
                .or_default()
                .push(index);
        }
    }

    let mut conflicts = Vec::new();
    let mut conflict_ids: HashMap<String, String> = HashMap::new();
    let mut ordered_keys: Vec<String> = groups.keys().cloned().collect();
    ordered_keys.sort();
    for key in ordered_keys {
        let indices = &groups[&key];
        let existing = existing_names.contains(&key);
        if indices.len() > 1 || existing {
            let first = &normalized.sessions[indices[0]];
            let mut folders: Vec<String> = indices
                .iter()
                .map(|index| normalized.sessions[*index].folder_display.clone())
                .collect();
            folders.sort();
            folders.dedup();
            let default_action = if existing { "skip" } else { "rename" };
            conflict_ids.insert(key.clone(), key.clone());
            conflicts.push(ImportConflict {
                id: key.clone(),
                name: first.name.clone(),
                imported_count: indices.len(),
                existing_in_database: existing,
                folders,
                default_action: default_action.to_string(),
            });
        }
    }

    let mut sessions = Vec::with_capacity(normalized.sessions.len());
    for session in normalized.sessions {
        let conflict_id = if session.validation_error.is_none() {
            conflict_ids
                .get(&session.name.to_ascii_lowercase())
                .cloned()
        } else {
            None
        };
        sessions.push(AnalyzedSession {
            name: session.name,
            folder_path: session.folder_path,
            folder_display: session.folder_display,
            host: session.host,
            port: session.port,
            protocol: session.protocol,
            supported: session.supported,
            username: session.username,
            terminal_type: session.terminal_type,
            timeout_seconds: DEFAULT_TIMEOUT_SECONDS,
            emulation: session.emulation,
            encoding: session.encoding,
            description: session.description,
            import_metadata: session.import_metadata,
            validation_error: session.validation_error,
            conflict_id,
        });
    }

    let mut existing_folder_paths = Vec::new();
    let mut existing_folder_count = 0usize;
    for folder in &normalized.folders {
        let key: Vec<String> = folder
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect();
        if existing_folders.contains(&key) {
            existing_folder_count += 1;
            existing_folder_paths.push(folder.join(" / "));
        }
    }
    let new_folder_count = normalized.folders.len() - existing_folder_count;

    Analysis {
        source_version: normalized.source_version,
        folders: normalized.folders,
        sessions,
        conflicts,
        existing_folder_paths,
        new_folder_count,
        existing_folder_count,
        unsupported_properties: normalized.unsupported_properties,
        features: normalized.features,
        warnings: normalized.warnings,
    }
}

pub fn preview_securecrt_import(
    connection: &Connection,
    xml: &str,
) -> Result<ImportPreview, AppError> {
    let parsed = parse_securecrt_xml(xml)?;
    let normalized = normalize_parsed(&parsed)?;
    let existing_names = load_existing_session_names(connection)?;
    let existing_folders = load_existing_folder_paths(connection)?;
    let analysis = analyze(normalized, &existing_names, &existing_folders);

    let invalid_sessions = analysis
        .sessions
        .iter()
        .filter(|session| session.validation_error.is_some())
        .count();
    let importable_sessions = analysis.sessions.len() - invalid_sessions;
    let supported_sessions = analysis
        .sessions
        .iter()
        .filter(|session| session.validation_error.is_none() && session.supported)
        .count();
    let unsupported_sessions = analysis
        .sessions
        .iter()
        .filter(|session| session.validation_error.is_none() && !session.supported)
        .count();

    let sessions = analysis
        .sessions
        .iter()
        .map(|session| {
            let (status, message) = if let Some(error) = &session.validation_error {
                ("error".to_string(), Some(error.clone()))
            } else if session.conflict_id.is_some() {
                ("conflict".to_string(), None)
            } else {
                ("ready".to_string(), None)
            };
            ImportSessionPreview {
                name: session.name.clone(),
                folder_path: session.folder_display.clone(),
                host: session.host.clone(),
                port: session.port,
                protocol: session.protocol.clone(),
                supported: session.supported,
                status,
                message,
                conflict_id: session.conflict_id.clone(),
            }
        })
        .collect();

    Ok(ImportPreview {
        source_version: analysis.source_version,
        summary: ImportSummary {
            total_sessions: analysis.sessions.len(),
            importable_sessions,
            invalid_sessions,
            supported_sessions,
            unsupported_sessions,
            folder_count: analysis.folders.len(),
            new_folder_count: analysis.new_folder_count,
            existing_folder_count: analysis.existing_folder_count,
            conflict_count: analysis.conflicts.len(),
            unsupported_property_count: analysis.unsupported_properties.len(),
        },
        sessions,
        conflicts: analysis.conflicts,
        existing_folders: analysis.existing_folder_paths,
        unsupported_properties: analysis.unsupported_properties,
        features: analysis.features,
        warnings: analysis.warnings,
    })
}

fn max_chars_name(base: &str, suffix: &str) -> String {
    let available = 120usize.saturating_sub(suffix.chars().count());
    let mut truncated: String = base.chars().take(available).collect();
    while truncated.ends_with(char::is_whitespace) {
        truncated.pop();
    }
    if truncated.is_empty() {
        truncated = "Session".to_string();
    }
    format!("{truncated}{suffix}")
}

fn allocate_unique_name(
    base: &str,
    used: &mut HashSet<String>,
    reserved_bases: &HashSet<String>,
) -> String {
    let base = base.trim();
    let base_lower = base.to_ascii_lowercase();
    if !used.contains(&base_lower) {
        used.insert(base_lower);
        return base.to_string();
    }
    let mut sequence = 2usize;
    loop {
        let suffix = format!(" ({sequence})");
        let candidate = max_chars_name(base, &suffix);
        let lower = candidate.to_ascii_lowercase();
        if !used.contains(&lower) && !reserved_bases.contains(&lower) {
            used.insert(lower);
            return candidate;
        }
        sequence += 1;
    }
}

fn ensure_folder_path(
    transaction: &Connection,
    path: &[String],
    cache: &mut HashMap<Vec<String>, String>,
    created: &mut usize,
    reused: &mut usize,
) -> Result<String, AppError> {
    let key: Vec<String> = path
        .iter()
        .map(|segment| segment.to_ascii_lowercase())
        .collect();
    if let Some(id) = cache.get(&key) {
        return Ok(id.clone());
    }
    let parent_id = if path.len() > 1 {
        Some(ensure_folder_path(
            transaction,
            &path[..path.len() - 1],
            cache,
            created,
            reused,
        )?)
    } else {
        None
    };
    let name = &path[path.len() - 1];
    let existing: Option<String> = transaction
        .query_row(
            "SELECT id FROM folders
             WHERE name = ?1 COLLATE NOCASE
               AND ((parent_id IS NULL AND ?2 IS NULL) OR parent_id = ?2)
             LIMIT 1",
            params![name, parent_id],
            |row| row.get(0),
        )
        .optional()?;
    let id = if let Some(id) = existing {
        *reused += 1;
        id
    } else {
        let id = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO folders (id, name, parent_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![id, name, parent_id],
        )?;
        *created += 1;
        id
    };
    cache.insert(key, id.clone());
    Ok(id)
}

pub fn commit_securecrt_import(
    connection: &mut Connection,
    xml: &str,
    options: &ImportOptions,
) -> Result<ImportReport, AppError> {
    for action in options.conflict_resolutions.values() {
        if action != "skip" && action != "rename" {
            return Err(import_error(
                "conflict resolution choices must be 'skip' or 'rename'.",
            ));
        }
    }
    let parsed = parse_securecrt_xml(xml)?;
    let normalized = normalize_parsed(&parsed)?;
    let existing_names = load_existing_session_names(connection)?;
    let existing_folders = load_existing_folder_paths(connection)?;
    let analysis = analyze(normalized, &existing_names, &existing_folders);

    let transaction = connection.transaction()?;
    let mut folder_cache: HashMap<Vec<String>, String> = HashMap::new();
    let mut created_folders = 0usize;
    let mut reused_folders = 0usize;
    for folder in &analysis.folders {
        ensure_folder_path(
            &transaction,
            folder,
            &mut folder_cache,
            &mut created_folders,
            &mut reused_folders,
        )?;
    }

    // Group valid sessions by ASCII-case-insensitive name to reproduce the
    // conflict plan shown in the preview.
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, session) in analysis.sessions.iter().enumerate() {
        if session.validation_error.is_none() {
            groups
                .entry(session.name.to_ascii_lowercase())
                .or_default()
                .push(index);
        }
    }
    let mut reserved_bases: HashSet<String> = HashSet::new();
    for session in &analysis.sessions {
        if session.validation_error.is_none() {
            reserved_bases.insert(session.name.to_ascii_lowercase());
        }
    }
    let mut used_names: HashSet<String> = existing_names.clone();
    let mut group_kept: HashSet<String> = HashSet::new();

    let mut report = ImportReport {
        source_version: analysis.source_version,
        warnings: analysis.warnings,
        ..ImportReport::default()
    };

    for session in &analysis.sessions {
        if let Some(error) = &session.validation_error {
            report.skipped_sessions += 1;
            report.skipped.push(ImportSkippedItem {
                name: session.name.clone(),
                folder_path: session.folder_display.clone(),
                reason: error.clone(),
            });
            report.errors.push(format!("{}: {error}", session.name));
            continue;
        }

        let name_key = session.name.to_ascii_lowercase();
        let indices = groups.get(&name_key).map(Vec::as_slice).unwrap_or(&[]);
        let existing_conflict = existing_names.contains(&name_key);
        let is_conflict = indices.len() > 1 || existing_conflict;
        let default_action = if existing_conflict { "skip" } else { "rename" };
        let action = options
            .conflict_resolutions
            .get(&name_key)
            .map(String::as_str)
            .unwrap_or(default_action);

        let final_name = if is_conflict {
            match action {
                "skip" => {
                    if existing_conflict {
                        report.skipped_sessions += 1;
                        report.conflicts_resolved += 1;
                        report.skipped.push(ImportSkippedItem {
                            name: session.name.clone(),
                            folder_path: session.folder_display.clone(),
                            reason:
                                "A session with this name already exists; skipped by import choice."
                                    .to_string(),
                        });
                        continue;
                    }
                    if group_kept.contains(&name_key) {
                        report.skipped_sessions += 1;
                        report.conflicts_resolved += 1;
                        report.skipped.push(ImportSkippedItem {
                            name: session.name.clone(),
                            folder_path: session.folder_display.clone(),
                            reason:
                                "Duplicate session name in the import; skipped by import choice."
                                    .to_string(),
                        });
                        continue;
                    }
                    group_kept.insert(name_key.clone());
                    let candidate =
                        allocate_unique_name(&session.name, &mut used_names, &reserved_bases);
                    report.conflicts_resolved += 1;
                    candidate
                }
                _ => {
                    let candidate =
                        allocate_unique_name(&session.name, &mut used_names, &reserved_bases);
                    if candidate.to_ascii_lowercase() != name_key {
                        report.conflicts_resolved += 1;
                    }
                    candidate
                }
            }
        } else {
            allocate_unique_name(&session.name, &mut used_names, &reserved_bases)
        };

        let folder_path_key: Vec<String> = session
            .folder_path
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect();
        let folder_id = if folder_path_key.is_empty() {
            None
        } else {
            Some(
                feature_folder_id(&folder_cache, &folder_path_key).ok_or_else(|| {
                    import_error("a session referenced a folder that was not created.")
                })?,
            )
        };

        let id = Uuid::new_v4().to_string();
        transaction
            .execute(
                "INSERT INTO sessions (
                id, name, host, port, protocol, username, credential_reference,
                terminal_type, timeout_seconds, folder_id, created_at, updated_at,
                emulation, encoding, description, import_source, import_metadata
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9,
                strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                ?10, ?11, ?12, ?13, ?14
             )",
                params![
                    id,
                    final_name,
                    session.host,
                    i64::from(session.port),
                    session.protocol,
                    session.username,
                    session.terminal_type,
                    i64::from(session.timeout_seconds),
                    folder_id,
                    session.emulation,
                    session.encoding,
                    session.description,
                    SOURCE_NAME,
                    session.import_metadata,
                ],
            )
            .map_err(|error| AppError::Database(format!("Unable to import session: {error}")))?;

        report.imported_sessions += 1;
        *report
            .imported_by_protocol
            .entry(session.protocol.clone())
            .or_insert(0) += 1;
        if session.supported {
            report.supported_sessions_imported += 1;
        } else {
            report.unsupported_sessions_imported += 1;
        }
    }

    transaction.commit()?;
    report.created_folders = created_folders;
    report.reused_folders = reused_folders;
    Ok(report)
}

fn feature_folder_id(cache: &HashMap<Vec<String>, String>, key: &[String]) -> Option<String> {
    if key.is_empty() {
        return None;
    }
    cache.get(key).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;

    fn fixture_xml() -> &'static str {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<VanDyke version="3.0">
  <key name="Security"><string name="Passphrase">03:global-secret-blob</string></key>
  <key name="Sessions">
    <key name="Region">
      <key name="Core">
        <key name="OLT-1">
          <dword name="Is Session">1</dword>
          <string name="Hostname">192.0.2.10</string>
          <string name="Protocol Name">Telnet</string>
          <dword name="Port">2323</dword>
          <string name="Username">admin</string>
          <string name="Emulation">Xterm</string>
          <dword name="Enable Xterm-256color">1</dword>
          <string name="Output Transformer Name">UTF-8</string>
          <string name="Monitor Password V2">03:encrypted-monitor-secret</string>
          <dword name="Use Login Script">1</dword>
          <array name="Login Script V4"></array>
          <string name="Script Filename V2">${VDS_USER_DATA_PATH}/script.vbs</string>
        </key>
        <key name="OLT-2">
          <dword name="Is Session">1</dword>
          <string name="Hostname">192.0.2.11</string>
          <string name="Protocol Name">Telnet</string>
          <dword name="Port">23</dword>
          <string name="Emulation">VT100</string>
          <string name="Output Transformer Name">Default</string>
          <dword name="Auto Reconnect">2</dword>
        </key>
        <key name="SSH-Router">
          <dword name="Is Session">1</dword>
          <string name="Hostname">192.0.2.12</string>
          <string name="Protocol Name">SSH2</string>
          <dword name="[SSH2] Port">2222</dword>
          <string name="SSH2 Authentications V2">publickey,password</string>
        </key>
      </key>
      <key name="OLT-2">
        <dword name="Is Session">1</dword>
        <string name="Hostname">192.0.2.20</string>
        <string name="Protocol Name">Telnet</string>
        <dword name="Port">23</dword>
      </key>
      <key name="Broken Telnet">
        <dword name="Is Session">1</dword>
        <string name="Hostname"></string>
        <string name="Protocol Name">Telnet</string>
        <dword name="Port">23</dword>
      </key>
    </key>
  </key>
</VanDyke>"#
    }

    fn temp_service_db() -> Database {
        Database::open_in_memory().expect("in-memory database")
    }

    #[test]
    fn previews_sessions_protocols_conflicts_and_unsupported_properties() {
        let db = temp_service_db();
        let preview = db
            .with_conn(|connection| preview_securecrt_import(connection, fixture_xml()))
            .expect("preview should work");
        assert_eq!(preview.source_version, "3.0");
        assert_eq!(preview.summary.total_sessions, 5);
        assert_eq!(preview.summary.supported_sessions, 3);
        assert_eq!(preview.summary.unsupported_sessions, 1);
        assert_eq!(preview.summary.invalid_sessions, 1);
        assert_eq!(preview.summary.folder_count, 2);
        assert_eq!(preview.summary.new_folder_count, 2);
        assert_eq!(preview.summary.conflict_count, 1);
        let conflict = preview
            .conflicts
            .iter()
            .find(|conflict| conflict.name == "OLT-2")
            .expect("duplicate OLT-2 conflict");
        assert_eq!(conflict.imported_count, 2);
        assert!(!conflict.existing_in_database);
        assert_eq!(conflict.default_action, "rename");
        let ssh = preview
            .sessions
            .iter()
            .find(|session| session.name == "SSH-Router")
            .expect("SSH session preview");
        assert_eq!(ssh.protocol, "ssh2");
        assert!(!ssh.supported);
        let password_property = preview
            .unsupported_properties
            .iter()
            .find(|property| property.name == "Monitor Password V2")
            .expect("credential property listed");
        assert_eq!(password_property.handling, "omitted-credential");
        assert!(!format!("{preview:?}").contains("encrypted-monitor-secret"));
        assert!(!format!("{preview:?}").contains("global-secret-blob"));
        let login_feature = preview
            .features
            .iter()
            .find(|feature| feature.id == "login-scripts")
            .expect("login script feature");
        assert!(login_feature.note.contains("not imported or executed"));
        let tacacs = preview
            .features
            .iter()
            .find(|feature| feature.id == "tacacs")
            .expect("tacacs feature");
        assert_eq!(tacacs.count, 0);
    }

    #[test]
    fn commit_import_preserves_folders_metadata_and_never_stores_secrets() {
        let db = temp_service_db();
        // Use a file database check via in-memory connection serialization.
        let preview = db
            .with_conn(|connection| preview_securecrt_import(connection, fixture_xml()))
            .expect("preview should work");
        assert_eq!(preview.summary.total_sessions, 5);
        let report = db
            .with_conn(|connection| {
                commit_securecrt_import(connection, fixture_xml(), &ImportOptions::default())
            })
            .expect("commit should work");
        assert_eq!(report.imported_sessions, 4);
        assert_eq!(report.supported_sessions_imported, 3);
        assert_eq!(report.unsupported_sessions_imported, 1);
        assert_eq!(report.skipped_sessions, 1);
        assert_eq!(report.created_folders, 2);
        assert_eq!(report.imported_by_protocol.get("telnet"), Some(&3));
        assert_eq!(report.imported_by_protocol.get("ssh2"), Some(&1));

        db.with_conn(|connection| {
            let names: Vec<String> = {
                let mut statement =
                    connection.prepare("SELECT name FROM sessions ORDER BY name")?;
                let rows = statement.query_map([], |row| row.get(0))?;
                let mut names = Vec::new();
                for row in rows {
                    names.push(row?);
                }
                names
            };
            assert_eq!(
                names,
                vec![
                    "OLT-1".to_string(),
                    "OLT-2".to_string(),
                    "OLT-2 (2)".to_string(),
                    "SSH-Router".to_string()
                ]
            );
            let ssh: (String, String, i64) = connection.query_row(
                "SELECT protocol, host, port FROM sessions WHERE name='SSH-Router'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            assert_eq!(ssh.0, "ssh2");
            assert_eq!(ssh.1, "192.0.2.12");
            assert_eq!(ssh.2, 2222);
            let metadata: String = connection.query_row(
                "SELECT import_metadata FROM sessions WHERE name='OLT-1'",
                [],
                |row| row.get(0),
            )?;
            assert!(metadata.contains("Monitor Password V2"));
            assert!(!metadata.contains("encrypted-monitor-secret"));
            assert!(metadata.contains("Auto Reconnect") || metadata.contains("Login Script"));
            let raw: String = connection.query_row(
                "SELECT import_metadata FROM sessions WHERE name='SSH-Router'",
                [],
                |row| row.get(0),
            )?;
            assert!(raw.contains("SSH2 Authentications V2"));
            assert!(!raw.contains("global-secret"));
            let credential_refs: i64 = connection.query_row(
                "SELECT COUNT(*) FROM sessions WHERE credential_reference IS NOT NULL",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(credential_refs, 0);
            Ok(())
        })
        .expect("imported rows should be inspectable");

        // Re-running preview sees every source name as an existing conflict and skip is safe.
        let preview_again = db
            .with_conn(|connection| preview_securecrt_import(connection, fixture_xml()))
            .expect("second preview should work");
        assert!(preview_again
            .conflicts
            .iter()
            .all(|conflict| conflict.existing_in_database));
        let skipped = db
            .with_conn(|connection| {
                commit_securecrt_import(connection, fixture_xml(), &ImportOptions::default())
            })
            .expect("skip import should work");
        assert_eq!(skipped.imported_sessions, 0);
        assert_eq!(skipped.reused_folders, 2);
        assert_eq!(skipped.skipped_sessions, 5);
    }

    #[test]
    fn rename_conflict_choice_imports_with_unique_names_and_bad_xml_rolls_back() {
        let db = temp_service_db();
        db.with_conn(|connection| {
            create_existing_session(connection, "OLT-1").expect("existing session");
            Ok(())
        })
        .expect("insert existing");
        let mut resolutions = HashMap::new();
        resolutions.insert("olt-1".to_string(), "rename".to_string());
        let report = db
            .with_conn(|connection| {
                commit_securecrt_import(
                    connection,
                    fixture_xml(),
                    &ImportOptions {
                        conflict_resolutions: resolutions,
                    },
                )
            })
            .expect("commit should work");
        assert_eq!(report.imported_sessions, 4);
        db.with_conn(|connection| {
            let count: i64 = connection.query_row(
                "SELECT COUNT(*) FROM sessions WHERE name LIKE 'OLT-1%'",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(count, 2);
            Ok(())
        })
        .expect("renamed session");
        let broken = fixture_xml().replace("</key>\n  </key>\n</VanDyke>", "</key>\n</VanDyke>");
        let error = db
            .with_conn(|connection| {
                commit_securecrt_import(connection, &broken, &ImportOptions::default())
            })
            .expect_err("broken XML must fail");
        assert!(matches!(error, AppError::Validation(_)));
        db.with_conn(|connection| {
            let count: i64 =
                connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
            assert_eq!(count, 5);
            Ok(())
        })
        .expect("no partial import");
    }

    fn create_existing_session(connection: &Connection, name: &str) -> Result<(), AppError> {
        connection.execute(
            "INSERT INTO sessions (id, name, host, port, protocol, terminal_type, timeout_seconds, created_at, updated_at)
             VALUES (?1, ?2, '198.51.100.1', 23, 'telnet', 'xterm-256color', 30, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
            params![Uuid::new_v4().to_string(), name],
        )?;
        Ok(())
    }

    #[test]
    fn missing_host_telnet_is_skipped_but_unsupported_hostless_protocol_is_preserved() {
        let xml = r#"<VanDyke version="3.0"><key name="Sessions">
            <key name="Default_Serial"><dword name="Is Session">1</dword><string name="Protocol Name">Serial</string></key>
            <key name="Default Telnet"><dword name="Is Session">1</dword><string name="Protocol Name">Telnet</string><dword name="Port">23</dword></key>
        </key></VanDyke>"#;
        let db = temp_service_db();
        let preview = db
            .with_conn(|connection| preview_securecrt_import(connection, xml))
            .expect("preview");
        assert_eq!(preview.summary.invalid_sessions, 1);
        assert_eq!(preview.summary.unsupported_sessions, 1);
        let report = db
            .with_conn(|connection| {
                commit_securecrt_import(connection, xml, &ImportOptions::default())
            })
            .expect("commit");
        assert_eq!(report.imported_sessions, 1);
        assert_eq!(report.unsupported_sessions_imported, 1);
        assert_eq!(report.skipped_sessions, 1);
    }
}

#[cfg(test)]
mod actual_export_tests {
    use super::*;
    use crate::database::Database;

    /// Opt-in check against a real SecureCRT export without committing it:
    /// `KORDEXA_SECURECRT_XML=/path/to/export.xml cargo test actual_securecrt_export -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn actual_securecrt_export_preview_is_safe_and_complete() {
        let Ok(path) = std::env::var("KORDEXA_SECURECRT_XML") else {
            return;
        };
        let xml = std::fs::read_to_string(&path).expect("actual export should be readable");
        let db = Database::open_in_memory().expect("in-memory database");
        let preview = db
            .with_conn(|connection| preview_securecrt_import(connection, &xml))
            .expect("actual export preview should succeed");
        println!(
            "sessions={} importable={} invalid={} supported={} unsupported={} folders={} new_folders={} conflicts={} properties={}",
            preview.summary.total_sessions,
            preview.summary.importable_sessions,
            preview.summary.invalid_sessions,
            preview.summary.supported_sessions,
            preview.summary.unsupported_sessions,
            preview.summary.folder_count,
            preview.summary.new_folder_count,
            preview.summary.conflict_count,
            preview.summary.unsupported_property_count
        );
        for feature in &preview.features {
            println!(
                "feature {} count={} note={}",
                feature.id, feature.count, feature.note
            );
        }
        assert!(preview.summary.total_sessions > 2000);
        assert!(preview.summary.folder_count > 500);
        assert!(preview.summary.supported_sessions > 2000);
        assert_eq!(preview.summary.unsupported_sessions, 3);
        let serialized = serde_json::to_string(&preview).expect("preview serializes");
        assert!(!serialized.contains("03:"));
        let sensitive = preview.unsupported_properties.iter().any(|property| {
            property.name == "Monitor Password V2" && property.handling == "omitted-credential"
        });
        assert!(sensitive);
    }
}
