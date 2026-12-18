//! Looks after the data folder before anything else opens it, and says so when something
//! is wrong: an app that quits in silence looks broken and leaves nothing to go on.

use std::fs::{self, OpenOptions};
use std::path::Path;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use serde::Deserialize;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Wry};

use crate::data_backup::{self, Decision};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Texts {
    restore_title: String,
    restore_message: String,
    restore_confirm: String,
    restore_decline: String,
    restore_failed_title: String,
    restore_failed_message: String,
    read_only_title: String,
    read_only_message: String,
    settings_title: String,
    settings_message: String,
    failed_title: String,
    failed_message: String,
}

#[derive(Deserialize)]
struct LocaleFile {
    startup: Texts,
}

/// Runs while the app is being built, before there is a window that could create a new
/// database. It goes after the single-instance plugin, so a second copy never gets here.
pub fn init() -> TauriPlugin<Wry> {
    Builder::new("startup-check")
        .setup(|app, _| {
            if let Ok(dir) = app.path().app_log_dir() {
                crate::app_log::init(dir);
            }
            log_panics();
            crate::app_trace!("started, version {}", app.package_info().version);
            if let (Ok(data_dir), Ok(base)) = (app.path().app_data_dir(), app.path().data_dir()) {
                let root = base.join(data_backup::FOLDER);
                bring_back_lost_data(&data_dir, &root);
                if let Err(error) = check_writable(&data_dir) {
                    crate::app_warn!("the data folder cannot be written: {error}");
                    let texts = texts(&locale(&data_dir.join(data_backup::SETTINGS)));
                    tell(&texts.read_only_title, &texts.read_only_message);
                }
            }
            Ok(())
        })
        .build()
}

fn bring_back_lost_data(data_dir: &Path, root: &Path) {
    let (backup, ask) = match data_backup::decide(data_dir, root) {
        Decision::Nothing => return,
        Decision::Restore(backup) => (backup, false),
        Decision::Ask(backup) => (backup, true),
    };
    let texts = texts(&locale(&data_backup::settings_file(&backup)));
    if ask {
        crate::app_warn!("no database, but there is a copy: {}", backup.id);
        let answer = MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title(&texts.restore_title)
            .set_description(&texts.restore_message)
            .set_buttons(MessageButtons::OkCancelCustom(
                texts.restore_confirm.clone(),
                texts.restore_decline.clone(),
            ))
            .show();
        match answer {
            MessageDialogResult::Ok => {}
            MessageDialogResult::Custom(label) if label == texts.restore_confirm => {}
            _ => {
                crate::app_trace!("the user starts without the copy");
                data_backup::decline(root, &backup);
                return;
            }
        }
    }
    match data_backup::restore(data_dir, &backup) {
        Ok(files) => {
            crate::app_warn!("data was missing, restored {} from {}", files.join(", "), backup.id);
            crate::startup_window::note_notice();
        }
        Err(error) => {
            crate::app_warn!("data is missing and {} was not restored: {error}", backup.id);
            tell(&texts.restore_failed_title, &texts.restore_failed_message);
        }
    }
}

/// Tries it, because permissions do not tell the whole story on macOS.
fn check_writable(data_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(data_dir)?;
    for name in [data_backup::SETTINGS, data_backup::DATABASE] {
        let path = data_dir.join(name);
        if path.exists() {
            OpenOptions::new().append(true).open(path)?;
        }
    }
    let probe = data_dir.join(".write-check");
    fs::write(&probe, "")?;
    fs::remove_file(probe)
}

/// The settings could not be read. Keeps them under another name, since the next change
/// in the app writes the file again, and tells the user.
pub fn keep_unreadable_settings(path: &Path) {
    let kept = path.with_file_name("settings.unreadable.json");
    if let Err(error) = fs::copy(path, kept) {
        crate::app_warn!("the unreadable settings were not kept: {error}");
    }
    let texts = texts(&system_locale());
    // From another thread, so the app goes on starting behind the message.
    std::thread::spawn(move || tell(&texts.settings_title, &texts.settings_message));
}

/// Last resort, when the app cannot start at all.
pub fn report_failed_start(error: &dyn std::fmt::Display) {
    crate::app_warn!("could not start: {error}");
    let texts = texts(&system_locale());
    tell(&texts.failed_title, &texts.failed_message);
}

fn tell(title: &str, message: &str) {
    crate::startup_window::note_notice();
    MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(message)
        .set_buttons(MessageButtons::Ok)
        .show();
}

fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        crate::app_warn!("{panic}");
        previous(panic);
    }));
}

fn texts(locale: &str) -> Texts {
    let source = match locale {
        "es" => include_str!("../locales/es.json"),
        "fr" => include_str!("../locales/fr.json"),
        "de" => include_str!("../locales/de.json"),
        "pt" => include_str!("../locales/pt.json"),
        "it" => include_str!("../locales/it.json"),
        _ => include_str!("../locales/en.json"),
    };
    serde_json::from_str::<LocaleFile>(source)
        .expect("startup locale JSON must parse")
        .startup
}

/// The language in a settings file, or the one of the system.
fn locale(settings: &Path) -> String {
    fs::read(settings)
        .ok()
        .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        .and_then(|settings| settings.get("locale")?.as_str().map(String::from))
        .unwrap_or_else(system_locale)
}

fn system_locale() -> String {
    #[cfg(target_os = "macos")]
    let language = objc2_foundation::NSLocale::preferredLanguages()
        .firstObject()
        .map(|language| language.to_string());
    #[cfg(not(target_os = "macos"))]
    let language = std::env::var("LANG").ok();
    language
        .and_then(|language| language.get(..2).map(str::to_lowercase))
        .unwrap_or_else(|| "en".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_the_startup_texts() {
        for locale in ["en", "es", "fr", "de", "pt", "it", "unknown"] {
            assert!(!texts(locale).read_only_message.is_empty());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_without_write_access_is_noticed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("bs-start-{}", uuid::Uuid::new_v4()));
        assert!(check_writable(&dir).is_ok());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        let settings = dir.join("settings.json");
        fs::write(&settings, "{}").unwrap();
        fs::set_permissions(&settings, fs::Permissions::from_mode(0o444)).unwrap();
        assert!(check_writable(&dir).is_err());
        fs::remove_file(&settings).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        assert!(check_writable(&dir).is_err());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
}
