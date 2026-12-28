//! What pinned captures and the thumbnail have in common: they stay in place on every Space
//! and never bring the rest of the app with them.
//!
//! They have the keyboard only while the user is on them. When a window closes, macOS gives
//! the keyboard to another one of the same app, and what the user typed next in their own app
//! would end in a picture. So they refuse it until they are clicked.

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::{native, pointer};

fn is_floating(label: &str) -> bool {
    label.starts_with("pin-") || label.starts_with("thumbnail-")
}

/// Call it before the window is shown.
pub fn prepare(window: &WebviewWindow) {
    native::make_non_activating(window);
    native::show_on_every_space(window);
    pointer::watch(window);
}

/// Shows the window, or leaves it where it is, with the keyboard. The app is not activated.
pub fn show_with_keyboard(window: &WebviewWindow) {
    let _ = window.set_focusable(true);
    let _ = window.show();
}

/// The user clicked on it, so Esc should close it.
#[tauri::command]
pub fn take_keyboard(window: WebviewWindow) {
    if is_floating(window.label()) {
        show_with_keyboard(&window);
    }
}

/// The user is somewhere else now.
pub fn lost_keyboard(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label).filter(|_| is_floating(label)) {
        let _ = window.set_focusable(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_floating_windows_refuse_the_keyboard() {
        assert!(is_floating("pin-1a2b"));
        assert!(is_floating("thumbnail-1a2b"));
        for label in ["main", "editor", "menubar", "overlay"] {
            assert!(!is_floating(label));
        }
    }
}
