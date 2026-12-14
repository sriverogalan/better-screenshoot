#[cfg(target_os = "windows")]
use tauri::WebviewWindow;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::capture_session;
use crate::state::AppState;
use crate::window_front::bring_window_to_front;
use crate::window_layout::prepare_main_hub_window;

pub fn register_hotkeys(app: &AppHandle) -> Result<(), String> {
    let settings = {
        let state = app.state::<AppState>();
        let guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.hotkeys.clone()
    };

    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    // A failure registering one shortcut must not prevent registering the others.
    register_one(app, &settings.capture_area, "capture-area");
    register_one(app, &settings.capture_screen, "capture-screen");
    register_one(app, &settings.open_history, "open-history");

    Ok(())
}

fn register_one(app: &AppHandle, shortcut: &str, action: &str) {
    let action_owned = action.to_string();
    let app_handle = app.clone();

    match app
        .global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                handle_hotkey_action(&app_handle, &action_owned);
            }
        }) {
        Ok(()) => crate::app_trace!("register_hotkey: OK '{shortcut}' -> {action}"),
        Err(_error) => crate::app_trace!("register_hotkey: ERROR '{shortcut}' -> {action}"),
    }
}

pub fn handle_hotkey_action(app: &AppHandle, action: &str) {
    match action {
        "capture-area" => start_area_capture(app),
        "capture-screen" => {
            let app = app.clone();
            let scheduled_claim = capture_session::hub_claim_count();
            // The single-instance listener blocks a runtime worker on its next
            // read, so a task spawned from that callback does not start. A
            // thread can drive the capture without waiting for another URL.
            std::thread::spawn(move || {
                tauri::async_runtime::block_on(async move {
                    if hub_request_won(scheduled_claim) {
                        return;
                    }
                    let gen = capture_session::begin(&app);
                    if gen == 0 {
                        crate::app_trace!("capture-screen: captura ya en curso, ignorando");
                        return;
                    }
                    if hub_request_won(scheduled_claim) {
                        capture_session::end_generation(&app, gen);
                        capture_session::restore_hub_ownership();
                        return;
                    }
                    if yield_screen_to_hub(&app, gen, false) {
                        return;
                    }
                    crate::capture_prep::hide_app_windows_before_capture(&app).await;
                    if yield_screen_to_hub(&app, gen, true) {
                        return;
                    }
                    if let Err(error) =
                        crate::commands::capture::capture_screen_internal(app.clone(), None).await
                    {
                        capture_session::end_generation(&app, gen);
                        if !capture_session::hub_owns_screen() {
                            let payload = crate::errors::parse_invoke_error(&error);
                            let _ = app.emit("capture-error", payload.to_emit_value());
                        }
                    }
                });
            });
        }
        "open-history" => show_main_window(app, "/history"),
        _ => {}
    }
}

#[cfg(target_os = "windows")]
fn prepare_overlay_window(overlay: &WebviewWindow) {
    let _ = overlay.set_decorations(false);
    let _ = overlay.set_always_on_top(true);
    let _ = overlay.set_skip_taskbar(true);
    #[cfg(target_os = "macos")]
    {
        use tauri::window::Color;
        let _ = overlay.set_background_color(Some(Color(0, 0, 0, 0)));
    }
}

pub fn start_area_capture(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        show_overlay(app);
        return;
    }

    let app = app.clone();
    let scheduled_claim = capture_session::hub_claim_count();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            if hub_request_won(scheduled_claim) {
                return;
            }
            let gen = capture_session::begin(&app);
            if gen == 0 {
                crate::app_trace!("start_area_capture: captura ya en curso, ignorando");
                return;
            }
            if hub_request_won(scheduled_claim) {
                capture_session::end_generation(&app, gen);
                capture_session::restore_hub_ownership();
                return;
            }
            if yield_screen_to_hub(&app, gen, false) {
                return;
            }
            crate::capture_prep::hide_app_windows_before_capture(&app).await;
            if yield_screen_to_hub(&app, gen, true) {
                return;
            }
            match crate::commands::capture::capture_area_interactive_internal(app.clone()).await {
                Ok(_) => {}
                Err(error)
                    if !error.contains("captureCancelled")
                        && !capture_session::hub_owns_screen() =>
                {
                    capture_session::end_generation(&app, gen);
                    let payload = crate::errors::parse_invoke_error(&error);
                    let _ = app.emit("capture-error", payload.to_emit_value());
                }
                Err(_) => {
                    capture_session::end_generation(&app, gen);
                }
            }
        });
    });
}

