//! Copies of the user's data, taken before an update and used if the data goes missing.
//!
//! The data folder is named after the bundle id, so its name ends in `.app`. On 14 Dec 2026
//! the updater took it for the app and replaced it, history and settings included. The
//! copies live next to it, in a folder nothing can mistake for an app.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

pub const FOLDER: &str = "Better Screenshoot Backups";
pub const DATABASE: &str = "better-screenshoot.db";
pub const SETTINGS: &str = "settings.json";
const MANIFEST: &str = "backup.json";
const STATE: &str = "state.json";
/// A copy being written. It only gets its real name once it is complete.
const PARTIAL: &str = ".partial-";
const KEEP: usize = 3;
/// Larger files are not settings. Nothing the app writes comes close.
const MAX_FILE: u64 = 5 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    version: String,
    /// The database goes last: restoring it is what marks a restore as finished.
    files: Vec<String>,
}

/// What the app remembers about the copies. The ids sort by date.
#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// Newest copy that was there when the app last started with its database in place.
    #[serde(default)]
    settled: String,
    /// Newest copy there was when the user chose to start without their old data.
    #[serde(default)]
    declined: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub id: String,
    path: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// The database is there, or there is no way to tell. Leave everything alone.
    Nothing,
    /// The data vanished between the copy made for an update and the next start.
    Restore(Backup),
    /// The app had started fine since the copy, so the user may have removed the data.
    Ask(Backup),
}

/// Copies the database and the small files next to it, then drops the oldest copies.
/// Returns `None` when there is no data yet.
pub fn create(data_dir: &Path, root: &Path, version: &str) -> Result<Option<String>, String> {
    let mut names = match small_files(data_dir) {
        Ok(names) => names,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read the data folder: {error}")),
    };
    let has_database = !is_missing(&data_dir.join(DATABASE));
    if names.is_empty() && !has_database {
        return Ok(None);
    }

    private_dir(root).map_err(|error| format!("make the backup folder: {error}"))?;
    let id = format!(
        "{}-{version}",
        chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ")
    );
    let partial = root.join(format!("{PARTIAL}{id}"));
    let result = (|| {
        private_dir(&partial).map_err(|error| format!("make the copy's folder: {error}"))?;
        for name in &names {
            copy_synced(&data_dir.join(name), &partial.join(name))
                .map_err(|error| format!("copy {name}: {error}"))?;
        }
        if has_database {
            copy_database(&data_dir.join(DATABASE), &partial.join(DATABASE))
                .map_err(|error| format!("copy the database: {error}"))?;
            names.push(DATABASE.into());
        }
        let manifest = serde_json::to_vec_pretty(&Manifest {
            version: version.into(),
            files: names,
        })
        .map_err(|error| error.to_string())?;
        fs::write(partial.join(MANIFEST), manifest)
            .and_then(|()| File::open(partial.join(MANIFEST))?.sync_all())
            .map_err(|error| format!("write the manifest: {error}"))?;
        fs::rename(&partial, root.join(&id)).map_err(|error| format!("finish the copy: {error}"))
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&partial);
        return Err(error);
    }
    prune(root, &id);
    Ok(Some(id))
}

/// Decides what to do with the copies when the app starts.
pub fn decide(data_dir: &Path, root: &Path) -> Decision {
    let state = read_state(root);
    if !is_missing(&data_dir.join(DATABASE)) {
        if let Some(newest) = list(root).first().filter(|newest| newest.id > state.settled) {
            write_state(
                root,
                &State {
                    settled: newest.id.clone(),
                    ..state
                },
            );
        }
        return Decision::Nothing;
    }
    let Some(backup) = list(root)
        .into_iter()
        .find(|backup| is_sound(&backup.path.join(DATABASE)))
    else {
        return Decision::Nothing;
    };
    if backup.id <= state.declined {
        Decision::Nothing
    } else if backup.id <= state.settled {
        Decision::Ask(backup)
    } else {
        Decision::Restore(backup)
    }
}

