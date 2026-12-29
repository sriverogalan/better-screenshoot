//! Global shortcuts and the capture actions behind them. The library, the menu bar panel,
//! the URL scheme and the CLI all go through [`handle_hotkey_action`].

use std::future::Future;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::capture_session::{self, CaptureSessionGuard, SessionCheck};
use crate::countdown::CountdownOutcome;
use crate::commands::capture::{
    capture_from_png_bytes, display_under_cursor, finalize_capture, grab_region,
};
use crate::errors::{parse_invoke_error, AppErrorPayload};
use crate::state::{AppSettings, AppState, HotkeyConfig, RegionSelector};
use crate::system_capture::Selection;
use crate::{capture_prep, last_region, recorder, region_selector, region_text, window_layout};

/// Actions whose shortcut could not be registered last time, by settings key
/// (`capture_area`, ...). The settings show a warning next to each one.
static FAILED_HOTKEYS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The page the library should open on. Events only reach a page that has loaded, so until
/// the library asks for it the last route waits here.
struct StartRoute {
    library_loaded: bool,
    route: Option<String>,
}

impl StartRoute {
    fn ask(&mut self, route: &str) {
        if !self.library_loaded {
            self.route = Some(route.to_string());
        }
    }

    fn take(&mut self) -> Option<String> {
        self.library_loaded = true;
        self.route.take()
    }
}

static START_ROUTE: Mutex<StartRoute> = Mutex::new(StartRoute {
    library_loaded: false,
    route: None,
});

fn start_route() -> std::sync::MutexGuard<'static, StartRoute> {
    START_ROUTE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Hands the library, once it listens for routes, the one it missed while loading.
#[tauri::command]
pub fn take_start_route() -> Option<String> {
    start_route().take()
}

/// Registers every shortcut in the settings and returns the settings keys of the ones that
/// failed, usually because another app already uses that combination.
///
/// A failure is logged and kept for [`get_hotkey_failures`]; it never stops the others.
/// Saved shortcuts are registered as they are, even ones the recorder would now reject.
pub fn register_hotkeys(app: &AppHandle) -> Result<Vec<String>, String> {
    let hotkeys = setting(app, |settings| settings.hotkeys.clone());
    let _ = app.global_shortcut().unregister_all();

    let failed = register_each(&hotkey_entries(&hotkeys), |shortcut, action| {
        let handle = app.clone();
        app.global_shortcut()
            .on_shortcut(shortcut, move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    handle_hotkey_action(&handle, action);
                }
            })
            .map_err(|error| error.to_string())
    });

    *FAILED_HOTKEYS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = failed.clone();
    let _ = app.emit("hotkey-failures-changed", &failed);
    Ok(failed)
}

/// Settings key, shortcut and action of every global shortcut.
fn hotkey_entries(hotkeys: &HotkeyConfig) -> [(&'static str, String, &'static str); 8] {
    [
        ("capture_area", hotkeys.capture_area.clone(), "capture-area"),
        ("capture_repeat", hotkeys.capture_repeat.clone(), "capture-repeat"),
        ("capture_screen", hotkeys.capture_screen.clone(), "capture-screen"),
        ("capture_window", hotkeys.capture_window.clone(), "capture-window"),
        ("capture_scroll", hotkeys.capture_scroll.clone(), "capture-scroll"),
        ("capture_gif", hotkeys.capture_gif.clone(), "capture-gif"),
        ("capture_text", hotkeys.capture_text.clone(), "capture-text"),
        ("open_history", hotkeys.open_history.clone(), "open-history"),
    ]
}

/// Registers each non-empty shortcut and collects the settings keys that failed.
fn register_each(
    entries: &[(&'static str, String, &'static str)],
    mut register: impl FnMut(&str, &'static str) -> Result<(), String>,
) -> Vec<String> {
    let mut failed = Vec::new();
    for (key, shortcut, action) in entries {
        let shortcut = shortcut.trim();
        if shortcut.is_empty() {
            continue;
        }
        if let Err(error) = register(shortcut, action) {
            crate::app_warn!("shortcut {shortcut} for {action} was not registered: {error}");
            failed.push((*key).to_string());
        }
    }
    failed
}

/// Settings keys of the shortcuts that failed to register last time.
#[tauri::command]
pub fn get_hotkey_failures() -> Vec<String> {
    FAILED_HOTKEYS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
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
        "capture-repeat" => repeat_last_region(app),
        "capture-window" => start_window_capture(app),
        "capture-screen" => start_screen_capture(app),
        "capture-scroll" => start_region_tool(app, "scroll"),
        "capture-gif" => start_region_tool(app, "gif"),
        "capture-text" => start_text_capture(app),
        "open-history" => show_main_window(app, "/history"),
        _ => {}
    }
}