#[cfg(target_os = "windows")]
pub fn show_overlay(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let overlay = match app.get_webview_window("overlay") {
            Some(window) => window,
            None => return,
        };

        prepare_overlay_window(&overlay);
        let _ = overlay.emit("overlay-loading", ());
        let _ = overlay.set_fullscreen(true);
        let _ = overlay.show();
        let _ = overlay.set_focus();
        tokio::time::sleep(tokio::time::Duration::from_millis(16)).await;

        crate::capture_prep::hide_app_windows_before_capture(&app).await;

        match crate::commands::capture::capture_overlay_preview_internal(&app, None).await {
            Ok(preview) => {
                let _ = overlay.emit("overlay-preview", &preview);
            }
            Err(error) => {
                let payload = crate::errors::parse_invoke_error(&error);
                let _ = overlay.emit("overlay-error", payload.to_emit_value());
                let _ = app.emit("capture-error", payload.to_emit_value());
            }
        }

        let _ = overlay.set_fullscreen(true);
        let _ = overlay.show();
        let _ = overlay.set_focus();
    });
}

#[tauri::command]
pub fn handle_capture_action(app: AppHandle, action: String) {
    handle_hotkey_action(&app, &action);
}

#[tauri::command]
pub fn open_main_route(app: AppHandle, route: String) {
    let route = if route.starts_with("/settings") {
        "/settings"
    } else {
        "/history"
    };
    show_main_window(&app, route);
}

fn hub_request_won(scheduled_claim: u64) -> bool {
    capture_session::hub_claim_count() != scheduled_claim
}

/// A history or settings request arrived while this capture still owned the screen.
/// When `reshow` is set, the capture had already hidden the window, so bring the hub back.
fn yield_screen_to_hub(app: &AppHandle, gen: u64, reshow: bool) -> bool {
    if !capture_session::hub_owns_screen() {
        return false;
    }
    capture_session::end_generation(app, gen);
    if reshow {
        show_main_window(app, capture_session::explicit_hub_route());
    }
    true
}

pub fn show_main_window(app: &AppHandle, route: &str) {
    // Opening history or settings is the request. Leave the editor, and stop a
    // selector that is still on screen so the library is what shows up.
    let leaving_editor = crate::window_layout::is_main_editor_mode();
    capture_session::claim_screen_for_hub(app, route);
    crate::system_capture::cancel_interactive_capture();
    crate::window_layout::set_main_editor_mode(false);

    let Some(main) = app.get_webview_window("main") else {
        return;
    };

    if leaving_editor {
        let _ = crate::window_layout::restore_hub_frame(&main);
    }

    let hub_epoch = capture_session::current_hub_show_epoch();
    let route = route.to_string();

    if let Some(editor) = app.get_webview_window("editor") {
        let _ = editor.hide();
    }
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }

    if !capture_session::should_show_hub(hub_epoch) {
        return;
    }

    // The single-instance listener blocks its runtime thread on the next read,
    // so a task spawned from that callback can sit queued. Change the route and
    // show the window here, before yielding.
    let _ = prepare_main_hub_window(&main);
    let _ = main.emit("navigate", &route);
    crate::window_activation::activate_app_for_window(app);
    let _ = main.unminimize();
    let _ = main.show();
    let _ = main.set_focus();

    let main_handle = main.clone();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            if !capture_session::should_show_hub(hub_epoch) {
                return;
            }
            bring_window_to_front(&main_handle).await;
        });
    });
}