/// Puts the copy back. Files that exist are left as they are, whatever is in them.
///
/// With the settings in place only the database was lost, and the other files that are
/// missing were removed by the app itself. Bringing one back would undo that: the saved
/// macOS shortcuts, for one, would be applied again.
pub fn restore(data_dir: &Path, backup: &Backup) -> io::Result<Vec<String>> {
    fs::create_dir_all(data_dir)?;
    // What a lost database left behind would be applied to the restored one and break it.
    for suffix in ["-wal", "-shm", "-journal"] {
        let leftover = data_dir.join(format!("{DATABASE}{suffix}"));
        if leftover.exists() {
            fs::rename(
                &leftover,
                data_dir.join(format!("{DATABASE}{suffix}.before-{}", backup.id)),
            )?;
        }
    }
    let everything = is_missing(&data_dir.join(SETTINGS));
    let mut restored = Vec::new();
    for name in read_manifest(&backup.path)?.files {
        let target = data_dir.join(&name);
        if !is_missing(&target) || !(everything || name == DATABASE) {
            continue;
        }
        let temporary = data_dir.join(format!(".{name}.restoring"));
        copy_synced(&backup.path.join(&name), &temporary)?;
        // Unlike a rename, a link never replaces a file that appeared in the meantime.
        let linked = fs::hard_link(&temporary, &target);
        let _ = fs::remove_file(&temporary);
        match linked {
            Ok(()) => restored.push(name),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Ok(restored)
}

/// The user prefers to start empty. The copies stay, but nobody asks about them again.
pub fn decline(root: &Path, backup: &Backup) {
    write_state(
        root,
        &State {
            declined: backup.id.clone(),
            ..read_state(root)
        },
    );
}

/// The settings saved in a copy, to speak the user's language when theirs are gone.
pub fn settings_file(backup: &Backup) -> PathBuf {
    backup.path.join(SETTINGS)
}

/// Only "not found" counts as missing: a file that cannot be read is still the user's.
fn is_missing(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(error) if error.kind() == ErrorKind::NotFound)
}

fn small_files(data_dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(data_dir)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !metadata.is_file() || name.starts_with('.') || name.starts_with(DATABASE) {
            continue;
        }
        if metadata.len() > MAX_FILE {
            crate::app_warn!("backup: skipped a file of {} bytes", metadata.len());
            continue;
        }
        names.push(name);
    }
    names.sort();
    Ok(names)
}

/// A consistent copy, even while the app is writing to the database.
fn copy_database(from: &Path, to: &Path) -> Result<(), String> {
    let source = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|error| error.to_string())?;
    source
        .busy_timeout(Duration::from_secs(10))
        .map_err(|error| error.to_string())?;
    source
        .execute("VACUUM INTO ?1", [to.to_str().ok_or("path is not text")?])
        .map_err(|error| error.to_string())?;
    if !is_sound(to) {
        return Err("the copy does not pass SQLite's check".into());
    }
    File::open(to)
        .and_then(|file| file.sync_all())
        .map_err(|error| error.to_string())
}

fn is_sound(database: &Path) -> bool {
    Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|connection| {
            connection.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))
        })
        .is_ok_and(|result| result == "ok")
}

fn copy_synced(from: &Path, to: &Path) -> io::Result<()> {
    let mut target = File::create(to)?;
    io::copy(&mut File::open(from)?, &mut target)?;
    target.sync_all()
}

/// The history names the user's files, so other accounts on the Mac stay out.
fn private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Complete copies, newest first.
fn list(root: &Path) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut backups: Vec<Backup> = entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            let path = entry.path();
            (!id.starts_with('.') && read_manifest(&path).is_ok()).then_some(Backup { id, path })
        })
        .collect();
    backups.sort_by(|a, b| b.id.cmp(&a.id));
    backups
}

