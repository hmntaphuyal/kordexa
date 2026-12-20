use serde::Serialize;

/// Static application metadata exposed to the frontend.
///
/// This command intentionally exposes no paths, environment values or secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub tagline: &'static str,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "Kordexa",
        version: env!("CARGO_PKG_VERSION"),
        tagline: "Connect. Control. Command.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_brand_metadata() {
        let info = app_info();
        assert_eq!(info.name, "Kordexa");
        assert_eq!(info.tagline, "Connect. Control. Command.");
        assert!(!info.version.is_empty());
    }
}
