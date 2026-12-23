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

/// `true` while the library or the editor has the keyboard.
pub fn user_is_in_app(app: &AppHandle) -> bool {
    ["main", "editor"].iter().any(|label| {
        app.get_webview_window(label)
            .is_some_and(|window| window.is_focused().unwrap_or(false))
    })
}

/// Hides every app window and waits until none of them is on screen.
pub async fn hide_app_windows_before_capture(app: &AppHandle) {
    let user_in_app = user_is_in_app(app);
    let mut waiting = Vec::new();
    for label in ["main", "editor", "overlay", "menubar", "countdown"] {
        let Some(window) = app.get_webview_window(label).filter(is_visible) else {
            continue;
        };
        let _ = window.hide();
        waiting.push(window);
        if matches!(label, "main" | "editor") {
            USER_WAS_IN_APP.store(user_in_app, Ordering::SeqCst);
            let mut hidden = hidden();
            if !hidden.contains(&label) {
                hidden.push(label);
            }
        }
    }
    // It comes back by itself when the capture ends, unless another one replaces it.
    if let Some(thumbnail) = crate::thumbnail::window(app).filter(is_visible) {
        let _ = thumbnail.hide();
        waiting.push(thumbnail);
    }
    if waiting.is_empty() {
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

/// The capture was cancelled or failed: everything goes back to how it was.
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

/// The editor replaces whatever it was showing, so it is no longer waiting to come back.
pub fn forget_hidden_editor() {
    hidden().retain(|label| *label != "editor");
}

/// `true` once if the library was open before the capture, so closing the editor returns
/// to it instead of leaving the user with nothing.
pub fn take_hidden_hub() -> bool {
    let mut hidden = hidden();
    let was_open = hidden.contains(&"main");
    hidden.retain(|label| *label != "main");
    was_open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_comes_back_only_once() {
        hidden().extend(["main", "editor"]);
        forget_hidden_editor();
        assert!(take_hidden_hub());
        assert!(!take_hidden_hub());
    }
}
