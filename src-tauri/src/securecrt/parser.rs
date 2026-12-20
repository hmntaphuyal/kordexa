use std::collections::{BTreeMap, BTreeSet};

use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use quick_xml::XmlVersion;

use crate::error::AppError;

pub const MAX_XML_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedField {
    pub tag: String,
    pub value: String,
    pub has_children: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedSession {
    pub name: String,
    pub folder_path: Vec<String>,
    pub fields: BTreeMap<String, ParsedField>,
    /// Sensitive or SecureCRT-encrypted fields whose values were deliberately
    /// discarded during parsing. Only the field names are retained.
    pub omitted_fields: BTreeSet<String>,
    /// Array fields that contain child elements/content (for example embedded
    /// login scripts). Values are not imported.
    pub nonempty_arrays: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedExport {
    pub source_version: String,
    pub folders: Vec<Vec<String>>,
    pub sessions: Vec<ParsedSession>,
}

impl ParsedSession {
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(|field| field.value.as_str())
    }

    pub fn field_trimmed(&self, name: &str) -> Option<&str> {
        self.field(name)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }
}

struct KeyFrame {
    name: String,
    parent_path: Vec<String>,
    open_depth: usize,
    fields: BTreeMap<String, ParsedField>,
    omitted_fields: BTreeSet<String>,
    nonempty_arrays: BTreeSet<String>,
}

struct FieldBuilder {
    name: String,
    tag: String,
    open_depth: usize,
    text: String,
    has_children: bool,
}

fn validation_error(message: &str) -> AppError {
    AppError::Validation(format!("SecureCRT import: {message}"))
}

fn attr_value(element: &BytesStart<'_>, attribute: &str) -> Result<Option<String>, AppError> {
    let Some(attribute) = element
        .try_get_attribute(attribute)
        .map_err(|_| validation_error("the XML attributes are malformed."))?
    else {
        return Ok(None);
    };
    attribute
        .normalized_value(XmlVersion::Explicit1_0)
        .map(|value| Some(value.into_owned()))
        .map_err(|_| validation_error("the XML attributes contain invalid escapes."))
}

fn is_sensitive_field(name: &str) -> bool {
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

fn looks_encrypted(value: &str) -> bool {
    value.trim_start().starts_with("03:")
}

fn finalize_field(builder: FieldBuilder, frame: &mut KeyFrame) {
    let name = builder.name;
    if is_sensitive_field(&name) || looks_encrypted(&builder.text) {
        frame.omitted_fields.insert(name);
        return;
    }
    if builder.tag == "array" {
        let has_content = builder.has_children || !builder.text.trim().is_empty();
        if has_content {
            frame.nonempty_arrays.insert(name.clone());
        }
        frame.fields.insert(
            name,
            ParsedField {
                tag: builder.tag,
                value: String::new(),
                has_children: has_content,
            },
        );
        return;
    }
    frame.fields.insert(
        name,
        ParsedField {
            tag: builder.tag,
            value: builder.text,
            has_children: builder.has_children,
        },
    );
}

/// Parses only the `<Sessions>` subtree of a SecureCRT XML export.
///
/// Everything outside `<Sessions>` (including `Global` and `Security`) is
/// skipped without being interpreted or retained. The whole document is parsed
/// before any result is returned, so malformed XML never yields a partial plan.
pub fn parse_securecrt_xml(xml: &str) -> Result<ParsedExport, AppError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(validation_error("the XML file is too large to import."));
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = true;

    let mut xml_depth = 0usize;
    let mut root_seen = false;
    let mut source_version = String::new();
    let mut saw_sessions = false;
    let mut in_sessions = false;
    let mut key_stack: Vec<KeyFrame> = Vec::new();
    let mut current_field: Option<FieldBuilder> = None;
    let mut folders: Vec<Vec<String>> = Vec::new();
    let mut folder_paths_seen: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut sessions: Vec<ParsedSession> = Vec::new();

    let push_folder =
        |path: Vec<String>, folders: &mut Vec<Vec<String>>, seen: &mut BTreeSet<Vec<String>>| {
            if seen.insert(path.clone()) {
                folders.push(path);
            }
        };

    loop {
        let event = reader
            .read_event()
            .map_err(|_| validation_error("the file is not valid XML."))?;
        match event {
            Event::Start(element) => {
                let parent_depth = xml_depth;
                xml_depth += 1;
                let name = element.name().as_ref().to_string();

                if parent_depth == 0 {
                    if name != "VanDyke" {
                        return Err(validation_error(
                            "the root element is not a SecureCRT VanDyke export.",
                        ));
                    }
                    root_seen = true;
                    source_version =
                        attr_value(&element, "version")?.unwrap_or_else(|| "unknown".to_string());
                    continue;
                }

                if let Some(field) = current_field.as_mut() {
                    field.has_children = true;
                    continue;
                }

                if !in_sessions {
                    if name == "key" && parent_depth == 1 {
                        let key_name = attr_value(&element, "name")?
                            .ok_or_else(|| validation_error("a key is missing its name."))?;
                        if key_name == "Sessions" {
                            in_sessions = true;
                            saw_sessions = true;
                            key_stack.push(KeyFrame {
                                name: "Sessions".to_string(),
                                parent_path: Vec::new(),
                                open_depth: xml_depth,
                                fields: BTreeMap::new(),
                                omitted_fields: BTreeSet::new(),
                                nonempty_arrays: BTreeSet::new(),
                            });
                        }
                    }
                    continue;
                }

                if name == "key" {
                    let key_name = attr_value(&element, "name")?
                        .ok_or_else(|| validation_error("a key is missing its name."))?;
                    let parent_path = key_stack
                        .last()
                        .map(|frame| {
                            let mut path = frame.parent_path.clone();
                            if frame.name != "Sessions" {
                                path.push(frame.name.clone());
                            }
                            path
                        })
                        .unwrap_or_default();
                    key_stack.push(KeyFrame {
                        name: key_name,
                        parent_path,
                        open_depth: xml_depth,
                        fields: BTreeMap::new(),
                        omitted_fields: BTreeSet::new(),
                        nonempty_arrays: BTreeSet::new(),
                    });
                } else if matches!(name.as_str(), "dword" | "string" | "binary" | "array") {
                    let field_name = attr_value(&element, "name")?
                        .ok_or_else(|| validation_error("a session field is missing its name."))?;
                    current_field = Some(FieldBuilder {
                        name: field_name,
                        tag: name,
                        open_depth: xml_depth,
                        text: String::new(),
                        has_children: false,
                    });
                }
            }
            Event::Empty(element) => {
                let parent_depth = xml_depth;
                let name = element.name().as_ref().to_string();

                if current_field.is_some() {
                    if let Some(field) = current_field.as_mut() {
                        field.has_children = true;
                    }
                    continue;
                }

                if in_sessions {
                    if name == "key" {
                        let key_name = attr_value(&element, "name")?
                            .ok_or_else(|| validation_error("a key is missing its name."))?;
                        let parent_frame = key_stack.last().ok_or_else(|| {
                            validation_error("a key appeared outside the Sessions tree.")
                        })?;
                        let mut folder_path = parent_frame.parent_path.clone();
                        if parent_frame.name != "Sessions" {
                            folder_path.push(parent_frame.name.clone());
                        }
                        folder_path.push(key_name);
                        push_folder(folder_path, &mut folders, &mut folder_paths_seen);
                    } else if matches!(name.as_str(), "dword" | "string" | "binary" | "array") {
                        let field_name = attr_value(&element, "name")?.ok_or_else(|| {
                            validation_error("a session field is missing its name.")
                        })?;
                        let active = key_stack.last_mut().ok_or_else(|| {
                            validation_error("a session field appeared outside a key.")
                        })?;
                        finalize_field(
                            FieldBuilder {
                                name: field_name,
                                tag: name,
                                open_depth: xml_depth,
                                text: String::new(),
                                has_children: false,
                            },
                            active,
                        );
                    }
                } else if name == "key"
                    && parent_depth == 1
                    && attr_value(&element, "name")?.as_deref() == Some("Sessions")
                {
                    return Err(validation_error("the Sessions key is empty or malformed."));
                }
            }
            Event::End(_) => {
                let closing_depth = xml_depth;
                if xml_depth == 0 {
                    return Err(validation_error("the XML has an unexpected closing tag."));
                }
                xml_depth -= 1;

                if !in_sessions {
                    continue;
                }

                if let Some(field) = current_field.as_ref() {
                    if closing_depth == field.open_depth {
                        let field = current_field
                            .take()
                            .expect("field was checked immediately above");
                        let active = key_stack.last_mut().ok_or_else(|| {
                            validation_error("a session field appeared outside a key.")
                        })?;
                        finalize_field(field, active);
                    }
                    continue;
                }

                if let Some(frame) = key_stack.pop_if(|frame| closing_depth == frame.open_depth) {
                    if frame.name == "Sessions" {
                        in_sessions = false;
                        continue;
                    }
                    let is_session = frame.fields.contains_key("Is Session");
                    if is_session {
                        sessions.push(ParsedSession {
                            name: frame.name,
                            folder_path: frame.parent_path,
                            fields: frame.fields,
                            omitted_fields: frame.omitted_fields,
                            nonempty_arrays: frame.nonempty_arrays,
                        });
                    } else {
                        let mut path = frame.parent_path;
                        path.push(frame.name);
                        push_folder(path, &mut folders, &mut folder_paths_seen);
                    }
                }
            }
            Event::Text(text) => {
                if let Some(field) = current_field.as_mut() {
                    let decoded = unescape(&text)
                        .map_err(|_| validation_error("a field contains invalid XML escapes."))?;
                    field.text.push_str(&decoded);
                }
            }
            Event::CData(cdata) => {
                if let Some(field) = current_field.as_mut() {
                    field.text.push_str(&cdata);
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(field) = current_field.as_mut() {
                    let raw = format!("&{};", reference.as_ref());
                    let decoded = unescape(&raw).map_err(|_| {
                        validation_error("a field contains an unsupported XML entity.")
                    })?;
                    field.text.push_str(&decoded);
                }
            }
            Event::DocType(_) => {
                return Err(validation_error(
                    "DOCTYPE declarations are not supported in SecureCRT imports.",
                ));
            }
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
    }

    if !root_seen {
        return Err(validation_error("the XML file is empty."));
    }
    if xml_depth != 0 || current_field.is_some() || !key_stack.is_empty() {
        return Err(validation_error("the XML file is truncated or malformed."));
    }
    if !saw_sessions {
        return Err(validation_error(
            "the export does not contain a Sessions tree.",
        ));
    }
    if source_version.is_empty() {
        source_version = "unknown".to_string();
    }

    Ok(ParsedExport {
        source_version,
        folders,
        sessions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_xml() -> &'static str {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<VanDyke version="3.0">
  <key name="Security"><string name="Passphrase">global-secret</string></key>
  <key name="Sessions">
    <key name="Routers &amp; Switches">
      <key name="Core">
        <key name="Core-1">
          <dword name="Is Session">1</dword>
          <string name="Hostname">192.0.2.10</string>
          <string name="Protocol Name">Telnet</string>
          <dword name="Port">23</dword>
          <string name="Username">admin</string>
          <string name="Password V2">03:encrypted</string>
          <string name="Local Shell Command Pre-connect V2">03:encrypted-blob</string>
          <array name="Login Script V4"></array>
        </key>
      </key>
      <key name="Empty Folder"/>
    </key>
  </key>
</VanDyke>"#
    }

    #[test]
    fn parses_nested_folders_sessions_and_omits_credentials() {
        let parsed = parse_securecrt_xml(sample_xml()).expect("sample should parse");
        assert_eq!(parsed.source_version, "3.0");
        assert_eq!(parsed.sessions.len(), 1);
        let session = &parsed.sessions[0];
        assert_eq!(session.name, "Core-1");
        assert_eq!(session.folder_path, vec!["Routers & Switches", "Core"]);
        assert_eq!(session.field_trimmed("Hostname"), Some("192.0.2.10"));
        assert!(session.omitted_fields.contains("Password V2"));
        assert!(session
            .omitted_fields
            .contains("Local Shell Command Pre-connect V2"));
        assert!(!session.fields.contains_key("Password V2"));
        assert!(!format!("{:?}", session.fields).contains("encrypted"));
        assert!(!format!("{:?}", session.fields).contains("global-secret"));
        assert!(parsed
            .folders
            .contains(&vec!["Routers & Switches".to_string()]));
        assert!(parsed
            .folders
            .contains(&vec!["Routers & Switches".to_string(), "Core".to_string()]));
        assert!(parsed.folders.contains(&vec![
            "Routers & Switches".to_string(),
            "Empty Folder".to_string()
        ]));
    }

    #[test]
    fn rejects_malformed_or_non_securecrt_xml_without_partial_results() {
        let malformed = sample_xml().replace("</key>\n  </key>\n</VanDyke>", "</key>\n</VanDyke>");
        assert!(parse_securecrt_xml(&malformed).is_err());
        assert!(parse_securecrt_xml("<other/>").is_err());
        assert!(parse_securecrt_xml("<VanDyke version=\"3.0\"></VanDyke>").is_err());
        assert!(parse_securecrt_xml(
            "<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY y \"z\">]><VanDyke/>"
        )
        .is_err());
    }

    #[test]
    fn decodes_entities_and_splits_general_references() {
        let xml = r#"<VanDyke version="3.0"><key name="Sessions"><key name="A &amp; B"><key name="S"><dword name="Is Session">1</dword><string name="Hostname">host-1</string><string name="Description">x &lt; y &amp; z &#x41;</string></key></key></key></VanDyke>"#;
        let parsed = parse_securecrt_xml(xml).expect("entities should parse");
        assert_eq!(parsed.sessions[0].name, "S");
        assert_eq!(
            parsed.sessions[0].field_trimmed("Description"),
            Some("x < y & z A")
        );
        assert_eq!(parsed.sessions[0].folder_path, vec!["A & B"]);
    }
}
