//! Keeps Homebrew's record in step when the app changes its own name.
//!
//! Homebrew writes down the file it installed. If that file is gone, or another one already
//! has the new name, `brew upgrade` and `brew uninstall` fail. After this they find
//! `Zashot.app`, as if they had installed it.

use std::fs;
use std::path::{Path, PathBuf};

pub const CASKROOM: &str = "/opt/homebrew/Caskroom";
/// Homebrew moves the first one to the second when it next updates its list of apps, and
/// leaves a link behind.
const CASKS: [&str; 2] = ["better-screenshoot", "zashot"];

/// What was changed, to put it back if the app cannot be renamed after all.
#[derive(Debug, Default)]
pub struct Changes {
    /// Each file with the text it had.
    files: Vec<(PathBuf, String)>,
    /// The old link, where it led, and the new link.
    links: Vec<(PathBuf, PathBuf, PathBuf)>,
}

impl Changes {
    pub fn undo(self) -> Result<(), String> {
        let mut failed = Vec::new();
        for (link, target, new_link) in self.links {
            let _ = fs::remove_file(&new_link);
            if let Err(error) = std::os::unix::fs::symlink(&target, &link) {
                failed.push(format!("{}: {error}", link.display()));
            }
        }
        for (file, text) in self.files {
            failed.extend(replace(&file, &text).err());
        }
        failed.is_empty().then_some(()).ok_or_else(|| failed.join(", "))
    }
}

pub fn has_cask(caskroom: &Path) -> bool {
    CASKS.iter().any(|cask| caskroom.join(cask).exists())
}

/// Makes the record say that `from` is `to`. Does nothing if Homebrew did not install `from`.
/// With an error the record is as it was, and the app must keep its name.
pub fn rename_app(caskroom: &Path, from: &Path, to: &Path) -> Result<Changes, String> {
    let mut changes = Changes::default();
    for cask in CASKS.iter().map(|cask| caskroom.join(cask)).filter(|cask| is_real_folder(cask)) {
        if let Err(error) = rename_in_cask(&cask, from, to, &mut changes) {
            return Err(match changes.undo() {
                Ok(()) => error,
                Err(undo) => format!("{error}, and Homebrew's record could not go back: {undo}"),
            });
        }
    }
    Ok(changes)
}

fn rename_in_cask(cask: &Path, from: &Path, to: &Path, changes: &mut Changes) -> Result<(), String> {
    let (old_name, new_name) = (name_of(from)?, name_of(to)?);
    let records = record_files(&cask.join(".metadata"))?;
    let mut old_links = Vec::new();
    let mut knows_new_app = false;
    for version in entries(cask)?.into_iter().filter(|path| is_real_folder(path)) {
        if version.extension().is_some_and(|extension| extension == "upgrading") {
            return Err("Homebrew is upgrading the app".into());
        }
        match fs::read_link(version.join(old_name)) {
            Ok(target) if target == from => old_links.push(version.clone()),
            // Homebrew looks after a copy in another folder.
            Ok(_) => return Ok(()),
            Err(_) => {}
        }
        knows_new_app |= fs::read_link(version.join(new_name)).is_ok_and(|target| target == to);
    }

    let mut to_change = Vec::new();
    for file in records {
        let text = fs::read_to_string(&file).map_err(|error| describe(&file, error))?;
        if text.contains(old_name) {
            to_change.push((file, text));
        }
    }
    if old_links.is_empty() && !knows_new_app {
        return if to_change.is_empty() {
            Ok(())
        } else {
            Err("Homebrew's record is not the expected one".into())
        };
    }

    for (file, text) in to_change {
        replace(&file, &text.replace(old_name, new_name))?;
        changes.files.push((file, text));
    }
    for version in old_links {
        let (link, new_link) = (version.join(old_name), version.join(new_name));
        std::os::unix::fs::symlink(to, &new_link).map_err(|error| describe(&new_link, error))?;
        if let Err(error) = fs::remove_file(&link) {
            let _ = fs::remove_file(&new_link);
            return Err(describe(&link, error));
        }
        changes.links.push((link, from.to_path_buf(), new_link));
    }
    Ok(())
}

/// The receipt, and the copy of the cask that Homebrew keeps for each version.
fn record_files(metadata: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = vec![metadata.join("INSTALL_RECEIPT.json")];
    for version in entries(metadata)?.into_iter().filter(|path| is_real_folder(path)) {
        for time in entries(&version)?.into_iter().filter(|path| is_real_folder(path)) {
            let casks = time.join("Casks");
            if is_real_folder(&casks) {
                files.extend(entries(&casks)?);
            }
        }
    }
    files.retain(|file| fs::symlink_metadata(file).is_ok_and(|entry| entry.is_file()));
    Ok(files)
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fs::read_dir(folder)
        .and_then(|list| list.map(|entry| entry.map(|entry| entry.path())).collect())
        .map_err(|error| describe(folder, error))
}

/// In one step, so that Homebrew never finds half a file.
fn replace(file: &Path, text: &str) -> Result<(), String> {
    let new = file.with_extension("zashot-new");
    fs::write(&new, text)
        .and_then(|()| fs::set_permissions(&new, fs::metadata(file)?.permissions()))
        .and_then(|()| fs::rename(&new, file))
        .map_err(|error| {
            let _ = fs::remove_file(&new);
            describe(file, error)
        })
}

fn is_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|entry| entry.is_dir())
}

fn name_of(bundle: &Path) -> Result<&str, String> {
    bundle.file_name().and_then(|name| name.to_str()).ok_or_else(|| "the app has no name".into())
}

