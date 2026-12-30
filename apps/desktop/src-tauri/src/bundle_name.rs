//! Leaves one app on the Mac, called Zashot, after the change of name.
//!
//! The updater keeps the file it replaces, so an updated app still sits in
//! `Better Screenshoot.app`; a DMG puts `Zashot.app` next to the old one. The first start
//! renames the file in the first case, and closes the old app and moves it to the Trash in
//! the second. Whatever fails is left as it was: both names work.
//!
//! An app from Homebrew is renamed too, together with Homebrew's record of it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::homebrew_record;

const OLD_NAME: &str = "Better Screenshoot.app";
const NEW_NAME: &str = "Zashot.app";

/// This runs before the log file is open.
static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note(text: String) {
    if let Ok(mut notes) = NOTES.lock() {
        notes.push(text);
    }
}

/// Writes down what happened, once there is a log.
pub fn log_notes() {
    if let Ok(mut notes) = NOTES.lock() {
        for text in notes.drain(..) {
            crate::app_warn!("name of the app: {text}");
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Identity {
    identifier: String,
    version: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Change {
    Rename { from: PathBuf, to: PathBuf },
    Discard(PathBuf),
}

/// The app that contains `program`, if it sits right in a folder for apps. Apps in a disk
/// image or in the temporary place macOS uses for a download do not.
fn installed_bundle(program: &Path, app_folders: &[PathBuf]) -> Option<PathBuf> {
    let macos = program.parent().filter(|dir| dir.ends_with("Contents/MacOS"))?;
    let bundle = macos.parent()?.parent()?;
    let folder = bundle.parent()?;
    app_folders.iter().any(|apps| apps == folder).then(|| bundle.to_path_buf())
}

fn is_real_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|entry| entry.is_dir())
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// What to change for the app in `bundle`, given how to read who an app is. Homebrew may
/// look after either of two apps side by side, so with it neither is discarded.
fn change_for(
    bundle: &Path,
    from_homebrew: bool,
    identity: impl Fn(&Path) -> Option<Identity>,
) -> Option<Change> {
    if !is_real_folder(bundle) {
        return None;
    }
    let old = bundle.with_file_name(OLD_NAME);
    let new = bundle.with_file_name(NEW_NAME);
    if bundle == old {
        // Something in the way, even a broken link, stays where it is.
        let free = std::fs::symlink_metadata(&new).is_err();
        return free.then_some(Change::Rename { from: old, to: new });
    }
    if from_homebrew || bundle != new || !is_real_folder(&old) {
        return None;
    }
    let (this, other) = (identity(&new)?, identity(&old)?);
    let not_newer = numbers(&other.version)? <= numbers(&this.version)?;
    (other.identifier == this.identifier && not_newer).then_some(Change::Discard(old))
}

/// Closes the app with the old name if it is running. Call it before looking for another
/// instance: this start would hand over to the old one and end.
pub fn close_old_app() {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = this_bundle().filter(|bundle| bundle.ends_with(NEW_NAME)) {
        if !macos::quit(&bundle.with_file_name(OLD_NAME)) {
            note("the old app did not close".into());
        }
    }
}

/// Renames this app or discards the old one. After a rename this process ends, and the app
/// opens again from its new place. Call it once no other instance is running.
pub fn settle() {
    #[cfg(target_os = "macos")]
    {
        let Some(bundle) = this_bundle() else {
            return;
        };
        let caskroom = Path::new(homebrew_record::CASKROOM);
        let from_homebrew = homebrew_record::has_cask(caskroom);
        match change_for(&bundle, from_homebrew, macos::identity) {
            Some(Change::Rename { from, to }) => match rename(caskroom, &from, &to, macos::open) {
                Ok(()) => std::process::exit(0),
                Err(error) => note(format!("not renamed: {error}")),
            },
            Some(Change::Discard(old)) => match macos::move_to_trash(&old) {
                Ok(()) => note("the old app is in the Trash".into()),
                Err(error) => note(format!("the old app was not removed: {error}")),
            },
            None => {}
        }
    }
}

/// The bundle that runs now. A development build has none.
#[cfg(target_os = "macos")]
fn this_bundle() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        return None;
    }
    let mut folders = vec![PathBuf::from("/Applications")];
    folders.extend(dirs::home_dir().map(|home| home.join("Applications")));
    installed_bundle(&std::env::current_exe().ok()?, &folders)
}

/// Homebrew's record goes first: if this ends halfway, the next start finishes the change.
fn rename(
    caskroom: &Path,
    from: &Path,
    to: &Path,
    open: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let record = homebrew_record::rename_app(caskroom, from, to)?;
    move_and_open(from, to, open).map_err(|error| match record.undo() {
        Ok(()) => error,
        Err(undo) => format!("{error}, and Homebrew's record could not go back: {undo}"),
    })
}

/// Puts the app back if it cannot be opened from the new place, so this start can go on.
fn move_and_open(
    from: &Path,
    to: &Path,
    open: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    std::fs::rename(from, to).map_err(|error| error.to_string())?;
    open(to).map_err(|error| match std::fs::rename(to, from) {
        Ok(()) => error,
        Err(back) => format!("{error}, and it could not go back: {back}"),
    })
}

#[cfg(target_os = "macos")]
mod macos {
    use super::Identity;

    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::{NSBundle, NSString};

    const TIME_TO_QUIT: Duration = Duration::from_secs(5);

    pub fn identity(bundle: &Path) -> Option<Identity> {
        let bundle = NSBundle::bundleWithPath(&NSString::from_str(bundle.to_str()?))?;
        let version = bundle
            .objectForInfoDictionaryKey(&NSString::from_str("CFBundleShortVersionString"))?
            .downcast::<NSString>()
            .ok()?;
        Some(Identity {
            identifier: bundle.bundleIdentifier()?.to_string(),
            version: version.to_string(),
        })
    }

    /// Asks the copies of this app that run from `bundle` to quit, as ⌘Q does. The file may
    /// be gone already. `false` if one is still running after a while.
    pub fn quit(bundle: &Path) -> bool {
        let Some(identifier) = NSBundle::mainBundle().bundleIdentifier() else {
            return true;
        };
        let running: Vec<_> = NSRunningApplication::runningApplicationsWithBundleIdentifier(&identifier)
            .iter()
            .filter(|app| {
                app.bundleURL()
                    .and_then(|url| url.path())
                    .is_some_and(|path| Path::new(&path.to_string()) == bundle)
            })
            .map(|app| app.processIdentifier())
            .collect();
        for pid in &running {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(*pid) {
                app.terminate();
            }
        }
        let deadline = Instant::now() + TIME_TO_QUIT;
        while running.iter().any(|pid| is_alive(*pid)) {
            if Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        true
    }

    fn is_alive(pid: i32) -> bool {
        extern "C" {
            fn kill(pid: i32, signal: i32) -> i32;
        }
        // Signal 0 only asks whether the process exists.
        unsafe { kill(pid, 0) == 0 }
    }

    /// `-n` because macOS may take this process for the app that was asked for.
    pub fn open(bundle: &Path) -> Result<(), String> {
        let status = Command::new("/usr/bin/open")
            .arg("-n")
            .arg(bundle)
            .arg("--args")
            .args(std::env::args_os().skip(1))
            .status()
            .map_err(|error| error.to_string())?;
        status.success().then_some(()).ok_or_else(|| format!("open ended with {status}"))
    }

    /// Without the Finder, which would ask for permission to control it.
    pub fn move_to_trash(bundle: &Path) -> Result<(), String> {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut trash = trash::TrashContext::default();
        trash.set_delete_method(DeleteMethod::NsFileManager);
        trash.delete(bundle).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Apps(PathBuf);

    impl Apps {
        fn with(names: &[&str]) -> Self {
            let folder = std::env::temp_dir().join(format!("bs-name-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&folder).unwrap();
            for name in names {
                fs::create_dir_all(folder.join(name).join("Contents/MacOS")).unwrap();
            }
            Self(folder)
        }

        fn at(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Apps {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The old app is `version` of `identifier`, and this one is 0.13.0 of `app`.
    fn old_is(identifier: &str, version: &str) -> impl Fn(&Path) -> Option<Identity> {
        let old = Identity { identifier: identifier.into(), version: version.into() };
        move |path| {
            if path.ends_with(OLD_NAME) {
                return Some(old.clone());
            }
            Some(Identity { identifier: "app".into(), version: "0.13.0".into() })
        }
    }

    #[test]
    fn an_updated_app_gets_the_new_name() {
        let apps = Apps::with(&[OLD_NAME]);
        let change = change_for(&apps.at(OLD_NAME), false, old_is("app", "0.13.0"));
        assert_eq!(change, Some(Change::Rename { from: apps.at(OLD_NAME), to: apps.at(NEW_NAME) }));
    }

    #[test]
    fn an_updated_app_does_not_replace_what_already_has_the_new_name() {
        let apps = Apps::with(&[OLD_NAME, NEW_NAME]);
        assert_eq!(change_for(&apps.at(OLD_NAME), false, old_is("app", "0.13.0")), None);
        fs::remove_dir_all(apps.at(NEW_NAME)).unwrap();
        std::os::unix::fs::symlink(apps.at("gone"), apps.at(NEW_NAME)).unwrap();
        assert_eq!(change_for(&apps.at(OLD_NAME), false, old_is("app", "0.13.0")), None);
    }

    #[test]
    fn the_old_app_next_to_the_new_one_is_discarded() {
        let apps = Apps::with(&[OLD_NAME, NEW_NAME]);
        for version in ["0.9.3", "0.12.0", "0.13.0"] {
            let change = change_for(&apps.at(NEW_NAME), false, old_is("app", version));
            assert_eq!(change, Some(Change::Discard(apps.at(OLD_NAME))), "{version}");
        }
    }

    #[test]
    fn another_app_or_a_newer_one_is_never_discarded() {
        let apps = Apps::with(&[OLD_NAME, NEW_NAME]);
        let new = apps.at(NEW_NAME);
        assert_eq!(change_for(&new, false, old_is("another", "0.12.0")), None);
        assert_eq!(change_for(&new, false, old_is("app", "0.13.1")), None);
        assert_eq!(change_for(&new, false, old_is("app", "unknown")), None);
        assert_eq!(change_for(&new, false, |_| None), None);
    }

    #[test]
    fn nothing_changes_with_only_the_new_app_or_with_a_link() {
        let apps = Apps::with(&[NEW_NAME]);
        assert_eq!(change_for(&apps.at(NEW_NAME), false, old_is("app", "0.12.0")), None);
        std::os::unix::fs::symlink(apps.at(NEW_NAME), apps.at(OLD_NAME)).unwrap();
        assert_eq!(change_for(&apps.at(NEW_NAME), false, old_is("app", "0.12.0")), None);
        assert_eq!(change_for(&apps.at(OLD_NAME), false, old_is("app", "0.12.0")), None);
    }

    #[test]
    fn an_updated_app_from_homebrew_gets_the_new_name_too() {
        let apps = Apps::with(&[OLD_NAME]);
        let change = change_for(&apps.at(OLD_NAME), true, old_is("app", "0.13.1"));
        assert_eq!(change, Some(Change::Rename { from: apps.at(OLD_NAME), to: apps.at(NEW_NAME) }));
    }

    #[test]
    fn with_homebrew_no_app_is_discarded() {
        let apps = Apps::with(&[OLD_NAME, NEW_NAME]);
        assert_eq!(change_for(&apps.at(NEW_NAME), true, old_is("app", "0.12.0")), None);
    }

    #[test]
    fn homebrew_keeps_the_old_name_if_the_app_does_not_open_with_the_new_one() {
        let apps = Apps::with(&[OLD_NAME]);
        let (old, new) = (apps.at(OLD_NAME), apps.at(NEW_NAME));
        let version = apps.at("Caskroom/zashot/0.10.2");
        fs::create_dir_all(&version).unwrap();
        fs::create_dir_all(apps.at("Caskroom/zashot/.metadata")).unwrap();
        std::os::unix::fs::symlink(&old, version.join(OLD_NAME)).unwrap();

        assert_eq!(rename(&apps.at("Caskroom"), &old, &new, |_| Err("no".into())), Err("no".into()));
        assert!(old.is_dir() && !new.exists());
        assert_eq!(fs::read_link(version.join(OLD_NAME)).unwrap(), old);

        rename(&apps.at("Caskroom"), &old, &new, |_| Ok(())).unwrap();
        assert!(new.is_dir() && !old.exists());
        assert_eq!(fs::read_link(version.join(NEW_NAME)).unwrap(), new);
    }

    #[test]
    fn only_an_app_in_a_folder_for_apps_counts_as_installed() {
        let folders = [PathBuf::from("/Applications")];
        let bundle = |program: &str| installed_bundle(Path::new(program), &folders);
        assert_eq!(
            bundle("/Applications/Zashot.app/Contents/MacOS/better-screenshoot"),
            Some("/Applications/Zashot.app".into())
        );
        assert_eq!(bundle("/Volumes/Zashot/Zashot.app/Contents/MacOS/better-screenshoot"), None);
        assert_eq!(bundle("/private/x/AppTranslocation/y/d/Zashot.app/Contents/MacOS/a"), None);
        assert_eq!(bundle("/Applications/better-screenshoot"), None);
    }

    #[test]
    fn an_app_that_does_not_open_goes_back_to_its_old_name() {
        let apps = Apps::with(&[OLD_NAME]);
        let (old, new) = (apps.at(OLD_NAME), apps.at(NEW_NAME));
        let refused = move_and_open(&old, &new, |_| Err("no".into()));
        assert_eq!(refused, Err("no".into()));
        assert!(old.is_dir() && !new.exists());
        move_and_open(&old, &new, |path| path.is_dir().then_some(()).ok_or("not there".into())).unwrap();
        assert!(new.is_dir() && !old.exists());
    }
}