/// Keeps the last few copies, and the newest one that has a database if that is older.
fn prune(root: &Path, just_made: &str) {
    let backups = list(root);
    let with_database = backups
        .iter()
        .find(|backup| backup.path.join(DATABASE).exists())
        .cloned();
    for backup in backups.iter().skip(KEEP) {
        if backup.id != just_made && Some(backup) != with_database.as_ref() {
            let _ = fs::remove_dir_all(&backup.path);
        }
    }
    // Copies cut short by a crash.
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(PARTIAL) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn read_manifest(backup: &Path) -> io::Result<Manifest> {
    let manifest: Manifest = serde_json::from_slice(&fs::read(backup.join(MANIFEST))?)?;
    // The names become paths in the data folder.
    if manifest
        .files
        .iter()
        .any(|name| name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']))
    {
        return Err(io::Error::new(ErrorKind::InvalidData, "bad file name"));
    }
    Ok(manifest)
}

fn read_state(root: &Path) -> State {
    fs::read(root.join(STATE))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

fn write_state(root: &Path, state: &State) {
    let written = serde_json::to_vec(state)
        .map_err(io::Error::from)
        .and_then(|data| fs::write(root.join(STATE), data));
    if let Err(error) = written {
        crate::app_warn!("backup: could not save the state: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folders {
        base: PathBuf,
        data: PathBuf,
        root: PathBuf,
    }

    impl Folders {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!("bs-backup-{}", uuid::Uuid::new_v4()));
            let data = base.join("com.example.test.app");
            fs::create_dir_all(&data).unwrap();
            let root = base.join(FOLDER);
            Self { base, data, root }
        }

        fn fill(&self, rows: &[&str]) {
            let connection = Connection::open(self.data.join(DATABASE)).unwrap();
            connection
                .execute_batch("CREATE TABLE IF NOT EXISTS t(v TEXT)")
                .unwrap();
            for row in rows {
                connection.execute("INSERT INTO t VALUES (?1)", [row]).unwrap();
            }
            fs::write(self.data.join("settings.json"), "{\"locale\":\"es\"}").unwrap();
        }

        fn rows(&self) -> Vec<String> {
            let connection = Connection::open(self.data.join(DATABASE)).unwrap();
            let mut statement = connection.prepare("SELECT v FROM t ORDER BY v").unwrap();
            let rows = statement.query_map([], |row| row.get(0)).unwrap();
            rows.map(Result::unwrap).collect()
        }

        fn backup(&self) -> String {
            // Ids carry milliseconds.
            std::thread::sleep(Duration::from_millis(3));
            create(&self.data, &self.root, "1.0.0").unwrap().unwrap()
        }

        fn lose_everything(&self) {
            fs::remove_dir_all(&self.data).unwrap();
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn data_lost_in_an_update_comes_back() {
        let folders = Folders::new();
        folders.fill(&["a", "b"]);
        let id = folders.backup();
        // What the updater did: a bundle where the data was.
        folders.lose_everything();
        fs::create_dir_all(folders.data.join("Contents/MacOS")).unwrap();

        let Decision::Restore(backup) = decide(&folders.data, &folders.root) else {
            panic!("should restore");
        };
        assert_eq!(backup.id, id);
        restore(&folders.data, &backup).unwrap();
        assert_eq!(folders.rows(), ["a", "b"]);
        assert!(folders.data.join("settings.json").exists());
        assert!(folders.data.join("Contents/MacOS").exists());
        assert_eq!(decide(&folders.data, &folders.root), Decision::Nothing);
    }

    #[test]
    fn the_copy_includes_what_is_still_in_the_write_ahead_log() {
        let folders = Folders::new();
        folders.fill(&[]);
        let open = Connection::open(folders.data.join(DATABASE)).unwrap();
        open.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; INSERT INTO t VALUES ('wal');",
        )
        .unwrap();
        // And an unfinished change must stay out.
        open.execute_batch("BEGIN; INSERT INTO t VALUES ('unfinished');")
            .unwrap();
        folders.backup();
        open.execute_batch("ROLLBACK").unwrap();
        drop(open);
        folders.lose_everything();

        let Decision::Restore(backup) = decide(&folders.data, &folders.root) else {
            panic!("should restore");
        };
        restore(&folders.data, &backup).unwrap();
        assert_eq!(folders.rows(), ["wal"]);
    }

    #[test]
    fn existing_files_are_never_replaced() {
        let folders = Folders::new();
        folders.fill(&["old"]);
        folders.backup();
        let backup = list(&folders.root).remove(0);

        fs::write(folders.data.join("settings.json"), "mine").unwrap();
        assert_eq!(decide(&folders.data, &folders.root), Decision::Nothing);
        folders.fill(&["new"]);
        fs::write(folders.data.join("settings.json"), "mine").unwrap();
        assert!(restore(&folders.data, &backup).unwrap().is_empty());
        assert_eq!(folders.rows(), ["new", "old"]);
        assert_eq!(
            fs::read_to_string(folders.data.join("settings.json")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn losing_only_the_database_brings_back_only_the_database() {
        let folders = Folders::new();
        folders.fill(&["a"]);
        let removed_by_the_app = folders.data.join("system-screenshot-shortcuts-backup.json");
        fs::write(&removed_by_the_app, "{}").unwrap();
        folders.backup();
        let backup = list(&folders.root).remove(0);
        fs::remove_file(&removed_by_the_app).unwrap();
        fs::remove_file(folders.data.join(DATABASE)).unwrap();

        assert_eq!(restore(&folders.data, &backup).unwrap(), [DATABASE]);
        assert!(!removed_by_the_app.exists());
    }

    #[test]
    fn data_removed_later_is_not_restored_without_asking() {
        let folders = Folders::new();
        folders.fill(&["a"]);
        folders.backup();
        // The update went well and the app started.
        assert_eq!(decide(&folders.data, &folders.root), Decision::Nothing);
        folders.lose_everything();

        let Decision::Ask(backup) = decide(&folders.data, &folders.root) else {
            panic!("should ask");
        };
        decline(&folders.root, &backup);
        assert_eq!(decide(&folders.data, &folders.root), Decision::Nothing);

        // New data, new copy: that one counts again.
        fs::create_dir_all(&folders.data).unwrap();
        folders.fill(&["b"]);
        folders.backup();
        folders.lose_everything();
        assert!(matches!(
            decide(&folders.data, &folders.root),
            Decision::Restore(_)
        ));
    }

    #[test]
    fn a_damaged_copy_is_passed_over() {
        let folders = Folders::new();
        folders.fill(&["good"]);
        let good = folders.backup();
        let damaged = folders.backup();
        fs::write(folders.root.join(&damaged).join(DATABASE), "not a database").unwrap();
        folders.lose_everything();

        let Decision::Restore(backup) = decide(&folders.data, &folders.root) else {
            panic!("should restore");
        };
        assert_eq!(backup.id, good);
    }

    #[test]
    fn leftovers_of_the_lost_database_are_set_aside() {
        let folders = Folders::new();
        folders.fill(&["a"]);
        folders.backup();
        fs::remove_file(folders.data.join(DATABASE)).unwrap();
        fs::write(folders.data.join(format!("{DATABASE}-wal")), "stale").unwrap();

        let Decision::Restore(backup) = decide(&folders.data, &folders.root) else {
            panic!("should restore");
        };
        restore(&folders.data, &backup).unwrap();
        assert_eq!(folders.rows(), ["a"]);
        let kept = folders
            .data
            .join(format!("{DATABASE}-wal.before-{}", backup.id));
        assert_eq!(fs::read_to_string(kept).unwrap(), "stale");
    }

    #[test]
    fn only_the_last_copies_stay_and_one_has_the_database() {
        let folders = Folders::new();
        folders.fill(&["a"]);
        let with_database = folders.backup();
        fs::remove_file(folders.data.join(DATABASE)).unwrap();
        fs::create_dir_all(folders.root.join(".partial-old")).unwrap();
        let mut made: Vec<String> = (0..5).map(|_| folders.backup()).collect();

        let mut expected = made.split_off(2);
        expected.reverse();
        expected.push(with_database);
        let left: Vec<String> = list(&folders.root).into_iter().map(|b| b.id).collect();
        assert_eq!(left, expected);
        assert!(!folders.root.join(".partial-old").exists());
    }

    #[test]
    fn a_failed_copy_is_an_error_and_leaves_nothing_behind() {
        let folders = Folders::new();
        fs::write(folders.data.join(DATABASE), "this is not a database at all").unwrap();
        assert!(create(&folders.data, &folders.root, "1.0.0").is_err());
        assert_eq!(fs::read_dir(&folders.root).unwrap().count(), 0);
        // Nowhere to write.
        folders.fill_over();
        fs::remove_dir_all(&folders.root).unwrap();
        fs::write(&folders.root, "a file").unwrap();
        assert!(create(&folders.data, &folders.root, "1.0.0").is_err());
    }

    impl Folders {
        fn fill_over(&self) {
            fs::remove_file(self.data.join(DATABASE)).unwrap();
            self.fill(&["a"]);
        }
    }

    #[test]
    fn no_data_means_no_copy() {
        let folders = Folders::new();
        assert_eq!(create(&folders.data, &folders.root, "1").unwrap(), None);
        folders.lose_everything();
        assert_eq!(create(&folders.data, &folders.root, "1").unwrap(), None);
        assert_eq!(decide(&folders.data, &folders.root), Decision::Nothing);
    }

    #[test]
    fn a_manifest_cannot_point_outside_the_data_folder() {
        let folders = Folders::new();
        folders.fill(&["a"]);
        let id = folders.backup();
        fs::write(
            folders.root.join(&id).join(MANIFEST),
            r#"{"version":"1","files":["../evil"]}"#,
        )
        .unwrap();
        assert!(list(&folders.root).is_empty());
    }
}
