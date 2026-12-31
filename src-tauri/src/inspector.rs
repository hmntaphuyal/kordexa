//! Native Rust input/data-type detector for network engineers and ISP operators.
//!
//! Classifies text typed into the Notes / Send commands bar (MAC addresses,
//! IPv4/CIDR, IPv6, optical power readings, VLANs/interfaces, CLI commands,
//! URLs, multi-line scripts) and provides safe color tokens and normalized MAC
//! formatting hints for Huawei/ZTE/Cisco/Nokia OLTs.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedInput {
    pub kind: String,
    pub label: String,
    /// CSS semantic color token name (`mac`, `address`, `interface`, `up`, `warning`, `error`, `protocol`, `speed`).
    pub color: String,
    pub hint: Option<String>,
    /// Normalized alternative value (for example Huawei dot-notation MAC `487b.6bfb.313d`).
    pub normalized: Option<String>,
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_mac_hex(input: &str) -> Option<String> {
    let trimmed = input.trim();
    // 48:7b:6b:fb:31:3d or 48-7b-6b-fb-31-3d
    if trimmed.len() == 17 {
        let sep = trimmed.as_bytes()[2];
        if (sep == b':' || sep == b'-') && trimmed.split(sep as char).count() == 6 {
            let parts: Vec<&str> = trimmed.split(sep as char).collect();
            if parts.iter().all(|p| p.len() == 2 && is_hex(p)) {
                return Some(parts.concat().to_ascii_lowercase());
            }
        }
    }
    // 487b.6bfb.313d or 487b-6bfb-313d
    if trimmed.len() == 14 {
        let sep = trimmed.as_bytes()[4];
        if (sep == b'.' || sep == b'-') && trimmed.split(sep as char).count() == 3 {
            let parts: Vec<&str> = trimmed.split(sep as char).collect();
            if parts.iter().all(|p| p.len() == 4 && is_hex(p)) {
                return Some(parts.concat().to_ascii_lowercase());
            }
        }
    }
    // Raw 12 hex chars: 487b6bfb313d
    if trimmed.len() == 12 && is_hex(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }
    None
}

fn format_mac_huawei(hex12: &str) -> String {
    format!("{}-{}-{}", &hex12[0..4], &hex12[4..8], &hex12[8..12])
}

fn format_mac_cisco(hex12: &str) -> String {
    format!("{}.{}.{}", &hex12[0..4], &hex12[4..8], &hex12[8..12])
}

fn format_mac_colon(hex12: &str) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        &hex12[0..2],
        &hex12[2..4],
        &hex12[4..6],
        &hex12[6..8],
        &hex12[8..10],
        &hex12[10..12]
    )
}

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.parse::<u8>().is_ok())
}

fn parse_optical_dbm(s: &str) -> Option<f32> {
    let lower = s.trim().to_ascii_lowercase();
    let num = lower.strip_suffix("dbm")?.trim();
    num.parse::<f32>().ok()
}

