//! Global shortcuts and the capture actions behind them. The library, the menu bar panel,
//! the URL scheme and the CLI all go through [`handle_hotkey_action`].

use std::future::Future;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::capture_session::{self, CaptureSessionGuard};
use crate::commands::capture::{capture_from_png_bytes, display_under_cursor, finalize_capture};
use crate::errors::{parse_invoke_error, AppErrorPayload};
use crate::state::{AppSettings, AppState};
use crate::system_capture::Selection;
use crate::{capture_prep, recorder, region_selector, window_layout};

pub fn register_hotkeys(app: &AppHandle) -> Result<(), String> {
    let hotkeys = setting(app, |settings| settings.hotkeys.clone());
    let _ = app.global_shortcut().unregister_all();

    // A failure registering one shortcut must not prevent registering the others.
    for (shortcut, action) in [
        (&hotkeys.capture_area, "capture-area"),
        (&hotkeys.capture_screen, "capture-screen"),
        (&hotkeys.capture_window, "capture-window"),
        (&hotkeys.capture_scroll, "capture-scroll"),
        (&hotkeys.capture_gif, "capture-gif"),
        (&hotkeys.open_history, "open-history"),
    ] {
        if shortcut.trim().is_empty() {
            continue;
        }
        let handle = app.clone();
        let _ = app
            .global_shortcut()
            .on_shortcut(shortcut.as_str(), move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    handle_hotkey_action(&handle, action);
                }
            });
    }
    Ok(())
}

/// Reads one value from the settings. A poisoned lock still holds valid settings.
pub fn setting<T>(app: &AppHandle, read: impl FnOnce(&AppSettings) -> T) -> T {
    let state = app.state::<AppState>();
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    read(&settings)
}

pub fn handle_hotkey_action(app: &AppHandle, action: &str) {
    // While recording, the capture shortcuts mean "I'm done", from any app.
    if recorder::is_running() {
        match action {
            "capture-gif" | "capture-scroll" => return recorder::recorder_advance(),
            "open-history" => {}
            _ => return,
        }
    }

    match action {
        "capture-area" => start_area_capture(app),
        "capture-window" => start_window_capture(app),
        "capture-screen" => start_screen_capture(app),
        "capture-scroll" => start_region_tool(app, "scroll"),
        "capture-gif" => start_region_tool(app, "gif"),
        "open-history" => show_main_window(app, "/history"),
        _ => {}
    }
}

/// Runs a still capture from start to finish.
///
/// `take` returns the image, or `None` if the user cancelled; then, and on any error, the
/// windows that were open come back.
fn run_capture<F, Fut>(app: &AppHandle, take: F)
where
    F: FnOnce(AppHandle) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Option<capture_core::CaptureImage>, String>> + Send,
{
    let app = app.clone();
    // The single-instance listener blocks a runtime worker on its next read, so a task
    // spawned from that callback does not start. A thread always does.
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            region_selector::dismiss(&app);
            let session = CaptureSessionGuard::begin(&app);
            if !session.is_owner() {
                return;
            }
            if !crate::commands::permissions::capture_allowed(&app) {
                report_capture_error(&app, &AppErrorPayload::new("macosPermissionRequired"));
                return;
            }

            capture_prep::hide_app_windows_before_capture(&app).await;
            let taken = take(app.clone()).await;
            // The user opened the library or the settings meanwhile.
            if !session.is_current() {
                return;
            }
            let error = match taken {
                Ok(Some(image)) => match finalize_capture(&app, image).await {
                    Ok(_) => return,
                    Err(error) => Some(error),
                },
                Ok(None) => None,
                Err(error) => Some(error),
            };
            capture_prep::restore_hidden_windows(&app);
            if let Some(error) = error {
                report_capture_error(&app, &parse_invoke_error(&error));
            }
        });
    });
}

/// Shows an error where the user can read it: the library, opened if needed.
pub fn report_capture_error(app: &AppHandle, error: &AppErrorPayload) {
    window_layout::present_hub(app);
    let _ = app.emit("capture-error", error);
}

async fn wait_for_delay(app: &AppHandle) {
    let seconds = setting(app, |settings| {
        crate::countdown::clamp_delay(settings.capture_delay_secs)
    });
    crate::countdown::run_countdown(app, seconds).await;
}

