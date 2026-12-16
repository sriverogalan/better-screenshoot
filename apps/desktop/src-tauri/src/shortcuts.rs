use std::sync::{LazyLock, Mutex};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::capture_session;
use crate::commands::capture::OverlayPreview;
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
    register_one(app, &settings.capture_window, "capture-window");
    register_one(app, &settings.capture_scroll, "capture-scroll");
    register_one(app, &settings.capture_gif, "capture-gif");
    register_one(app, &settings.open_history, "open-history");

    Ok(())
}

fn register_one(app: &AppHandle, shortcut: &str, action: &str) {
    if shortcut.trim().is_empty() {
        return;
    }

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
        "capture-window" => open_window_picker(app),
        "capture-scroll" => {
            claim_before_region_tool(app);
            crate::commands::tools::start_region_tool(app.clone(), "scroll".into());
        }
        "capture-gif" => {
            claim_before_region_tool(app);
            crate::commands::tools::start_region_tool(app.clone(), "gif".into());
        }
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
                    // A delay only makes sense once the app is out of the way: the user
                    // uses those seconds to open a menu or trigger a hover state.
                    let delay = capture_delay_secs(&app);
                    if delay > 0 {
                        crate::countdown::run_countdown(&app, delay).await;
                        if yield_screen_to_hub(&app, gen, true) {
                            return;
                        }
                    }
                    // Holds for the whole capture and restores the desktop on drop.
                    let _desktop = crate::desktop_cleanup::DesktopIconsGuard::start(
                        &app,
                        should_hide_desktop_icons(&app),
                    )
                    .await;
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

/// Reads the configured delay, in seconds, from settings.
pub fn capture_delay_secs(app: &AppHandle) -> u32 {
    app.state::<AppState>()
        .settings
        .lock()
        .map(|settings| crate::countdown::clamp_delay(settings.capture_delay_secs))
        .unwrap_or(0)
}

/// Whether the user asked for desktop icons to be hidden while capturing.
pub fn should_hide_desktop_icons(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .settings
        .lock()
        .map(|settings| settings.hide_desktop_icons)
        .unwrap_or(false)
}

/// The window picker needs the frontmost app to stay visible, so it only takes the
/// screen when nothing else is capturing.
fn claim_before_region_tool(app: &AppHandle) {
    crate::system_capture::cancel_interactive_capture();
    crate::window_layout::set_main_editor_mode(false);
    if let Some(editor) = app.get_webview_window("editor") {
        let _ = editor.hide();
    }
}

fn open_window_picker(app: &AppHandle) {
    claim_before_region_tool(app);
    show_main_window(app, "/capture-window");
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
        show_region_selector(app);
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

/// Preview captured for the region selector that is currently on screen.
static SELECTOR_PREVIEW: LazyLock<Mutex<Option<OverlayPreview>>> =
    LazyLock::new(|| Mutex::new(None));

/// Shows the built-in region selector, which reports the chosen region back to the app.
///
/// The native macOS selector only returns an image, so tools that need coordinates
/// (scrolling capture, GIF recording) use this overlay instead. The clean frame is taken
/// with every app window hidden before the selector appears, so it never photographs
/// itself, and the overlay then asks for it through `request_overlay_preview`.
pub fn show_region_selector(app: &AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return;
    };

    if let Ok(mut slot) = SELECTOR_PREVIEW.lock() {
        *slot = None;
    }

    let app_bg = app.clone();
    let overlay_bg = overlay.clone();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            crate::capture_prep::hide_app_windows_before_capture(&app_bg).await;
            tokio::time::sleep(tokio::time::Duration::from_millis(80)).await;

            let preview =
                crate::commands::capture::capture_overlay_preview_internal(&app_bg, None).await;

            match preview {
                Ok(preview) => {
                    if let Ok(mut slot) = SELECTOR_PREVIEW.lock() {
                        *slot = Some(preview);
                    }
                    prepare_region_selector(&overlay_bg);
                    let _ = overlay_bg.show();
                    let _ = overlay_bg.set_focus();
                    let _ = overlay_bg.emit("overlay-show", ());
                }
                Err(error) => {
                    let payload = crate::errors::parse_invoke_error(&error);
                    let _ = app_bg.emit("capture-error", payload.to_emit_value());
                }
            }
        });
    });
}

/// Closes the region selector after a pick or a cancel.
#[tauri::command]
pub fn close_region_selector(app: AppHandle) {
    dismiss_region_selector(&app);
}

/// Hands the region selector the frame captured just before it appeared.
#[tauri::command]
pub fn request_overlay_preview(app: AppHandle) -> Result<(), String> {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return Err(crate::errors::app_error("overlayNotFound"));
    };

    let preview = SELECTOR_PREVIEW
        .lock()
        .map_err(|_| crate::errors::app_error("overlayNotFound"))?
        .clone()
        .ok_or_else(|| crate::errors::app_error("loadPreviewFailed"))?;

    let _ = overlay.emit("overlay-preview", &preview);
    Ok(())
}

/// Releases the selector preview once the region has been used or cancelled.
pub fn clear_selector_preview() {
    if let Ok(mut slot) = SELECTOR_PREVIEW.lock() {
        *slot = None;
    }
}

/// Takes the selector off screen without creating a Space transition.
pub fn dismiss_region_selector(app: &AppHandle) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        hide_region_selector(&overlay);
    }
    clear_selector_preview();
}

/// Prepares the overlay to cover the screen the user is working on without creating a new
/// macOS Space: native fullscreen would slide to another desktop, which hides the window
/// from accessibility tools and from the capture itself.
fn prepare_region_selector(overlay: &WebviewWindow) {
    let _ = overlay.set_decorations(false);
    let _ = overlay.set_always_on_top(true);
    let _ = overlay.set_skip_taskbar(true);

    let app = overlay.app_handle();
    if let Some(monitor) = crate::display_geometry::monitor_under_cursor(app)
        .or_else(|| overlay.current_monitor().ok().flatten())
    {
        let bounds = crate::display_geometry::monitor_bounds(&monitor);
        let _ = crate::display_geometry::set_window_origin(overlay, bounds.x, bounds.y);
        let _ = crate::display_geometry::set_window_size(overlay, bounds.width, bounds.height);
    }

    #[cfg(target_os = "macos")]
    {
        // Simple fullscreen covers the menu bar and Dock in place, no Space transition.
        let _ = overlay.set_simple_fullscreen(true);
    }
}

fn hide_region_selector(overlay: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    let _ = overlay.set_simple_fullscreen(false);
    let _ = overlay.hide();
}

#[tauri::command]
pub fn handle_capture_action(app: AppHandle, action: String) {
    handle_hotkey_action(&app, &action);
}

#[tauri::command]
pub fn open_main_route(app: AppHandle, route: String) {
    let route = if route.starts_with("/settings") {
        "/settings"
    } else if route == "/capture-window" {
        route.as_str()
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
    let _ = crate::countdown::close_countdown(app);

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

    // The single-instance listener blocks its runtime thread on the next
    // read, so a task spawned from that callback can sit queued. Change the route and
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
