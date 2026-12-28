//! The editor window: opening a capture in it and closing it again.
//!
//! The editor is a window of its own. The library keeps its place, size and scroll
//! position while a capture is being edited.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager};

use crate::commands::capture::SavedCapture;
use crate::errors::app_error;
use crate::state::AppState;
use crate::{capture_prep, native, thumbnail, window_activation, window_layout};

pub const EDITOR_LABEL: &str = "editor";

/// The user was in the library when the editor opened, not in another app.
static OPENED_FROM_APP: AtomicBool = AtomicBool::new(false);

/// Opens `record` in the editor and brings it to the front.
///
/// The capture is also left in `pending_capture`: the event only reaches a webview that
/// has finished loading, and one that has not picks it up when it does.
pub fn present(app: &AppHandle, record: &SavedCapture) -> Result<(), String> {
    let editor = app
        .get_webview_window(EDITOR_LABEL)
        .ok_or_else(|| app_error("editorNotFound"))?;

    *app.state::<AppState>()
        .pending_capture
        .lock()
        .map_err(|error| error.to_string())? = Some(record.clone());

    window_layout::bring_to_this_space(&editor);
    if !editor.is_visible().unwrap_or(false) {
        OPENED_FROM_APP.store(capture_prep::user_is_in_app(app), Ordering::SeqCst);
        window_layout::fit_editor_window(&editor, record.width, record.height);
    }
    capture_prep::forget_hidden_editor();
    // One place at a time for the capture just taken.
    thumbnail::dismiss(app);

    window_activation::enter_dock(app);
    window_layout::show_in_front(&editor).map_err(|error| error.to_string())?;
    let _ = app.emit_to(EDITOR_LABEL, "editor-load", record);
    Ok(())
}

/// Hands the editor the capture it should be showing.
#[tauri::command]
pub fn take_pending_capture(
    state: tauri::State<'_, AppState>,
) -> Result<Option<SavedCapture>, String> {
    Ok(state
        .pending_capture
        .lock()
        .map_err(|error| error.to_string())?
        .take())
}

/// Hides the editor and returns the user to where they were: the library, or the app they
/// came from even if the library is open somewhere.
#[tauri::command]
pub fn close_editor(app: AppHandle) {
    if let Some(editor) = app.get_webview_window(EDITOR_LABEL) {
        if editor.is_fullscreen().unwrap_or(false) {
            let _ = editor.set_fullscreen(false);
        }
        let _ = editor.hide();
    }

    let back_in_library = capture_prep::return_hidden_windows(&app);
    window_activation::leave_dock_if_unused(&app);
    if back_in_library {
        return;
    }
    let library_open = app
        .get_webview_window("main")
        .is_some_and(|main| main.is_visible().unwrap_or(false));
    if library_open && OPENED_FROM_APP.load(Ordering::SeqCst) {
        window_layout::present_hub(&app);
    } else {
        native::activate_previous_app(&app);
    }
}