/// Runs a still capture from start to finish and shows it.
fn run_capture<F, Fut>(app: &AppHandle, take: F)
where
    F: FnOnce(AppHandle, SessionCheck) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Option<capture_core::CaptureImage>, String>> + Send,
{
    let app = app.clone();
    on_own_thread(async move {
        if let Some((image, _session)) = take_picture(&app, take).await {
            if let Err(error) = finalize_capture(&app, image).await {
                capture_failed(&app, &error);
            }
        }
    });
}

/// The single-instance listener blocks a runtime worker on its next read, so a task spawned
/// from that callback does not start. A thread always does.
fn on_own_thread(task: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || tauri::async_runtime::block_on(task));
}

/// Takes a picture with the app out of the way. The capture lasts until the guard goes.
///
/// `take` returns the image, or `None` if the user cancelled; then, and on any error, the
/// windows that were open come back. It gets a [`SessionCheck`] so it can stop before
/// touching the screen once the user has asked for something else.
async fn take_picture<F, Fut>(
    app: &AppHandle,
    take: F,
) -> Option<(capture_core::CaptureImage, CaptureSessionGuard)>
where
    F: FnOnce(AppHandle, SessionCheck) -> Fut,
    Fut: Future<Output = Result<Option<capture_core::CaptureImage>, String>>,
{
    region_selector::dismiss(app);
    let session = CaptureSessionGuard::begin(app);
    if !session.is_owner() {
        return None;
    }
    if !crate::commands::permissions::capture_allowed(app) {
        report_capture_error(app, &AppErrorPayload::new("macosPermissionRequired"));
        return None;
    }

    capture_prep::hide_app_windows_before_capture(app).await;
    let taken = take(app.clone(), session.check()).await;
    // The user opened the library or the settings meanwhile.
    if !session.is_current() {
        return None;
    }
    match taken {
        Ok(Some(image)) => return Some((image, session)),
        Ok(None) => capture_prep::go_back(app),
        Err(error) => capture_failed(app, &error),
    }
    None
}

fn capture_failed(app: &AppHandle, error: &str) {
    capture_prep::restore_hidden_windows(app);
    crate::app_warn!("the capture failed: {error}");
    report_capture_error(app, &parse_invoke_error(error));
}

/// Shows an error where the user can read it: the library, opened if needed.
pub fn report_capture_error(app: &AppHandle, error: &AppErrorPayload) {
    if let Some(library) = app.get_webview_window("main") {
        window_layout::bring_to_this_space(&library);
    }
    window_layout::present_hub(app);
    let _ = app.emit("capture-error", error);
}

/// Runs the capture delay. `false` when the capture must not go ahead: the countdown was
/// cancelled, or the user opened the library or the settings meanwhile.
async fn wait_for_delay(app: &AppHandle, session: SessionCheck) -> bool {
    let seconds = setting(app, |settings| {
        crate::countdown::clamp_delay(settings.capture_delay_secs)
    });
    let outcome = crate::countdown::run_countdown(app, seconds).await;
    outcome == CountdownOutcome::Finished && session.is_current()
}