pub fn detect_input_type(raw: &str) -> Option<DetectedInput> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.contains('\n') {
        let lines = trimmed.lines().filter(|l| !l.trim().is_empty()).count();
        return Some(DetectedInput {
            kind: "script".to_string(),
            label: format!("CLI Script · {lines} lines"),
            color: "protocol".to_string(),
            hint: Some("Multi-line command sequence".to_string()),
            normalized: None,
        });
    }

    if let Some(hex12) = parse_mac_hex(trimmed) {
        let colon = format_mac_colon(&hex12);
        let huawei = format_mac_huawei(&hex12);
        let cisco = format_mac_cisco(&hex12);
        let alt = if trimmed.eq_ignore_ascii_case(&colon) {
            huawei
        } else if trimmed.eq_ignore_ascii_case(&huawei) {
            cisco
        } else {
            colon
        };
        return Some(DetectedInput {
            kind: "mac".to_string(),
            label: "MAC".to_string(),
            color: "mac".to_string(),
            hint: Some(format!("Alt: {alt}")),
            normalized: Some(alt),
        });
    }

    if let Some((ip, prefix)) = trimmed.split_once('/') {
        if is_ipv4(ip) {
            if let Ok(bits) = prefix.parse::<u8>() {
                if bits <= 32 {
                    return Some(DetectedInput {
                        kind: "cidr".to_string(),
                        label: "CIDR".to_string(),
                        color: "address".to_string(),
                        hint: Some(format!("IPv4 subnet /{bits}")),
                        normalized: None,
                    });
                }
            }
        }
    }

    if is_ipv4(trimmed) {
        return Some(DetectedInput {
            kind: "ipv4".to_string(),
            label: "IPv4".to_string(),
            color: "address".to_string(),
            hint: None,
            normalized: None,
        });
    }

    if trimmed.contains(':') && trimmed.parse::<std::net::Ipv6Addr>().is_ok() {
        return Some(DetectedInput {
            kind: "ipv6".to_string(),
            label: "IPv6".to_string(),
            color: "address".to_string(),
            hint: None,
            normalized: None,
        });
    }

    if let Some(dbm) = parse_optical_dbm(trimmed) {
        let (color, label, hint) = if dbm >= -25.0 {
            ("up", "RX Good", "Optical signal within normal range")
        } else if dbm >= -28.0 {
            ("warning", "RX Marginal", "Optical signal is getting weak")
        } else {
            (
                "error",
                "RX Weak / Alarm",
                "Check fiber attenuation / splice",
            )
        };
        return Some(DetectedInput {
            kind: "optical".to_string(),
            label: format!("{label} ({dbm:.2} dBm)"),
            color: color.to_string(),
            hint: Some(hint.to_string()),
            normalized: None,
        });
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(DetectedInput {
            kind: "url".to_string(),
            label: "URL".to_string(),
            color: "address".to_string(),
            hint: None,
            normalized: None,
        });
    }

    if lower.starts_with("vlan")
        || lower.starts_with("gpon")
        || lower.starts_with("ge")
        || lower.starts_with("xge")
        || lower.starts_with("eth")
        || lower.starts_with("port-channel")
    {
        return Some(DetectedInput {
            kind: "interface".to_string(),
            label: "Interface / VLAN".to_string(),
            color: "interface".to_string(),
            hint: None,
            normalized: None,
        });
    }

    let first_word = lower.split_whitespace().next().unwrap_or("");
    if matches!(
        first_word,
        "display"
            | "show"
            | "config"
            | "configure"
            | "enable"
            | "interface"
            | "ont"
            | "ping"
            | "traceroute"
            | "tracert"
            | "undo"
            | "no"
            | "save"
            | "write"
            | "quit"
            | "exit"
            | "reboot"
            | "reset"
    ) {
        return Some(DetectedInput {
            kind: "cli".to_string(),
            label: "CLI Command".to_string(),
            color: "up".to_string(),
            hint: None,
            normalized: None,
        });
    }

    Some(DetectedInput {
        kind: "text".to_string(),
        label: format!("Text ({} chars)", trimmed.chars().count()),
        color: "speed".to_string(),
        hint: None,
        normalized: None,
    })
}

#[tauri::command]
pub fn detect_input_type_cmd(text: String) -> Option<DetectedInput> {
    detect_input_type(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_mac_and_converts_format() {
        let detected = detect_input_type("48:7b:6b:fb:31:3d").expect("mac");
        assert_eq!(detected.kind, "mac");
        assert_eq!(detected.color, "mac");
        assert_eq!(detected.normalized.as_deref(), Some("487b-6bfb-313d"));
    }

    #[test]
    fn detects_ipv4_cidr_optical_and_cli() {
        assert_eq!(detect_input_type("172.26.23.115").unwrap().kind, "ipv4");
        assert_eq!(detect_input_type("10.0.0.0/24").unwrap().kind, "cidr");
        assert_eq!(detect_input_type("-18.4 dBm").unwrap().color, "up");
        assert_eq!(detect_input_type("-26.5 dBm").unwrap().color, "warning");
        assert_eq!(detect_input_type("-30.2 dBm").unwrap().color, "error");
        assert_eq!(
            detect_input_type("display ont info 0 all").unwrap().kind,
            "cli"
        );
        assert_eq!(detect_input_type("a\nb").unwrap().kind, "script");
    }
}
