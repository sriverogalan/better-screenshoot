//! What has to be true before an update may replace anything.
//!
//! The updater replaces "the app", but for a program that does not run from
//! `Name.app/Contents/MacOS` it takes the folder the program is in, whatever else is there.
//! A copy of the program kept in the data folder was enough to lose the user's history.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::data_backup;
use crate::errors::app_error;

/// Checks the place and saves a copy of the data. The update is installed only if this works.
#[tauri::command]
pub async fn prepare_update(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || prepare(&app))
        .await
        .map_err(|error| {
            crate::app_warn!("update refused: the preparation stopped: {error}");
            app_error("updateBackupFailed")
        })?
}

fn prepare(app: &AppHandle) -> Result<(), String> {
    let paths = app.path();
    let folders = [
        paths.app_data_dir(),
        paths.app_config_dir(),
        paths.app_local_data_dir(),
        paths.data_dir().map(|dir| dir.join(data_backup::FOLDER)),
    ];
    let [data_dir, _, _, backups] = &folders;
    let (Ok(data_dir), Ok(backups)) = (data_dir, backups) else {
        crate::app_warn!("update refused: the data folder is unknown");
        return Err(app_error("updateBackupFailed"));
    };

    // Elsewhere an installer replaces files it knows about, not a folder.
    if cfg!(target_os = "macos") {
        let protected: Vec<&Path> = folders.iter().flatten().map(PathBuf::as_path).collect();
        let target = tauri::utils::platform::current_exe()
            .map_err(|error| format!("the running program is unknown: {error}"))
            .and_then(|program| bundle_to_replace(&program, &protected));
        if let Err(reason) = target {
            crate::app_warn!("update refused: {reason}");
            return Err(app_error("updateUnsafeLocation"));
        }
    }

    let version = app.package_info().version.to_string();
    match data_backup::create(data_dir, backups, &version) {
        Ok(Some(id)) => crate::app_trace!("update: data saved as {id}"),
        Ok(None) => crate::app_trace!("update: no data to save yet"),
        Err(reason) => {
            crate::app_warn!("update refused: no backup: {reason}");
            return Err(app_error("updateBackupFailed"));
        }
    }
    Ok(())
}

/// The bundle the updater will replace, if that is the app and nothing but the app.
fn bundle_to_replace(program: &Path, protected: &[&Path]) -> Result<PathBuf, String> {
    let bundle = program
        .parent()
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(|dir| dir.parent()?.parent())
        .filter(|bundle| bundle.extension().is_some_and(|extension| extension == "app"))
        .ok_or("the running program is not inside an app bundle")?;
    if !bundle.join("Contents/Info.plist").is_file() || !program.is_file() {
        return Err("the app is no longer where it was started".into());
    }
    for folder in protected {
        if is_same_or_inside(bundle, folder) || is_same_or_inside(folder, bundle) {
            return Err("the app and its data share a folder".into());
        }
    }
    Ok(bundle.to_path_buf())
}

/// Compares the folders themselves, not their names: case, links and aliases do not matter.
fn is_same_or_inside(path: &Path, folder: &Path) -> bool {
    let Ok(folder) = same_file_id(folder) else {
        return false;
    };
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .ancestors()
        .any(|ancestor| same_file_id(ancestor).is_ok_and(|id| id == folder))
}

#[cfg(unix)]
fn same_file_id(path: &Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).map(|metadata| (metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn same_file_id(path: &Path) -> std::io::Result<PathBuf> {
    path.canonicalize()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;

    struct Place(PathBuf);

    impl Place {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("bs-guard-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }

        fn bundle(&self, at: &str) -> PathBuf {
            let contents = self.0.join(at).join("Contents");
            fs::create_dir_all(contents.join("MacOS")).unwrap();
            fs::write(contents.join("Info.plist"), "").unwrap();
            fs::write(contents.join("MacOS/better-screenshoot"), "").unwrap();
            contents.join("MacOS/better-screenshoot")
        }

        fn data(&self) -> PathBuf {
            let data = self.0.join("Support/com.example.test.app");
            fs::create_dir_all(&data).unwrap();
            data
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_installed_app_can_be_replaced() {
        let place = Place::new();
        let program = place.bundle("Applications/Better Screenshoot.app");
        assert_eq!(
            bundle_to_replace(&program, &[&place.data()]).unwrap(),
            place.0.join("Applications/Better Screenshoot.app")
        );
        // The data folder may not exist yet.
        assert!(bundle_to_replace(&program, &[&place.0.join("nothing")]).is_ok());
    }

    #[test]
    fn a_program_kept_in_the_data_folder_is_refused() {
        let place = Place::new();
        let data = place.data();
        // The layout that lost the data in December 2026.
        let program = data.join("better-screenshoot-0.7.0");
        fs::write(&program, "").unwrap();
        assert!(bundle_to_replace(&program, &[&data]).is_err());
    }

    #[test]
    fn the_data_folder_is_refused_even_if_it_is_a_bundle() {
        let place = Place::new();
        let data = place.data();
        let program = place.bundle("Support/com.example.test.app");
        assert!(bundle_to_replace(&program, &[&data]).is_err());
        let inside = place.bundle("Support/com.example.test.app/copies/Better.app");
        assert!(bundle_to_replace(&inside, &[&data]).is_err());
        // Under another name.
        std::os::unix::fs::symlink(&data, place.0.join("Other.app")).unwrap();
        let aliased = place.0.join("Other.app/Contents/MacOS/better-screenshoot");
        assert!(bundle_to_replace(&aliased, &[&data]).is_err());
    }

    #[test]
    fn data_inside_the_bundle_is_refused() {
        let place = Place::new();
        let program = place.bundle("Better.app");
        let data = place.0.join("Better.app/Contents/Data");
        fs::create_dir_all(&data).unwrap();
        assert!(bundle_to_replace(&program, &[&data]).is_err());
    }

    #[test]
    fn a_loose_program_or_a_moved_app_is_refused() {
        let place = Place::new();
        let loose = place.0.join("target/release/better-screenshoot");
        fs::create_dir_all(loose.parent().unwrap()).unwrap();
        fs::write(&loose, "").unwrap();
        assert!(bundle_to_replace(&loose, &[]).is_err());

        let program = place.bundle("Better.app");
        fs::rename(place.0.join("Better.app"), place.0.join("Moved.app")).unwrap();
        assert!(bundle_to_replace(&program, &[]).is_err());
    }
}
