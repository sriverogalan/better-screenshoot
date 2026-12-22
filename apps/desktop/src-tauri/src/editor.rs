//! The editor window: opening a capture in it and closing it again.
//!
//! The editor is a window of its own. The library keeps its place, size and scroll
//! position while a capture is being edited.

use tauri::{AppHandle, Emitter, Manager};

use crate::commands::capture::SavedCapture;
use crate::errors::app_error;
use crate::state::AppState;
use crate::{capture_prep, native, thumbnail, window_activation, window_layout};

pub const EDITOR_LABEL: &str = "editor";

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

    if !editor.is_visible().unwrap_or(false) {
        window_layout::fit_editor_window(&editor, record.width, record.height);
    }
    capture_prep::forget_hidden_editor();
    // One place at a time for the capture just taken.
    thumbnail::dismiss(app);

    window_activation::activate_app_for_window(app);
    let _ = editor.unminimize();
    editor.show().map_err(|error| error.to_string())?;
    let _ = editor.set_focus();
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

/// Hides the editor and returns the user to where they were: the library if it was open
/// before the capture, or the app they came from.
#[tauri::command]
pub fn close_editor(app: AppHandle) {
    if let Some(editor) = app.get_webview_window(EDITOR_LABEL) {
        if editor.is_fullscreen().unwrap_or(false) {
            let _ = editor.set_fullscreen(false);
        }
        let _ = editor.hide();
    }

    let hub_visible = app
        .get_webview_window("main")
        .is_some_and(|main| main.is_visible().unwrap_or(false));
    if capture_prep::take_hidden_hub() || hub_visible {
        window_layout::present_hub(&app);
    } else {
        native::activate_previous_app(&app);
    }
}
