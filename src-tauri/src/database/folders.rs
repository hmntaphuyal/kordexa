use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::AppError;
use crate::models::{Folder, FolderDeleteResult};
use crate::validation::ValidatedFolderInput;

const FOLDER_COLUMNS: &str = "id, name, parent_id, created_at, updated_at, scope, sync_group_id";

fn row_to_folder(row: &Row<'_>) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: row.get(0)?,
        name: row.get(1)?,
        parent_id: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        scope: row.get(5)?,
        sync_group_id: row.get(6)?,
    })
}

pub fn list_folders(connection: &Connection) -> Result<Vec<Folder>, AppError> {
    let mut statement = connection.prepare(&format!(
        "SELECT {FOLDER_COLUMNS} FROM folders ORDER BY name COLLATE NOCASE, id"
    ))?;
    let rows = statement.query_map([], row_to_folder)?;
    let mut folders = Vec::new();
    for row in rows {
        folders.push(row?);
    }
    Ok(folders)
}

pub fn get_folder(connection: &Connection, id: &str) -> Result<Folder, AppError> {
    connection
        .query_row(
            &format!("SELECT {FOLDER_COLUMNS} FROM folders WHERE id = ?1"),
            params![id],
            row_to_folder,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("The selected folder no longer exists.".to_string()))
}

pub fn folder_exists(connection: &Connection, id: &str) -> Result<bool, AppError> {
    let exists: Option<i64> = connection
        .query_row("SELECT 1 FROM folders WHERE id = ?1", params![id], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(exists.is_some())
}

pub fn ensure_folder_exists(connection: &Connection, id: Option<&str>) -> Result<(), AppError> {
    if let Some(folder_id) = id {
        if !folder_exists(connection, folder_id)? {
            return Err(AppError::NotFound(
                "The selected folder no longer exists.".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn create_folder(
    connection: &Connection,
    id: &str,
    input: &ValidatedFolderInput,
) -> Result<Folder, AppError> {
    ensure_folder_exists(connection, input.parent_id.as_deref())?;
    connection.execute(
        "INSERT INTO folders (id, name, parent_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![id, input.name, input.parent_id],
    )?;
    get_folder(connection, id)
}

pub fn update_folder(
    connection: &mut Connection,
    id: &str,
    input: &ValidatedFolderInput,
) -> Result<Folder, AppError> {
    let transaction = connection.transaction()?;
    get_folder(&transaction, id)?;

    if let Some(parent_id) = input.parent_id.as_deref() {
        if parent_id == id {
            return Err(AppError::Validation(
                "A folder cannot be its own parent.".to_string(),
            ));
        }
        if !folder_exists(&transaction, parent_id)? {
            return Err(AppError::NotFound(
                "The selected parent folder no longer exists.".to_string(),
            ));
        }
        let mut cursor = Some(parent_id.to_string());
        let mut visited = 0usize;
        while let Some(current) = cursor {
            if current == id {
                return Err(AppError::Validation(
                    "A folder cannot be moved inside itself or one of its subfolders.".to_string(),
                ));
            }
            visited += 1;
            if visited > 10_000 {
                return Err(AppError::Database(
                    "Folder hierarchy contains an invalid cycle.".to_string(),
                ));
            }
            cursor = transaction
                .query_row(
                    "SELECT parent_id FROM folders WHERE id = ?1",
                    params![current],
                    |row| row.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
        }
    }

    transaction.execute(
        "UPDATE folders
         SET name = ?1, parent_id = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3",
        params![input.name, input.parent_id, id],
    )?;
    let updated = get_folder(&transaction, id)?;
    transaction.commit()?;
    Ok(updated)
}

/// Deletes a folder without losing its contents.
///
/// Policy: child folders and sessions directly inside the deleted folder are
/// promoted to the deleted folder's parent (or to the root when it had no
/// parent). Descendants keep their own folder relationships. Promotion and
/// deletion happen in one transaction.
pub fn delete_folder(
    connection: &mut Connection,
    id: &str,
) -> Result<FolderDeleteResult, AppError> {
    let transaction = connection.transaction()?;
    let folder = get_folder(&transaction, id)?;
    let target_parent = folder.parent_id.clone();

    let mut moved_folder_ids = Vec::new();
    {
        let mut statement = transaction.prepare(
            "SELECT id FROM folders WHERE parent_id = ?1 ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map(params![id], |row| row.get::<_, String>(0))?;
        for row in rows {
            moved_folder_ids.push(row?);
        }
    }

    let mut moved_session_ids = Vec::new();
    {
        let mut statement = transaction.prepare(
            "SELECT id FROM sessions WHERE folder_id = ?1 ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map(params![id], |row| row.get::<_, String>(0))?;
        for row in rows {
            moved_session_ids.push(row?);
        }
    }

    transaction.execute(
        "UPDATE folders
         SET parent_id = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE parent_id = ?2",
        params![target_parent, id],
    )?;
    transaction.execute(
        "UPDATE sessions
         SET folder_id = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE folder_id = ?2",
        params![target_parent, id],
    )?;
    transaction.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
    transaction.commit()?;

    Ok(FolderDeleteResult {
        deleted_folder_id: id.to_string(),
        moved_folder_ids,
        moved_session_ids,
        new_parent_id: target_parent,
    })
}
