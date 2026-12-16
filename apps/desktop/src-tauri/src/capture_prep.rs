//! Getting the app's own windows out of a capture, and putting them back afterwards.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager};

/// Time for the screen to be drawn again without the windows that were hidden.
const SETTLE: Duration = Duration::from_millis(160);
const HIDE_TIMEOUT: Duration = Duration::from_millis(700);
const POLL: Duration = Duration::from_millis(15);

/// Windows hidden for a capture that the user still had open.
static HIDDEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn hidden() -> std::sync::MutexGuard<'static, Vec<&'static str>> {
    HIDDEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn is_visible(app: &AppHandle, label: &str) -> bool {
    app.get_webview_window(label)
        .is_some_and(|window| window.is_visible().unwrap_or(false))
}

/// Hides every app window and waits until none of them is on screen.
pub async fn hide_app_windows_before_capture(app: &AppHandle) {
    let mut waiting = Vec::new();
    for label in ["main", "editor", "overlay", "menubar", "countdown"] {
        if !is_visible(app, label) {
            continue;
        }
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.hide();
        }
        waiting.push(label);
        if matches!(label, "main" | "editor") {
            let mut hidden = hidden();
            if !hidden.contains(&label) {
                hidden.push(label);
            }
        }
    }
    if waiting.is_empty() {
        return;
    }

    let deadline = tokio::time::Instant::now() + HIDE_TIMEOUT;
    while waiting.iter().any(|label| is_visible(app, label))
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
