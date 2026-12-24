use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{AppSettings, AppSettingsPatch};
use crate::validation::{normalize_theme_value, validate_settings_patch};

fn read_setting(connection: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?)
}

fn parse_u32_setting(value: Option<String>, label: &str) -> Result<Option<u32>, AppError> {
    match value {
        Some(value) => Ok(Some(value.parse::<u32>().map_err(|_| {
            AppError::Database(format!("Stored {label} setting is invalid."))
        })?)),
        None => Ok(None),
    }
}

fn parse_bool_setting(value: Option<String>, label: &str) -> Result<Option<bool>, AppError> {
    match value.as_deref() {
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(_) => Err(AppError::Database(format!(
            "Stored {label} setting is invalid."
        ))),
        None => Ok(None),
    }
}

fn parse_line_height_setting(value: Option<String>) -> Result<Option<f64>, AppError> {
    match value {
        Some(value) => {
            let parsed = value.parse::<f64>().map_err(|_| {
                AppError::Database("Stored terminal line height setting is invalid.".to_string())
            })?;
            if !parsed.is_finite() {
                return Err(AppError::Database(
                    "Stored terminal line height setting is invalid.".to_string(),
                ));
            }
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}

pub fn get_settings(connection: &Connection) -> Result<AppSettings, AppError> {
    let theme = read_setting(connection, "theme")?
        .and_then(|value| normalize_theme_value(&value).map(str::to_string));
    let terminal_font_size = parse_u32_setting(
        read_setting(connection, "terminal_font_size")?,
        "terminal font size",
    )?;
    let ui_scale = parse_u32_setting(read_setting(connection, "ui_scale")?, "display scale")?;
    let terminal_font_family = read_setting(connection, "terminal_font_family")?.map(|value| {
        if crate::validation::ALLOWED_TERMINAL_FONT_FAMILIES.contains(&value.as_str()) {
            value
        } else {
            // Unknown persisted values fall back to the safe default stack.
            "system".to_string()
        }
    });
    let terminal_font_weight = parse_u32_setting(
        read_setting(connection, "terminal_font_weight")?,
        "terminal font weight",
    )?;
    let terminal_line_height =
        parse_line_height_setting(read_setting(connection, "terminal_line_height")?)?;
    let terminal_ligatures = parse_bool_setting(
        read_setting(connection, "terminal_ligatures")?,
        "terminal ligatures",
    )?;
    let semantic_highlighting = parse_bool_setting(
        read_setting(connection, "semantic_highlighting")?,
        "semantic highlighting",
    )?;
    let automatic_update_checks = parse_bool_setting(
        read_setting(connection, "automatic_update_checks")?,
        "automatic update checks",
    )?;

    Ok(AppSettings {
        theme,
        terminal_font_size,
        ui_scale,
        terminal_font_family,
        terminal_font_weight,
        terminal_line_height,
        terminal_ligatures,
        semantic_highlighting,
        automatic_update_checks,
    })
}

pub fn update_settings(
    connection: &mut Connection,
    patch: &AppSettingsPatch,
) -> Result<AppSettings, AppError> {
    let validated = validate_settings_patch(patch)?;
    let transaction = connection.transaction()?;

    let upsert = "INSERT INTO settings (key, value, updated_at)
                  VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                  ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at = excluded.updated_at";

    if let Some(theme) = validated.theme {
        transaction.execute(upsert, params!["theme", theme])?;
    }
    if let Some(font_size) = validated.terminal_font_size {
        transaction.execute(upsert, params!["terminal_font_size", font_size.to_string()])?;
    }
    if let Some(ui_scale) = validated.ui_scale {
        transaction.execute(upsert, params!["ui_scale", ui_scale.to_string()])?;
    }
    if let Some(family) = validated.terminal_font_family {
        transaction.execute(upsert, params!["terminal_font_family", family])?;
    }
    if let Some(weight) = validated.terminal_font_weight {
        transaction.execute(upsert, params!["terminal_font_weight", weight.to_string()])?;
    }
    if let Some(line_height) = validated.terminal_line_height {
        transaction.execute(
            upsert,
            params!["terminal_line_height", format!("{line_height:.2}")],
        )?;
    }
    if let Some(ligatures) = validated.terminal_ligatures {
        transaction.execute(upsert, params!["terminal_ligatures", ligatures.to_string()])?;
    }
    if let Some(highlighting) = validated.semantic_highlighting {
        transaction.execute(
            upsert,
            params!["semantic_highlighting", highlighting.to_string()],
        )?;
    }
    if let Some(automatic) = validated.automatic_update_checks {
        transaction.execute(
            upsert,
            params!["automatic_update_checks", automatic.to_string()],
        )?;
    }

    let settings = get_settings(&transaction)?;
    transaction.commit()?;
    Ok(settings)
}
