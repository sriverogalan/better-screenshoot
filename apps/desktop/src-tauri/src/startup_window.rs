//! Whether the library window opens when the app starts.
//!
//! A start at login should leave the app in the menu bar. The window still opens when
//! there is something to see: an unfinished setup, a missing permission, a new version or
//! a notice about the user's data.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};

/// Passed by the login item, so a start at login can be told from the user opening the app.
pub const AUTOSTART_ARG: &str = "--autostart";
/// Names the login item's file. It is the name the app had until 0.12: with a new one, the
/// item of everyone who turned it on would stay on disk and the setting could not remove it.
pub const LOGIN_ITEM: &str = "Better Screenshoot";
/// Holds the version that ran last, to notice the first start after an update.
const LAST_VERSION_FILE: &str = "last-version";

static NOTICE_PENDING: AtomicBool = AtomicBool::new(false);

/// Something at start told the user about their data or settings, and the window
/// is where they can look into it.
pub fn note_notice() {
    NOTICE_PENDING.store(true, Ordering::SeqCst);
}

pub fn started_at_login(args: &[String]) -> bool {
    args.iter().any(|arg| arg == AUTOSTART_ARG)
}

#[derive(Debug, Clone, Copy)]
pub struct Start {
    pub at_login: bool,
    pub setup_finished: bool,
    pub new_version: bool,
    pub notice_pending: bool,
    /// A link asked for a capture and opened the app to take it.
    pub for_capture: bool,
}

/// `capture_allowed` is only asked for a start at login; reading it touches the screen. A
/// capture asks for it by itself and opens the library when it is missing.
pub fn shows_library(start: Start, capture_allowed: impl FnOnce() -> bool) -> bool {
    if start.for_capture {
        return !start.setup_finished || start.notice_pending;
    }
    !start.at_login
        || !start.setup_finished
        || start.new_version
        || start.notice_pending
        || !capture_allowed()
}

/// Writes down this version and says whether a different one, or none, ran before.
fn first_run_of_version(marker: &Path, version: &str) -> bool {
    let previous = fs::read_to_string(marker).ok();
    let new_version = previous.as_deref().map(str::trim) != Some(version);
    if new_version {
        if let Some(dir) = marker.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Err(error) = fs::write(marker, version) {
            crate::app_warn!("the version that ran was not written down: {error}");
        }
    }
    new_version
}

/// Shows the library unless the app started at login, or to take a capture, and has nothing
/// to say.
pub fn present_at_start(app: &AppHandle, for_capture: bool) {
    let version = app.package_info().version.to_string();
    let new_version = app
        .path()
        .app_data_dir()
        .map(|dir| first_run_of_version(&dir.join(LAST_VERSION_FILE), &version))
        .unwrap_or(true);
    let setup_finished = app
        .state::<crate::state::AppState>()
        .settings
        .lock()
        .map(|settings| settings.onboarding_completed)
        .unwrap_or(false);
    let args: Vec<String> = std::env::args().collect();
    let start = Start {
        at_login: started_at_login(&args),
        setup_finished,
        new_version,
        notice_pending: NOTICE_PENDING.load(Ordering::SeqCst),
        for_capture,
    };
    if shows_library(start, || crate::commands::capture_allowed(app)) {
        crate::window_layout::present_hub(app);
    } else {
        crate::app_trace!("nothing to show at start, staying in the menu bar");
    }
}

/// Login items written before 0.9.3 start the app without [`AUTOSTART_ARG`]. Writing the
/// entry again adds it, and keeps it pointing at the app that runs now.
pub fn refresh_login_item(app: &AppHandle) {
    use tauri_plugin_autostart::ManagerExt;

    // A development build would point the user's login item at itself.
    if cfg!(debug_assertions) {
        return;
    }
    // A copy macOS runs from a temporary place would point it at a path that goes away.
    let translocated = std::env::current_exe()
        .map(|exe| exe.to_string_lossy().contains("/AppTranslocation/"))
        .unwrap_or(true);
    if translocated {
        return;
    }
    let manager = app.autolaunch();
    if manager.is_enabled().unwrap_or(false) {
        if let Err(error) = manager.enable() {
            crate::app_warn!("the login item was not updated: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Start = Start {
        at_login: true,
        setup_finished: true,
        new_version: false,
        notice_pending: false,
        for_capture: false,
    };

    #[test]
    fn a_start_at_login_with_nothing_to_say_stays_in_the_menu_bar() {
        assert!(!shows_library(QUIET, || true));
    }

    #[test]
    fn the_window_opens_when_there_is_something_to_see() {
        assert!(shows_library(Start { at_login: false, ..QUIET }, || true));
        assert!(shows_library(Start { setup_finished: false, ..QUIET }, || true));
        assert!(shows_library(Start { new_version: true, ..QUIET }, || true));
        assert!(shows_library(Start { notice_pending: true, ..QUIET }, || true));
        assert!(shows_library(QUIET, || false), "permission missing");
    }

    #[test]
    fn a_normal_start_does_not_check_the_permission() {
        let start = Start { at_login: false, ..QUIET };
        assert!(shows_library(start, || panic!("asked for the permission")));
    }

    #[test]
    fn a_link_that_takes_a_capture_does_not_open_the_window_over_it() {
        let start = Start { at_login: false, new_version: true, for_capture: true, ..QUIET };
        assert!(!shows_library(start, || panic!("the capture asks for the permission")));
        assert!(shows_library(Start { setup_finished: false, ..start }, || true));
        assert!(shows_library(Start { notice_pending: true, ..start }, || true));
    }

    #[test]
    fn only_the_login_item_argument_counts_as_a_start_at_login() {
        assert!(started_at_login(&["app".into(), AUTOSTART_ARG.into()]));
        assert!(!started_at_login(&["app".into()]));
        assert!(!started_at_login(&["app".into(), "betterscreenshoot://noop".into()]));
    }

    #[test]
    fn the_first_start_of_each_version_is_noticed_once() {
        let dir = std::env::temp_dir().join(format!("bs-version-{}", uuid::Uuid::new_v4()));
        let marker = dir.join(LAST_VERSION_FILE);
        assert!(first_run_of_version(&marker, "0.9.3"), "nothing ran before");
        assert!(!first_run_of_version(&marker, "0.9.3"));
        assert!(first_run_of_version(&marker, "0.9.4"));
        assert!(!first_run_of_version(&marker, "0.9.4"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
