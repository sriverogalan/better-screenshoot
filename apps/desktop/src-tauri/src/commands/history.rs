use std::path::PathBuf;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HistoryRecord {
    pub id: String,
    pub file_path: String,
    pub width: i64,
    pub height: i64,
    pub created_at: String,
    pub tags: String,
    pub favorite: bool,
    /// When the file last changed, in milliseconds. The view adds it to the image URL so
    /// an edited capture is not served from cache. Zero means the file is gone.
    pub version: u64,
}

fn file_version(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Columns the app expects, in the order `SELECT`s read them.
const COLUMNS: &str = "id, file_path, width, height, created_at, tags, favorite";

fn db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("better-screenshoot.db"))
}

/// Creates the table and adds any column an older database is missing.
///
/// Users upgrading from a previous version keep their history: `ALTER TABLE` adds the
/// new column instead of recreating the table, which would drop every row.
pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS captures (
            id TEXT PRIMARY KEY,
            file_path TEXT NOT NULL,
            width INTEGER NOT NULL,
            height INTEGER NOT NULL,
            created_at TEXT NOT NULL,
            tags TEXT NOT NULL DEFAULT '[]',
            favorite INTEGER NOT NULL DEFAULT 0
        )",
        [],
    )
    .map_err(|e| e.to_string())?;

    let existing: Vec<String> = {
        let mut stmt = conn
            .prepare("PRAGMA table_info(captures)")
            .map_err(|e| e.to_string())?;
        let names = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?;
        names
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    if !existing.iter().any(|name| name == "favorite") {
        conn.execute(
            "ALTER TABLE captures ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| e.to_string())?;
    }
    if !existing.iter().any(|name| name == "tags") {
        conn.execute(
            "ALTER TABLE captures ADD COLUMN tags TEXT NOT NULL DEFAULT '[]'",
            [],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn with_connection<F, T>(app: &AppHandle, f: F) -> Result<T, String>
where
    F: FnOnce(&Connection) -> Result<T, String>,
{
    let path = db_path(app)?;
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    ensure_schema(&conn)?;
    f(&conn)
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryRecord> {
    let file_path: String = row.get(1)?;
    Ok(HistoryRecord {
        id: row.get(0)?,
        version: file_version(&file_path),
        file_path,
        width: row.get(2)?,
        height: row.get(3)?,
        created_at: row.get(4)?,
        tags: row.get(5)?,
        favorite: row.get::<_, i64>(6)? != 0,
    })
}

pub(crate) fn insert_record_with_conn(
    conn: &Connection,
    id: &str,
    file_path: &str,
    width: u32,
    height: u32,
    created_at: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO captures (id, file_path, width, height, created_at, tags, favorite) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        params![id, file_path, width as i64, height as i64, created_at, "[]"],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryFilter {
    All,
    Favorites,
}

/// History rows, newest first, optionally narrowed by a search term.
///
/// The term matches the file name, the date and the tags, so searching "factura" finds a
/// capture whose tag is `factura` and searching "2026-12" finds that month.
///
/// Order is always newest first: the view groups rows by day, so surfacing favourites at
/// the top would scatter them across that grouping.
pub(crate) fn get_history_with_conn(
    conn: &Connection,
    limit: u32,
    query: Option<&str>,
    filter: HistoryFilter,
) -> Result<Vec<HistoryRecord>, String> {
    let term = query.map(str::trim).filter(|value| !value.is_empty());
    let pattern = term.map(|value| format!("%{}%", value.to_lowercase()));

    let sql = format!(
        "SELECT {COLUMNS} FROM captures
         WHERE (?1 IS NULL
                OR lower(file_path) LIKE ?1
                OR lower(created_at) LIKE ?1
                OR lower(tags) LIKE ?1)
           AND (?2 = 0 OR favorite = 1)
         ORDER BY created_at DESC
         LIMIT ?3"
    );

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![
                pattern,
                if filter == HistoryFilter::Favorites {
                    1
                } else {
                    0
                },
                limit as i64
            ],
            row_to_record,
        )
        .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// The edited image replaced the file; cropping may have changed its size.
pub fn update_dimensions(app: &AppHandle, id: &str, width: u32, height: u32) -> Result<(), String> {
    with_connection(app, |conn| {
        conn.execute(
            "UPDATE captures SET width = ?1, height = ?2 WHERE id = ?3",
            params![width as i64, height as i64, id],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    })
}

pub async fn insert_record(
    app: &AppHandle,
    id: &str,
    file_path: &str,
    width: u32,
    height: u32,
    created_at: &str,
) -> Result<(), String> {
    with_connection(app, |conn| {
        insert_record_with_conn(conn, id, file_path, width, height, created_at)
    })
}

#[tauri::command]
pub async fn get_history(
    app: AppHandle,
    limit: Option<u32>,
    query: Option<String>,
    favorites_only: Option<bool>,
) -> Result<Vec<HistoryRecord>, String> {
    let limit = limit.unwrap_or(500);
    let filter = if favorites_only.unwrap_or(false) {
        HistoryFilter::Favorites
    } else {
        HistoryFilter::All
    };
    let records = with_connection(&app, |conn| {
        get_history_with_conn(conn, limit, query.as_deref(), filter)
    })?;
    allow_previews(&app, &records);
    Ok(records)
}

/// The webview may only read images under the home folder. Captures can be anywhere: the
/// save folder is the user's choice, and it may be on another disk.
fn allow_previews(app: &AppHandle, records: &[HistoryRecord]) {
    let scope = app.asset_protocol_scope();
    for record in records {
        let path = std::path::Path::new(&record.file_path);
        if let Some(folder) = path.parent().filter(|_| !scope.is_allowed(path)) {
            let _ = scope.allow_directory(folder, false);
        }
    }
}

pub fn get_record_by_id(app: &AppHandle, id: &str) -> Result<HistoryRecord, String> {
    with_connection(app, |conn| {
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM captures WHERE id = ?1"),
            params![id],
            row_to_record,
        )
        .map_err(|e| e.to_string())
    })
}

/// Marks or unmarks a capture as a favourite.
#[tauri::command]
pub async fn set_capture_favorite(
    app: AppHandle,
    id: String,
    favorite: bool,
) -> Result<(), String> {
    with_connection(&app, |conn| {
        conn.execute(
            "UPDATE captures SET favorite = ?1 WHERE id = ?2",
            params![if favorite { 1 } else { 0 }, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

/// Replaces the tags of a capture. Blank entries and duplicates are dropped.
#[tauri::command]
pub async fn set_capture_tags(app: AppHandle, id: String, tags: Vec<String>) -> Result<(), String> {
    let normalized = normalize_tags(tags);
    let encoded = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;

    with_connection(&app, |conn| {
        conn.execute(
            "UPDATE captures SET tags = ?1 WHERE id = ?2",
            params![encoded, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

/// Tags as they should be stored: trimmed, lowercased, without blanks or duplicates.
pub(crate) fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_lowercase();
        if tag.is_empty() || result.contains(&tag) {
            continue;
        }
        result.push(tag);
    }
    result
}

/// Every tag in use, so the UI can suggest them instead of asking the user to retype.
#[tauri::command]
pub async fn list_tags(app: AppHandle) -> Result<Vec<String>, String> {
    with_connection(&app, |conn| {
        let mut stmt = conn
            .prepare("SELECT tags FROM captures")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;

        let mut tags: Vec<String> = Vec::new();
        for row in rows {
            let encoded = row.map_err(|e| e.to_string())?;
            let parsed: Vec<String> = serde_json::from_str(&encoded).unwrap_or_default();
            for tag in parsed {
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
        }
        tags.sort();
        Ok(tags)
    })
}

/// Deleting is one click, so it has to be recoverable: the file goes to the Trash.
fn move_to_trash(file: &std::path::Path) -> Result<(), String> {
    if !file.exists() {
        return Ok(());
    }
    #[allow(unused_mut)]
    let mut trash = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // The default method scripts Finder, which asks the user for permission.
        trash.set_delete_method(DeleteMethod::NsFileManager);
    }
    // Some volumes have no Trash.
    trash
        .delete(file)
        .or_else(|_| std::fs::remove_file(file))
        .map_err(|error| error.to_string())
}

pub fn delete_record_if_exists(app: &AppHandle, id: &str) -> Result<(), String> {
    let file_path = with_connection(app, |conn| {
        let result = conn.query_row(
            "SELECT file_path FROM captures WHERE id = ?1",
            params![id],
            |row| row.get::<_, String>(0),
        );

        match result {
            Ok(path) => {
                conn.execute("DELETE FROM captures WHERE id = ?1", params![id])
                    .map_err(|e| e.to_string())?;
                Ok(Some(path))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    })?;

    if let Some(path) = file_path {
        move_to_trash(&PathBuf::from(path))?;
    }

    Ok(())
}

#[tauri::command]
pub async fn delete_history_item(app: AppHandle, id: String) -> Result<(), String> {
    delete_record_if_exists(&app, &id)?;
    let _ = app.emit("history-changed", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn setup_in_memory() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        conn
    }

    fn seed(conn: &Connection, id: &str, path: &str, created_at: &str) {
        insert_record_with_conn(conn, id, path, 100, 100, created_at).unwrap();
    }

    #[test]
    fn insert_and_fetch_round_trip() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/tmp/cap.png", "2026-01-01T00:00:00Z");
        let rows = get_history_with_conn(&conn, 10, None, HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "id1");
        assert!(!rows[0].favorite);
    }

    #[test]
    fn history_is_ordered_newest_first() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/a.png", "2026-01-01T00:00:00Z");
        seed(&conn, "id2", "/b.png", "2026-01-02T00:00:00Z");
        seed(&conn, "id3", "/c.png", "2026-01-03T00:00:00Z");
        let rows = get_history_with_conn(&conn, 10, None, HistoryFilter::All).unwrap();
        assert_eq!(rows[0].id, "id3");
    }

    #[test]
    fn limit_is_respected() {
        let conn = setup_in_memory();
        for i in 0..5u32 {
            seed(
                &conn,
                &format!("id{i}"),
                "/f.png",
                &format!("2026-01-0{}T00:00:00Z", i + 1),
            );
        }
        let rows = get_history_with_conn(&conn, 3, None, HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn search_matches_the_file_name() {
        let conn = setup_in_memory();
        seed(
            &conn,
            "id1",
            "/shoots/factura-enero.png",
            "2026-01-01T00:00:00Z",
        );
        seed(&conn, "id2", "/shoots/otra.png", "2026-01-02T00:00:00Z");

        let rows = get_history_with_conn(&conn, 10, Some("factura"), HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "id1");
    }

    #[test]
    fn search_is_case_insensitive() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/shoots/FACTURA.png", "2026-01-01T00:00:00Z");
        let rows = get_history_with_conn(&conn, 10, Some("factura"), HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn search_matches_the_date() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/a.png", "2026-03-15T10:00:00Z");
        seed(&conn, "id2", "/b.png", "2026-04-01T10:00:00Z");

        let rows = get_history_with_conn(&conn, 10, Some("2026-03"), HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "id1");
    }

    #[test]
    fn search_matches_tags() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/a.png", "2026-01-01T00:00:00Z");
        conn.execute(
            "UPDATE captures SET tags = ?1 WHERE id = 'id1'",
            params![serde_json::to_string(&vec!["factura"]).unwrap()],
        )
        .unwrap();

        let rows = get_history_with_conn(&conn, 10, Some("factura"), HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn a_blank_search_term_returns_everything() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/a.png", "2026-01-01T00:00:00Z");
        seed(&conn, "id2", "/b.png", "2026-01-02T00:00:00Z");

        let rows = get_history_with_conn(&conn, 10, Some("   "), HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn favourites_can_be_toggled_and_filtered() {
        let conn = setup_in_memory();
        seed(&conn, "id1", "/a.png", "2026-01-01T00:00:00Z");
        seed(&conn, "id2", "/b.png", "2026-01-02T00:00:00Z");

        conn.execute("UPDATE captures SET favorite = 1 WHERE id = 'id1'", [])
            .unwrap();

        let favourites = get_history_with_conn(&conn, 10, None, HistoryFilter::Favorites).unwrap();
        assert_eq!(favourites.len(), 1);
        assert_eq!(favourites[0].id, "id1");
        assert!(favourites[0].favorite);
    }

    #[test]
    fn favourites_do_not_break_the_newest_first_order() {
        // The view groups rows by day, so a favourite must stay in its own day.
        let conn = setup_in_memory();
        seed(&conn, "old", "/a.png", "2026-01-01T00:00:00Z");
        seed(&conn, "new", "/b.png", "2026-06-01T00:00:00Z");
        conn.execute("UPDATE captures SET favorite = 1 WHERE id = 'old'", [])
            .unwrap();

        let rows = get_history_with_conn(&conn, 10, None, HistoryFilter::All).unwrap();
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[1].id, "old");
    }

    #[test]
    fn normalize_tags_trims_lowercases_and_dedupes() {
        let tags = normalize_tags(vec![
            "  Factura ".into(),
            "factura".into(),
            "".into(),
            "   ".into(),
            "Trabajo".into(),
        ]);
        assert_eq!(tags, vec!["factura", "trabajo"]);
    }

    #[test]
    fn ensure_schema_adds_the_favorite_column_to_an_old_database() {
        let conn = Connection::open_in_memory().unwrap();
        // A database created by the previous version: no favourite column.
        conn.execute(
            "CREATE TABLE captures (
                id TEXT PRIMARY KEY,
                file_path TEXT NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                tags TEXT NOT NULL DEFAULT '[]'
            )",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO captures VALUES ('old', '/x.png', 10, 10, '2026-01-01T00:00:00Z', '[]')",
            [],
        )
        .unwrap();

        ensure_schema(&conn).unwrap();

        // The existing row survives and reads back with the new column defaulted.
        let rows = get_history_with_conn(&conn, 10, None, HistoryFilter::All).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "old");
        assert!(!rows[0].favorite);
    }

    #[test]
    fn ensure_schema_is_idempotent() {
        let conn = setup_in_memory();
        ensure_schema(&conn).unwrap();
        ensure_schema(&conn).unwrap();
        seed(&conn, "id1", "/a.png", "2026-01-01T00:00:00Z");
        assert_eq!(
            get_history_with_conn(&conn, 10, None, HistoryFilter::All)
                .unwrap()
                .len(),
            1
        );
    }
}

/// Migrations for the SQL plugin.
///
/// Only the initial table lives here. Later columns are added by [`ensure_schema`],
/// which is idempotent: SQLite has no `ADD COLUMN IF NOT EXISTS`, so a migration would
/// fail on a database that already has the column.
pub fn migrations() -> Vec<tauri_plugin_sql::Migration> {
    use tauri_plugin_sql::{Migration, MigrationKind};
    vec![Migration {
        version: 1,
        description: "create captures table",
        sql: "CREATE TABLE IF NOT EXISTS captures (
            id TEXT PRIMARY KEY,
            file_path TEXT NOT NULL,
            width INTEGER NOT NULL,
            height INTEGER NOT NULL,
            created_at TEXT NOT NULL,
            tags TEXT NOT NULL DEFAULT '[]'
        );",
        kind: MigrationKind::Up,
    }]
}
