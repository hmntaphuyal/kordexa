use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;
use crate::models::{AppSettings, AppSettingsPatch};
use crate::validation::validate_settings_patch;

pub fn get_settings(connection: &Connection) -> Result<AppSettings, AppError> {
    let theme: Option<String> = connection
        .query_row(
            "SELECT value FROM settings WHERE key = 'theme'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let font_size: Option<String> = connection
        .query_row(
            "SELECT value FROM settings WHERE key = 'terminal_font_size'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let ui_scale: Option<String> = connection
        .query_row(
            "SELECT value FROM settings WHERE key = 'ui_scale'",
            [],
            |row| row.get(0),
        )
        .optional()?;

    let terminal_font_size = match font_size {
        Some(value) => Some(value.parse::<u32>().map_err(|_| {
            AppError::Database("Stored terminal font size setting is invalid.".to_string())
        })?),
        None => None,
    };
    let ui_scale = match ui_scale {
        Some(value) => Some(value.parse::<u32>().map_err(|_| {
            AppError::Database("Stored display scale setting is invalid.".to_string())
        })?),
        None => None,
    };

    Ok(AppSettings {
        theme,
        terminal_font_size,
        ui_scale,
    })
}

pub fn update_settings(
    connection: &mut Connection,
    patch: &AppSettingsPatch,
) -> Result<AppSettings, AppError> {
    let (theme, font_size, ui_scale) = validate_settings_patch(patch)?;
    let transaction = connection.transaction()?;

    let upsert = "INSERT INTO settings (key, value, updated_at)
                  VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                  ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at = excluded.updated_at";

    if let Some(theme) = theme {
        transaction.execute(upsert, params!["theme", theme])?;
    }
    if let Some(font_size) = font_size {
        transaction.execute(upsert, params!["terminal_font_size", font_size.to_string()])?;
    }
    if let Some(ui_scale) = ui_scale {
        transaction.execute(upsert, params!["ui_scale", ui_scale.to_string()])?;
    }

    let settings = get_settings(&transaction)?;
    transaction.commit()?;
    Ok(settings)
}