fn start_screen_capture(app: &AppHandle) {
    run_capture(app, |app, session| async move {
        // A delay only makes sense once the app is out of the way: the user uses those
        // seconds to open a menu or trigger a hover state.
        if !wait_for_delay(&app, session).await {
            return Ok(None);
        }
        let without_icons = setting(&app, |settings| settings.hide_desktop_icons);
        tauri::async_runtime::spawn_blocking(move || {
            let provider = &app.state::<AppState>().provider;
            let display = display_under_cursor(&app);
            match &display {
                Some(display) => crate::app_trace!(
                    "capturing the display of {}x{} at {},{}",
                    display.width,
                    display.height,
                    display.x,
                    display.y
                ),
                None => crate::app_warn!("no display under the mouse, capturing the main one"),
            }
            match display {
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
    if setting(app, |settings| settings.region_selector) == RegionSelector::App {
        return start_region_tool(app, "area");
    }
    run_capture(app, |app, _session| async move {
        let image = pick_area(app).await?;
        if image.is_some() {
            last_region::forget();
        }
        Ok(image)
    });
}

/// Captures the last region again. Without one, or when its screen has changed, the user
/// picks it with the app's selector, which remembers it for the next time.
fn repeat_last_region(app: &AppHandle) {
    let displays = app.state::<AppState>().provider.list_displays();
    match last_region::place(&displays.unwrap_or_default()) {
        Some((display_id, region)) => run_capture(app, move |app, _session| async move {
            grab_region(&app, display_id, region).await.map(Some)
        }),
        None => start_region_tool(app, "area"),
    }
}

#[cfg(target_os = "macos")]
async fn pick_area(app: AppHandle) -> Result<Option<capture_core::CaptureImage>, String> {
    crate::system_capture::capture_interactive(&app, Selection::Area)
        .await?
        .map(capture_from_png_bytes)
        .transpose()
}

/// Copies the text or the QR code of a region. Nothing is saved.
#[cfg(target_os = "macos")]
fn start_text_capture(app: &AppHandle) {
    let app = app.clone();
    on_own_thread(async move {
        let picture = take_picture(&app, |app, _session| pick_area(app)).await;
        if let Some((image, session)) = picture {
            // Reading can take a while: the user is free to go on, or to capture again.
            capture_prep::go_back(&app);
            drop(session);
            region_text::copy_from(&app, image.png_bytes).await;
        }
    });
}

#[cfg(target_os = "macos")]
fn start_window_capture(app: &AppHandle) {
    run_capture(app, |app, session| async move {
        // Without this check the window picker opened after the user had cancelled.
        if !wait_for_delay(&app, session).await {
            return Ok(None);
        }
        crate::system_capture::capture_interactive(&app, Selection::Window)
            .await?
            .map(capture_from_png_bytes)
            .transpose()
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
    start_route().ask(route);
    let _ = app.emit_to("main", "navigate", route);
    window_layout::present_hub(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> HotkeyConfig {
        HotkeyConfig {
            capture_area: "CommandOrControl+Shift+X".into(),
            capture_repeat: "CommandOrControl+Shift+Option+R".into(),
            capture_screen: "CommandOrControl+Shift+Option+S".into(),
            capture_window: "".into(),
            capture_scroll: "CommandOrControl+Shift+Option+L".into(),
            capture_gif: "CommandOrControl+Shift+Option+G".into(),
            capture_text: "CommandOrControl+Shift+Option+T".into(),
            open_history: "Control+Shift+H".into(),
        }
    }

    #[test]
    fn a_route_waits_only_until_the_library_has_loaded() {
        let mut start = StartRoute { library_loaded: false, route: None };
        start.ask("/history");
        start.ask("/settings");
        assert_eq!(start.take().as_deref(), Some("/settings"));
        assert_eq!(start.take(), None);
        // From here on the event is enough. Kept, it would come back on a reload.
        start.ask("/settings");
        assert_eq!(start.take(), None);
    }

    #[test]
    fn reports_only_the_shortcuts_that_failed() {
        let mut registered = Vec::new();
        let failed = register_each(&hotkey_entries(&config()), |shortcut, action| {
            registered.push(action);
            if shortcut == "CommandOrControl+Shift+Option+S" || action == "open-history" {
                Err("already taken".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(failed, vec!["capture_screen", "open_history"]);
        assert_eq!(
            registered,
            vec![
                "capture-area",
                "capture-repeat",
                "capture-screen",
                "capture-scroll",
                "capture-gif",
                "capture-text",
                "open-history"
            ],
            "one failure does not stop the rest, and an empty shortcut is skipped"
        );
    }

    #[test]
    fn nothing_failed_means_an_empty_list() {
        let failed = register_each(&hotkey_entries(&config()), |_, _| Ok(()));
        assert!(failed.is_empty());
    }

    #[test]
    fn the_panel_opens_only_known_pages() {
        assert_eq!(main_route("/settings/updates"), "/settings/updates");
        assert_eq!(main_route("/settings"), "/settings");
        assert_eq!(main_route("/settings/anything"), "/settings");
        assert_eq!(main_route("/history"), "/history");
        assert_eq!(main_route("https://example.com"), "/history");
    }
}