fn describe(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    const OLD_APP: &str = "/Applications/Better Screenshoot.app";
    const NEW_APP: &str = "/Applications/Zashot.app";
    const RECEIPT: &str = r#"{"uninstall_artifacts":[{"app":["Better Screenshoot.app"]},{"args":["-cr","{{appdir}}/Better Screenshoot.app"]}],"path":"Casks/better-screenshoot.rb"}"#;
    const RUBY_CASK: &str = "cask \"better-screenshoot\" do\n  app \"Better Screenshoot.app\"\nend\n";

    struct Caskroom(PathBuf);

    impl Caskroom {
        /// What Homebrew leaves after installing version 0.10.2 of `cask`.
        fn with(cask: &str, app: &str) -> Self {
            let root = std::env::temp_dir().join(format!("bs-brew-{}", uuid::Uuid::new_v4()));
            let casks = root.join(cask).join(".metadata/0.10.2/20261227115036.927/Casks");
            fs::create_dir_all(&casks).unwrap();
            fs::create_dir_all(root.join(cask).join("0.10.2")).unwrap();
            fs::write(casks.join(format!("{cask}.rb")), RUBY_CASK).unwrap();
            fs::write(root.join(cask).join(".metadata/INSTALL_RECEIPT.json"), RECEIPT).unwrap();
            symlink(app, root.join(cask).join("0.10.2/Better Screenshoot.app")).unwrap();
            Self(root)
        }

        fn rename(&self) -> Result<Changes, String> {
            rename_app(&self.0, Path::new(OLD_APP), Path::new(NEW_APP))
        }

        /// Every file and link with what it holds.
        fn all(&self) -> Vec<(String, String)> {
            fn walk(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
                for path in entries(folder).unwrap() {
                    let name = path.strip_prefix(root).unwrap().display().to_string();
                    if let Ok(target) = fs::read_link(&path) {
                        found.push((name, target.display().to_string()));
                    } else if path.is_dir() {
                        walk(&path, root, found);
                    } else {
                        found.push((name, fs::read_to_string(&path).unwrap()));
                    }
                }
            }
            let mut found = Vec::new();
            walk(&self.0, &self.0, &mut found);
            found.sort();
            found
        }
    }

    impl Drop for Caskroom {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn homebrew_finds_the_app_under_its_new_name() {
        for cask in CASKS {
            let brew = Caskroom::with(cask, OLD_APP);
            brew.rename().unwrap();
            let all = brew.all();
            assert!(all.iter().all(|(name, text)| !format!("{name}{text}").contains("Better Screenshoot")));
            assert!(all.contains(&(format!("{cask}/0.10.2/Zashot.app"), NEW_APP.into())));
            // The name of the cask is for Homebrew to change.
            assert!(all.iter().any(|(_, text)| text.contains("Casks/better-screenshoot.rb")));
            assert_eq!(all.len(), 3);
        }
    }

    #[test]
    fn a_cask_that_homebrew_moved_is_changed_once() {
        let brew = Caskroom::with("zashot", OLD_APP);
        symlink("zashot", brew.0.join("better-screenshoot")).unwrap();
        assert_eq!(brew.rename().unwrap().links.len(), 1);
    }

    #[test]
    fn it_can_go_back_and_be_repeated() {
        let brew = Caskroom::with("zashot", OLD_APP);
        let before = brew.all();
        brew.rename().unwrap().undo().unwrap();
        assert_eq!(brew.all(), before);

        brew.rename().unwrap();
        let after = brew.all();
        // The app closed before it changed its own name: the next start finds this.
        brew.rename().unwrap();
        assert_eq!(brew.all(), after);
    }

    #[test]
    fn a_change_cut_in_half_is_finished() {
        let brew = Caskroom::with("zashot", OLD_APP);
        let receipt = brew.0.join("zashot/.metadata/INSTALL_RECEIPT.json");
        fs::write(&receipt, RECEIPT.replace("Better Screenshoot.app", "Zashot.app")).unwrap();
        brew.rename().unwrap();
        assert!(brew.all().iter().all(|(name, text)| !format!("{name}{text}").contains("Better Screenshoot")));
    }

    #[test]
    fn a_copy_homebrew_did_not_install_is_free_to_change() {
        let brew = Caskroom::with("zashot", "/Users/someone/Applications/Better Screenshoot.app");
        let before = brew.all();
        assert!(brew.rename().is_ok());
        assert_eq!(brew.all(), before);
        assert!(rename_app(Path::new("/nowhere"), Path::new(OLD_APP), Path::new(NEW_APP)).is_ok());
    }

    #[test]
    fn an_unknown_record_or_an_upgrade_in_progress_stops_the_change() {
        let brew = Caskroom::with("zashot", OLD_APP);
        fs::create_dir(brew.0.join("zashot/0.10.2.upgrading")).unwrap();
        let before = brew.all();
        assert!(brew.rename().is_err());
        assert_eq!(brew.all(), before);

        let brew = Caskroom::with("zashot", OLD_APP);
        fs::remove_file(brew.0.join("zashot/0.10.2/Better Screenshoot.app")).unwrap();
        let before = brew.all();
        assert!(brew.rename().is_err());
        assert_eq!(brew.all(), before);
    }

    #[test]
    fn a_record_that_cannot_be_written_stays_whole() {
        let brew = Caskroom::with("zashot", OLD_APP);
        let version = brew.0.join("zashot/0.10.2");
        let before = brew.all();
        fs::set_permissions(&version, fs::Permissions::from_mode(0o555)).unwrap();
        let result = brew.rename();
        fs::set_permissions(&version, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert_eq!(brew.all(), before);
    }
}
