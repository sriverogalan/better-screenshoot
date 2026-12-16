mod app_log;
mod capture_prep;
mod capture_session;
mod commands;
mod countdown;
mod deep_link;
mod desktop_cleanup;
mod display_geometry;
mod errors;
mod instance_forward;
mod shortcuts;
mod state;
mod system_capture;
mod system_shortcuts;
mod tray;
mod window_activation;
mod window_front;
mod window_layout;

use tauri::{Emitter, Manager};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_single_instance::init as single_instance;

use state::{load_settings, save_settings, AppState};

/// Unsticks the macOS single-instance listener. Its accept loop reads with a
/// blocking call on the async runtime, so a capture or window task spawned from
/// that callback sits queued until some other connection arrives.
#[cfg(target_os = "macos")]
fn wake_instance_listener() {
    std::thread::spawn(|| {
        use std::io::Write;
        let Ok(mut stream) = std::os::unix::net::UnixStream::connect(
            "/tmp/com_betterscreenshoot_app_si.sock",
        ) else {
            return;
        };
        let _ = stream.write_all(b"/\0\0better-screenshoot\0betterscreenshoot://noop");
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    instance_forward::forward_to_primary_instance();

    let app_state = AppState::new();

    tauri::Builder::default()
        .manage(app_state)
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_sql::Builder::default()
                .add_migrations(
                    "sqlite:better-screenshoot.db",
                    commands::history::migrations(),
                )
                .build(),
        )
        .plugin(single_instance(|app, args, _cwd| {
            if let Some(url) = args.iter().find(|a| a.starts_with("betterscreenshoot://")) {
                // `noop` is the wake-up below, not a user action.
                if url != "betterscreenshoot://noop" {
                    deep_link::handle_deep_link(app, vec![url.clone()]);
                    // The single-instance listener blocks its runtime thread on
                    // the next read, so the task just spawned above is not polled
                    // until another connection arrives. Poke it.
                    #[cfg(target_os = "macos")]
                    wake_instance_listener();
                }
            } else if !capture_session::is_active_fresh() {
                if let Some(main) = app.get_webview_window("main") {
                    let hub_epoch = capture_session::current_hub_show_epoch();
                    let main_handle = main.clone();
                    tauri::async_runtime::spawn(async move {
                        if !capture_session::should_show_hub(hub_epoch) {
                            return;
                        }
                        let _ = window_layout::prepare_main_hub_window(&main_handle);
                        if !capture_session::should_show_hub(hub_epoch) {
                            return;
                        }
                        crate::window_front::bring_window_to_front(&main_handle).await;
                    });
                }
            }
        }))
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            load_settings(&handle, state.inner())?;
            // A crash during a capture could have left the desktop icons hidden.
            desktop_cleanup::restore_if_left_hidden(&handle);
            tray::setup_tray(&handle)?;

            #[cfg(target_os = "macos")]
            if let Some(menubar) = handle.get_webview_window("menubar") {
                let _ = window_vibrancy::apply_vibrancy(
                    &menubar,
                    window_vibrancy::NSVisualEffectMaterial::Menu,
                    None,
                    Some(13.0),
                );
            }

            if let Some(message) = commands::reconcile_system_capture(&handle, state.inner())? {
                let _ = handle.emit("system-capture-drift", message);
            }

            shortcuts::register_hotkeys(&handle)?;

            #[cfg(any(target_os = "linux", target_os = "windows"))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = app.deep_link().register("betterscreenshoot");
            }

            if let Some(main) = app.get_webview_window("main") {
                let _ = window_layout::prepare_main_hub_window(&main);
                window_activation::activate_app_for_window(&handle);
                let _ = main.show();
                let _ = main.set_focus();
            }

            // Warm up the editor webview (Tauri may defer loading if it was never shown).
            if let Some(editor) = app.get_webview_window("editor") {
                window_activation::activate_app_for_window(&handle);
                let _ = editor.show();
                let _ = editor.hide();
            }

            // macOS delivers betterscreenshoot:// to the running app as an
            // open-url event. The single-instance callback only sees a second
            // process, which Launch Services does not start for a URL.
            let link_handle = handle.clone();
            app.deep_link().on_open_url(move |event| {
                let urls = event
                    .urls()
                    .into_iter()
                    .map(|url| url.to_string())
                    .collect();
                deep_link::handle_deep_link(&link_handle, urls);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_displays,
            commands::capture_screen,
            commands::capture_region,
            commands::get_overlay_preview,
            commands::complete_area_capture,
            commands::capture_area_interactive,
            commands::capture_via_portal,
            commands::list_capture_windows,
            commands::capture_window,
            commands::capture_scroll_region,
            commands::capture_gif_region,
            commands::start_region_tool,
            commands::pending_region_tool,
            commands::clear_pending_region_tool,
            commands::complete_region_tool,
            commands::pin_capture,
            commands::pin_capture_data,
            commands::close_pin_window,
            commands::extract_text,
            commands::ocr_supported,
            commands::desktop_cleanup_supported,
            commands::copy_text_to_clipboard,
            commands::peek_pending_capture,
            commands::take_pending_capture,
            commands::clear_pending_capture,
            commands::open_pending_capture_in_editor,
            commands::open_capture_in_editor,
            commands::read_capture_data_url,
            commands::discard_capture,
            commands::estimate_image_sizes,
            commands::encode_png_to_jpeg,
            commands::copy_image_to_clipboard,
            commands::save_image_to_disk,
            commands::save_image_with_dialog,
            commands::get_history,
            commands::delete_history_item,
            commands::set_capture_favorite,
            commands::set_capture_tags,
            commands::list_tags,
            commands::get_settings,
            commands::update_settings,
            commands::reload_settings,
            commands::pick_directory,
            commands::validate_license_key,
            commands::upload_for_share,
            commands::set_launch_at_login,
            commands::get_capture_status,
            commands::request_screen_capture_permission,
            commands::reset_screen_capture_permission,
            commands::open_screen_recording_settings,
            commands::open_system_screenshot_shortcuts_settings,
            commands::get_system_capture_status,
            commands::set_system_capture_mode,
            window_layout::reset_editor_window_layout,
            window_layout::reset_main_window_layout,
            window_layout::exit_main_editor_mode,
            shortcuts::handle_capture_action,
            shortcuts::open_main_route,
            shortcuts::request_overlay_preview,
            shortcuts::close_region_selector,
            tray::update_tray_tooltip,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            match event {
                tauri::RunEvent::ExitRequested { api, code, .. } => {
                    // Keep running from the tray when all windows close, but
                    // let explicit exits (quit button / app.exit) through.
                    if code.is_none() {
                        api.prevent_exit();
                    }
                }
                tauri::RunEvent::WindowEvent { label, event, .. } => {
                    if label == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                        let state = app.state::<AppState>();
                        let _ = save_settings(app, state.inner());
                    }
                }
                _ => {}
            }
        });
}
