mod app_log;
mod bundle_name;
mod capture_prep;
mod capture_session;
mod clipboard;
mod commands;
mod countdown;
mod data_backup;
mod deep_link;
mod desktop_cleanup;
mod display_geometry;
mod editor;
mod errors;
mod floating_window;
mod homebrew_record;
mod instance_forward;
mod native;
mod notice;
mod pointer;
mod recorder;
mod last_region;
mod region_selector;
mod region_text;
mod shortcuts;
mod startup_check;
mod startup_window;
mod state;
mod system_capture;
mod system_shortcuts;
mod thumbnail;
mod tray;
mod update_guard;
mod window_activation;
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
        let Ok(mut stream) =
            std::os::unix::net::UnixStream::connect("/tmp/com_betterscreenshoot_app_si.sock")
        else {
            return;
        };
        let _ = stream.write_all(b"/\0\0better-screenshoot\0betterscreenshoot://noop");
    });
}

/// Returns the user to the app they came from, unless they are in the library or the editor.
pub(crate) fn hand_focus_back(app: &tauri::AppHandle) {
    if !capture_prep::user_is_in_app(app) {
        native::activate_previous_app(app);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    bundle_name::close_old_app();
    instance_forward::forward_to_primary_instance();
    bundle_name::settle();

    let app_state = AppState::new();

    let mut app = tauri::Builder::default()
        .manage(app_state)
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name(startup_window::LOGIN_ITEM)
                .macos_launcher(MacosLauncher::LaunchAgent)
                .arg(startup_window::AUTOSTART_ARG)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_deep_link::init())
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
            } else if startup_window::started_at_login(&args) {
                // The login item never means "show me the app".
            } else if !capture_session::is_active() {
                // Opening the app again means "show me the app".
                shortcuts::show_main_window(app, "/history");
                #[cfg(target_os = "macos")]
                wake_instance_listener();
            }
        }))
        .plugin(startup_check::init())
        .setup(|app| {
            // An error here would end the app before the user sees anything, so each step
            // that fails is logged and the rest goes on without it.
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let settings_loaded = load_settings(&handle, state.inner());
            if let Err(error) = &settings_loaded {
                app_warn!("settings could not be read, using the defaults: {error}");
                startup_window::note_notice();
                if let Ok(path) = state::settings_path(&handle) {
                    startup_check::keep_unreadable_settings(&path);
                }
            }
            // A crash during a capture could have left the desktop icons hidden.
            desktop_cleanup::restore_if_left_hidden(&handle);
            if let Err(error) = tray::setup_tray(&handle) {
                app_warn!("no menu bar icon: {error}");
            }

            #[cfg(target_os = "macos")]
            if let Some(menubar) = handle.get_webview_window("menubar") {
                let _ = window_vibrancy::apply_vibrancy(
                    &menubar,
                    window_vibrancy::NSVisualEffectMaterial::Menu,
                    None,
                    Some(13.0),
                );
            }

            // Without the user's settings there is no telling what they chose for macOS.
            if settings_loaded.is_ok() {
                match commands::reconcile_system_capture(&handle, state.inner()) {
                    Ok(Some(message)) => {
                        // Shown in the library window, so that window has to open.
                        startup_window::note_notice();
                        let _ = handle.emit("system-capture-drift", message);
                    }
                    Ok(None) => {}
                    Err(error) => app_warn!("system shortcuts were not checked: {error}"),
                }
            }

            if let Err(error) = shortcuts::register_hotkeys(&handle) {
                app_warn!("no shortcuts: {error}");
            }

            for window in app.webview_windows().values() {
                native::disable_window_animation(window);
            }
            if let Some(menubar) = handle.get_webview_window("menubar") {
                native::make_non_activating(&menubar);
                native::show_on_every_space(&menubar);
                pointer::watch(&menubar);
            }
            region_selector::prepare(&handle);
            let launch_action = deep_link::launch_action(&handle);
            startup_window::present_at_start(
                &handle,
                launch_action.as_deref().is_some_and(deep_link::is_capture),
            );
            startup_window::refresh_login_item(&handle);
            commands::capture::clean_work_dirs(&handle);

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
            // The link that opened the app came before that listener.
            if let Some(action) = launch_action {
                deep_link::dispatch_action(&handle, &action);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                floating_window::lost_keyboard(window.app_handle(), window.label());
            }
            if let tauri::WindowEvent::Destroyed = event {
                pointer::window_closed(window.app_handle(), window.label());
            }
            let tauri::WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            match window.label() {
                "main" => {
                    api.prevent_close();
                    let _ = window.hide();
                    window_activation::leave_dock_if_unused(window.app_handle());
                    hand_focus_back(window.app_handle());
                }
                // The editor decides: it may have unsaved changes to ask about.
                editor::EDITOR_LABEL => {
                    api.prevent_close();
                    let _ = window.emit("editor-close-requested", ());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::complete_region_selection,
            commands::open_capture_in_editor,
            commands::discard_capture,
            commands::copy_edited_image,
            commands::copy_capture_file,
            commands::save_edited_image,
            commands::export_edited_image,
            commands::read_capture_data_url,
            commands::pin_capture,
            commands::pin_capture_data,
            commands::close_pin_window,
            commands::resize_pin,
            commands::extract_text,
            commands::copy_text_to_clipboard,
            editor::take_pending_capture,
            editor::close_editor,
            thumbnail::thumbnail_state,
            thumbnail::thumbnail_ready,
            thumbnail::close_thumbnail,
            thumbnail::edit_thumbnail,
            thumbnail::save_thumbnail,
            notice::notice_state,
            notice::notice_ready,
            floating_window::take_keyboard,
            pointer::set_pointer_shape,
            tray::dismiss_menubar_panel,
            recorder::recorder_state,
            recorder::recorder_advance,
            recorder::recorder_cancel,
            region_selector::region_selector_state,
            region_selector::cancel_region_selector,
            commands::get_history,
            commands::delete_history_item,
            commands::set_capture_favorite,
            commands::set_capture_tags,
            commands::list_tags,
            commands::get_settings,
            commands::update_settings,
            commands::pick_directory,
            commands::set_launch_at_login,
            commands::launches_at_login,
            commands::get_capture_status,
            commands::request_screen_capture_permission,
            commands::reset_screen_capture_permission,
            commands::open_screen_recording_settings,
            commands::get_system_capture_status,
            commands::set_system_capture_mode,
            shortcuts::handle_capture_action,
            shortcuts::open_main_route,
            shortcuts::take_start_route,
            startup_window::take_updated_from,
            shortcuts::get_hotkey_failures,
            tray::update_tray_tooltip,
            update_guard::prepare_update,
        ])
        .build(tauri::generate_context!())
        .unwrap_or_else(|error| {
            startup_check::report_failed_start(&error);
            std::process::exit(1);
        });
    // The library and the editor bring the Dock icon with them.
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    app.run(|app, event| {
        match event {
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                // Keep running from the tray when all windows close, but
                // let explicit exits (quit button / app.exit) through.
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            // Opening the app again from Finder, Spotlight or the Dock. macOS also counts
            // pinned captures as windows, so it cannot say whether there is one to go to.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } if !window_activation::work_window_is_visible(app) => {
                shortcuts::show_main_window(app, "/history")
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
