//! When the app shows up in the Dock and in ⌘-Tab.
//!
//! It lives in the menu bar. Only the library and the editor are windows to work in, so it
//! is an ordinary app while one of them is open and has no Dock icon the rest of the time.

use tauri::{ActivationPolicy, AppHandle, Manager, WebviewWindow};

const WORK_WINDOWS: [&str; 2] = ["main", crate::editor::EDITOR_LABEL];

/// Call it before showing the library or the editor.
pub fn enter_dock(app: &AppHandle) {
    set_policy(app, ActivationPolicy::Regular);
}

/// Call it after closing the library or the editor.
pub fn leave_dock_if_unused(app: &AppHandle) {
    if !needs_dock(
        work_window_is_open(app),
        crate::capture_prep::has_hidden_windows(),
    ) {
        set_policy(app, ActivationPolicy::Accessory);
    }
}

/// A window hidden for a capture is about to come back.
fn needs_dock(open: bool, hidden_for_capture: bool) -> bool {
    open || hidden_for_capture
}

/// `true` with the library or the editor open, also minimized or on another Space.
pub fn work_window_is_open(app: &AppHandle) -> bool {
    work_window_is_visible(app)
        || work_windows(app).any(|window| window.is_minimized().unwrap_or(false))
}

/// Like [`work_window_is_open`], without the minimized ones.
pub fn work_window_is_visible(app: &AppHandle) -> bool {
    work_windows(app).any(|window| window.is_visible().unwrap_or(false))
}

fn work_windows(app: &AppHandle) -> impl Iterator<Item = WebviewWindow> + '_ {
    WORK_WINDOWS
        .iter()
        .filter_map(|label| app.get_webview_window(label))
}

fn set_policy(app: &AppHandle, policy: ActivationPolicy) {
    if let Err(error) = app.set_activation_policy(policy) {
        crate::app_warn!("the Dock icon could not be changed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dock_icon_leaves_with_the_last_window_to_work_in() {
        assert!(!needs_dock(false, false));
        assert!(needs_dock(true, false));
        assert!(needs_dock(false, true));
    }
}
