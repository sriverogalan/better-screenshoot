//! Picking a region with a live, transparent overlay.
//!
//! macOS has its own selector for stills, which returns an image. Recording a GIF or a
//! scrolling page needs the coordinates instead, so those two use this overlay. It shows
//! the real screen underneath rather than a frozen picture of it.

use std::sync::Mutex;
use std::time::Duration;

use capture_core::types::DisplayInfo;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::state::AppState;
use crate::{capture_prep, display_geometry, native};

const OVERLAY_LABEL: &str = "overlay";
/// macOS gives a press on the topmost row of the screen to nobody, so the overlay starts
/// a little above it. The view takes these rows into account.
const ROWS_ABOVE_SCREEN: f64 = if cfg!(target_os = "macos") { 2.0 } else { 0.0 };
const FOLLOW_INTERVAL: Duration = Duration::from_millis(90);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorState {
    /// `area`, `scroll` or `gif`.
    pub tool: String,
    pub display: DisplayInfo,
}

static CURRENT: Mutex<Option<SelectorState>> = Mutex::new(None);

fn current() -> std::sync::MutexGuard<'static, Option<SelectorState>> {
    CURRENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The display under the mouse, or the main one.
fn active_display(app: &AppHandle) -> Option<DisplayInfo> {
    let displays = app.state::<AppState>().provider.list_displays().ok()?;
    let under_cursor = display_geometry::cursor_point(app).and_then(|(x, y)| {
        displays.iter().find(|display| {
            let (left, top) = (display.x as f64, display.y as f64);
            x >= left
                && x < left + display.width as f64
                && y >= top
                && y < top + display.height as f64
        })
    });
    under_cursor
        .or_else(|| displays.iter().find(|display| display.is_primary))
        .or(displays.first())
        .cloned()
}

/// Opens the overlay on the screen under the mouse.
pub fn open(app: &AppHandle, tool: &str) {
    let app = app.clone();
    let tool = tool.to_string();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            capture_prep::hide_app_windows_before_capture(&app).await;
            let Some(display) = active_display(&app) else {
                capture_prep::restore_hidden_windows(&app);
                let _ = app.emit(
                    "capture-error",
                    crate::errors::AppErrorPayload::new("noDisplaysFound"),
                );
                return;
            };
            show_on(&app, SelectorState { tool, display });
            follow_mouse(&app).await;
        });
    });
}

fn cover(overlay: &WebviewWindow, display: &DisplayInfo) {
    let _ = display_geometry::set_window_origin(
        overlay,
        display.x as f64,
        display.y as f64 - ROWS_ABOVE_SCREEN,
    );
    let _ = display_geometry::set_window_size(
        overlay,
        display.width as f64,
        display.height as f64 + ROWS_ABOVE_SCREEN,
    );
}

/// Gives the hidden overlay its size when the app starts. Resized only when first shown,
/// its page could still have the old height when the user pressed the mouse.
pub fn prepare(app: &AppHandle) {
    if let (Some(overlay), Some(display)) = (
        app.get_webview_window(OVERLAY_LABEL),
        active_display(app),
    ) {
        cover(&overlay, &display);
    }
}

fn show_on(app: &AppHandle, state: SelectorState) {
    let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    cover(&overlay, &state.display);
    native::raise_above_everything(&overlay);
    *current() = Some(state.clone());
    let _ = app.emit_to(OVERLAY_LABEL, "overlay-show", &state);
    let _ = overlay.show();
    let _ = overlay.set_focus();
}

/// Moves the overlay when the mouse goes to another screen, so any of them can be used.
async fn follow_mouse(app: &AppHandle) {
    loop {
        tokio::time::sleep(FOLLOW_INTERVAL).await;
        let Some(state) = current().clone() else {
            return;
        };
        if native::mouse_button_is_down() {
            continue;
        }
        if let Some(display) = active_display(app) {
            if display.id != state.display.id {
                show_on(app, SelectorState { display, ..state });
            }
        }
    }
}

/// What the overlay is being used for. It asks when it loads after being opened.
#[tauri::command]
pub fn region_selector_state() -> Option<SelectorState> {
    current().clone()
}

pub fn dismiss(app: &AppHandle) {
    *current() = None;
    if let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) {
        let _ = overlay.hide();
    }
}

/// The user cancelled: whatever was open before comes back.
#[tauri::command]
pub fn cancel_region_selector(app: AppHandle) {
    dismiss(&app);
    if crate::capture_session::is_active() {
        return;
    }
    if capture_prep::has_hidden_windows() {
        capture_prep::restore_hidden_windows(&app);
    } else {
        native::activate_previous_app(&app);
    }
}
