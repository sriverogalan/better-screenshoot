//! Getting the app's own windows out of a capture, and putting them back afterwards.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

/// Time for the screen to be drawn again without the windows that were hidden.
const SETTLE: Duration = Duration::from_millis(160);
const HIDE_TIMEOUT: Duration = Duration::from_millis(700);
const POLL: Duration = Duration::from_millis(15);

/// Windows hidden for a capture that the user still had open.
static HIDDEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
/// The user was working in one of those windows, not in another app.
static USER_WAS_IN_APP: AtomicBool = AtomicBool::new(false);

fn hidden() -> std::sync::MutexGuard<'static, Vec<&'static str>> {
    HIDDEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn is_visible(window: &WebviewWindow) -> bool {
    window.is_visible().unwrap_or(false)
}

/// `true` while the user works in the library or the editor, also when they have turned to
/// the menu bar panel or a floating window for a moment: those do not activate the app.
pub fn user_is_in_app(app: &AppHandle) -> bool {
    crate::native::is_active_app() && crate::window_activation::work_window_is_open(app)
}

fn is_work_window(label: &str) -> bool {
    matches!(label, "main" | "editor")
}

/// The library and the editor can be on another Space. There they are not in the picture,
/// and once hidden they would come back on the Space the user is on now.
fn gets_in_the_way(label: &str, on_screen: impl FnOnce() -> bool) -> bool {
    !is_work_window(label) || on_screen()
}

/// Even without windows to hide the app can be in front: macOS puts it there when a link
/// opens it, and the window to capture would look inactive.
fn screen_is_ready(hiding: usize, app_in_front: bool) -> bool {
    hiding == 0 && !app_in_front
}

/// Hides every app window in the way and waits until none of them is on screen.
pub async fn hide_app_windows_before_capture(app: &AppHandle) {
    let user_in_app = user_is_in_app(app);
    let mut waiting = Vec::new();
    for label in ["main", "editor", "overlay", "menubar", "countdown"] {
        let Some(window) = app.get_webview_window(label).filter(is_visible) else {
            continue;
        };
        let keeps_open = is_work_window(label);
        if !gets_in_the_way(label, || crate::native::is_on_screen(&window)) {
            continue;
        }
        let _ = window.hide();
        waiting.push(window);
        if keeps_open {
            USER_WAS_IN_APP.store(user_in_app, Ordering::SeqCst);
            let mut hidden = hidden();
            if !hidden.contains(&label) {
                hidden.push(label);
            }
        }
    }
    if let Some(notice) = crate::notice::window(app).filter(is_visible) {
        waiting.push(notice);
    }
    crate::notice::dismiss(app);
    // It comes back by itself when the capture ends, unless another one replaces it.
    if let Some(thumbnail) = crate::thumbnail::window(app).filter(is_visible) {
        let _ = thumbnail.hide();
        waiting.push(thumbnail);
    }
    if screen_is_ready(waiting.len(), crate::native::is_active_app()) {
        return;
    }

    let deadline = tokio::time::Instant::now() + HIDE_TIMEOUT;
    while waiting.iter().any(is_visible)
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(POLL).await;
    }
    // The menu bar and the other windows look as they did before the app was opened.
    crate::native::activate_previous_app(app);
    tokio::time::sleep(SETTLE).await;
}

pub fn has_hidden_windows() -> bool {
    !hidden().is_empty()
}

/// The capture failed and the user is about to read why: the windows come back in front.
pub fn restore_hidden_windows(app: &AppHandle) {
    let labels = std::mem::take(&mut *hidden());
    // The editor goes last so it ends up on top, where it was.
    for label in ["main", "editor"] {
        if !labels.contains(&label) {
            continue;
        }
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

/// The user is back to what they were doing, so the windows that were open come back: in
/// front if the user was in one of them, and otherwise behind the app they are using.
/// Returns `true` if the user is back in one of them.
pub fn return_hidden_windows(app: &AppHandle) -> bool {
    if USER_WAS_IN_APP.load(Ordering::SeqCst) {
        let any = has_hidden_windows();
        restore_hidden_windows(app);
        return any;
    }
    for label in std::mem::take(&mut *hidden()) {
        if let Some(window) = app.get_webview_window(label) {
            crate::native::show_behind(&window);
        }
    }
    false
}

/// The user cancelled: everything goes back to how it was, and so does the user.
pub fn go_back(app: &AppHandle) {
    // Bringing the library to the front would take the user out of the app they are in.
    if !return_hidden_windows(app) {
        crate::native::activate_previous_app(app);
    }
}

/// The editor replaces whatever it was showing, so it is no longer waiting to come back.
pub fn forget_hidden_editor() {
    hidden().retain(|label| *label != "editor");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_in_front_without_windows_still_steps_aside() {
        assert!(screen_is_ready(0, false));
        assert!(!screen_is_ready(0, true), "opened by a link");
        assert!(!screen_is_ready(1, false));
    }

    #[test]
    fn a_library_on_another_space_stays_there() {
        assert!(!gets_in_the_way("main", || false));
        assert!(!gets_in_the_way("editor", || false));
        assert!(gets_in_the_way("main", || true));
        assert!(gets_in_the_way("menubar", || false));
    }

    #[test]
    fn an_editor_showing_a_new_capture_does_not_come_back_with_the_library() {
        hidden().extend(["main", "editor"]);
        forget_hidden_editor();
        assert_eq!(std::mem::take(&mut *hidden()), ["main"]);
    }
}
