//! Where the library and the editor windows appear, and how big they are.

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::display_geometry::{self, DesktopRect};

/// Space the editor needs around the image: tool rail, toolbar and breathing room.
const EDITOR_CHROME: (f64, f64) = (188.0 + 64.0, 52.0 + 64.0);
const EDITOR_MIN: (f64, f64) = (960.0, 640.0);
/// Share of the screen the editor may take. It stays a window, not a takeover.
const EDITOR_MAX_SHARE: f64 = 0.92;

/// Centers the window on the monitor under the cursor unless it is already there, so it
/// appears on the screen the user is working on.
pub fn move_to_active_monitor(window: &WebviewWindow) -> Result<(), String> {
    let Some(monitor) = display_geometry::monitor_under_cursor(window.app_handle()) else {
        return Ok(());
    };
    if display_geometry::window_is_on_monitor(window, &monitor) {
        return Ok(());
    }
    let Some(bounds) = display_geometry::window_bounds(window) else {
        return Ok(());
    };
    let area = display_geometry::monitor_work_area(&monitor);
    let (x, y) = display_geometry::centered_origin((bounds.width, bounds.height), area);
    display_geometry::set_window_origin(window, x, y).map_err(|e| e.to_string())
}

/// Sizes the editor to the image and centers it on the screen in use.
pub fn fit_editor_window(window: &WebviewWindow, image_width: u32, image_height: u32) {
    let app = window.app_handle();
    let Some(monitor) = display_geometry::monitor_under_cursor(app)
        .or_else(|| window.primary_monitor().ok().flatten())
    else {
        return;
    };
    let area = display_geometry::monitor_work_area(&monitor);
    let scale = if cfg!(target_os = "macos") {
        monitor.scale_factor().max(1.0)
    } else {
        1.0
    };
    let (width, height) = editor_size(
        (image_width as f64 / scale, image_height as f64 / scale),
        area,
    );
    let (x, y) = display_geometry::centered_origin((width, height), area);
    let _ = display_geometry::set_window_origin(window, x, y);
    let _ = display_geometry::set_window_size(window, width, height);
}

fn editor_size(image: (f64, f64), area: DesktopRect) -> (f64, f64) {
    let fit = |image: f64, chrome: f64, min: f64, available: f64| {
        let max = (available * EDITOR_MAX_SHARE).round();
        (image + chrome).clamp(min.min(max), max).round()
    };
    (
        fit(image.0, EDITOR_CHROME.0, EDITOR_MIN.0, area.width),
        fit(image.1, EDITOR_CHROME.1, EDITOR_MIN.1, area.height),
    )
}

/// Shows the library. A window the user can already see stays where they put it; a hidden
/// one reappears on the screen they are working on.
pub fn present_hub(app: &AppHandle) {
    let Some(main) = app.get_webview_window("main") else {
        return;
    };
    if !main.is_visible().unwrap_or(false) {
        let _ = move_to_active_monitor(&main);
    }
    crate::window_activation::activate_app_for_window(app);
    let _ = main.unminimize();
    let _ = main.show();
    let _ = main.set_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: DesktopRect = DesktopRect {
        x: 0.0,
        y: 33.0,
        width: 1728.0,
        height: 1084.0,
    };

    #[test]
    fn a_small_capture_gets_a_comfortable_window() {
        assert_eq!(editor_size((120.0, 60.0), AREA), EDITOR_MIN);
    }

    #[test]
    fn a_medium_capture_is_shown_at_its_real_size() {
        assert_eq!(editor_size((1000.0, 700.0), AREA), (1252.0, 816.0));
    }

    #[test]
    fn a_huge_capture_stays_inside_the_screen() {
        let (width, height) = editor_size((1728.0, 9000.0), AREA);
        assert!(width <= AREA.width && height <= AREA.height);
    }

    #[test]
    fn a_tiny_screen_never_panics() {
        let area = DesktopRect {
            width: 640.0,
            height: 480.0,
            ..AREA
        };
        let (width, height) = editor_size((3000.0, 3000.0), area);
        assert!(width <= 640.0 && height <= 480.0);
    }
}