fn start_screen_capture(app: &AppHandle) {
    run_capture(app, |app| async move {
        // A delay only makes sense once the app is out of the way: the user uses those
        // seconds to open a menu or trigger a hover state.
        wait_for_delay(&app).await;
        let without_icons = setting(&app, |settings| settings.hide_desktop_icons);
        tauri::async_runtime::spawn_blocking(move || {
            let provider = &app.state::<AppState>().provider;
            match display_under_cursor(&app) {
                Some(display) if without_icons => {
                    provider.capture_display_without_icons(display.id)
                }
                Some(display) => provider.capture_display(display.id),
                None => provider.capture_primary_display(),
            }
            .map(Some)
            .map_err(|error| error.to_string())
        })
        .await
        .map_err(|error| error.to_string())?
    });
}

#[cfg(target_os = "macos")]
fn start_area_capture(app: &AppHandle) {
    run_capture(app, |app| async move {
        crate::system_capture::capture_interactive(&app, Selection::Area)
            .await?
            .map(capture_from_png_bytes)
            .transpose()
    });
}

#[cfg(target_os = "macos")]
fn start_window_capture(app: &AppHandle) {
    run_capture(app, |app| async move {
        wait_for_delay(&app).await;
        crate::system_capture::capture_interactive(&app, Selection::Window)
            .await?
            .map(capture_from_png_bytes)
            .transpose()
    });
}

#[cfg(target_os = "linux")]
fn start_area_capture(app: &AppHandle) {
    run_capture(app, |_app| async move {
        use ashpd::desktop::screenshot::Screenshot;
        let response = Screenshot::request()
            .interactive(true)
            .send()
            .await
            .map_err(|error| error.to_string())?
            .response()
            .map_err(|error| error.to_string())?;
        let path = response
            .uri()
            .to_file_path()
            .map_err(|_| "invalid portal screenshot path".to_string())?;
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let _ = std::fs::remove_file(&path);
        capture_from_png_bytes(bytes).map(Some)
    });
}

#[cfg(target_os = "windows")]
fn start_area_capture(app: &AppHandle) {
    start_region_tool(app, "area");
}

/// Other systems have no window selector to borrow, so they get a list to choose from.
#[cfg(not(target_os = "macos"))]
fn start_window_capture(app: &AppHandle) {
    show_main_window(app, "/capture-window");
}

/// Captures the window chosen in that list.
#[tauri::command]
pub fn capture_listed_window(app: AppHandle, window_id: u64) {
    run_capture(&app, move |app| async move {
        wait_for_delay(&app).await;
        tauri::async_runtime::spawn_blocking(move || {
            app.state::<AppState>()
                .provider
                .capture_window(window_id)
                .map(Some)
                .map_err(|error| error.to_string())
        })
        .await
        .map_err(|error| error.to_string())?
    });
}

/// Opens the region overlay for a tool that needs coordinates.
fn start_region_tool(app: &AppHandle, tool: &str) {
    if capture_session::is_active() {
        return;
    }
    if !crate::commands::permissions::capture_allowed(app) {
        crate::app_warn!("{tool} not started: no screen recording permission");
        report_capture_error(app, &AppErrorPayload::new("macosPermissionRequired"));
        return;
    }
    region_selector::open(app, tool);
}

#[tauri::command]
pub fn handle_capture_action(app: AppHandle, action: String) {
    handle_hotkey_action(&app, &action);
}

#[tauri::command]
pub fn open_main_route(app: AppHandle, route: String) {
    show_main_window(&app, main_route(&route));
}

/// Only pages the panel links to; anything else opens the library.
fn main_route(route: &str) -> &'static str {
    match route {
        "/settings/updates" => "/settings/updates",
        _ if route.starts_with("/settings") => "/settings",
        _ => "/history",
    }
}

/// Opens the library or the settings. Asking for them ends whatever capture was waiting
/// for the user, except a recording, which keeps going.
pub fn show_main_window(app: &AppHandle, route: &str) {
    if !recorder::is_running() {
        capture_session::abort(app);
        crate::system_capture::cancel_interactive_capture();
        region_selector::dismiss(app);
        let _ = crate::countdown::close_countdown(app);
    }
    let _ = app.emit_to("main", "navigate", route);
    window_layout::present_hub(app);
}

#[cfg(test)]
mod tests {
    use super::main_route;

    #[test]
    fn the_panel_opens_only_known_pages() {
        assert_eq!(main_route("/settings/updates"), "/settings/updates");
        assert_eq!(main_route("/settings"), "/settings");
        assert_eq!(main_route("/settings/anything"), "/settings");
        assert_eq!(main_route("/history"), "/history");
        assert_eq!(main_route("https://example.com"), "/history");
    }
}
