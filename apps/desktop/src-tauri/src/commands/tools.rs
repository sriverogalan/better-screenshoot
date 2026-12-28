//! What can be done with a capture besides saving it: reading its text and pinning it.

use std::path::PathBuf;

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

use crate::commands::capture::work_dir;
use crate::errors::{app_error, AppErrorPayload};

#[derive(Debug, Serialize)]
pub struct ExtractedText {
    pub text: String,
    /// Number of text blocks Vision found. Zero means the capture had no text.
    pub blocks: usize,
}

/// Recognizes the text of an image sent as raw bytes.
#[tauri::command]
pub async fn extract_text(request: Request<'_>) -> Result<ExtractedText, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(app_error("readImageFailed"));
    };
    let bytes = bytes.clone();

    let result = tauri::async_runtime::spawn_blocking(move || capture_core::recognize_png(&bytes))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| {
            AppErrorPayload::new("textRecognitionFailed")
                .with_detail("message", error.to_string())
                .to_invoke_error()
        })?;

    Ok(ExtractedText {
        blocks: result.blocks.len(),
        text: result.text,
    })
}

/// Copies plain text to the system clipboard.
#[tauri::command]
pub fn copy_text_to_clipboard(app: AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    app.clipboard()
        .write_text(text)
        .map_err(|_| app_error("clipboardCopyFailed"))
}

/// Shows a captured image in a floating, always-on-top window.
#[tauri::command]
pub async fn pin_capture(app: AppHandle, file_path: String) -> Result<(), String> {
    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err(app_error("readImageFailed"));
    }

    let (width, height) =
        image::image_dimensions(&path).map_err(|_| app_error("readImageFailed"))?;
    // Size and place the pin on the same screen, the one under the pointer.
    let monitor = crate::display_geometry::monitor_under_cursor(&app)
        .or_else(|| app.primary_monitor().ok().flatten());
    let (logical_width, logical_height) = pin_window_size(monitor.as_ref(), width, height);

    let label = format!("pin-{}", &Uuid::new_v4().to_string()[..8]);
    let url = format!(
        "/pin?src={}&width={logical_width}&height={logical_height}",
        urlencoding::encode(&file_path)
    );

    let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title("Better Screenshoot")
        .inner_size(logical_width, logical_height)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        // The page has its own handles, see `resize_pin`. macOS would maximize a resizable
        // window on a double click, and tile it when dragged to the edge of the screen.
        .resizable(false)
        .focused(false)
        .focusable(false)
        // It can be dragged or closed at once from any app.
        .accept_first_mouse(true)
        .shadow(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;

    if let Some((x, y)) = pin_window_origin(&app, monitor.as_ref(), logical_width, logical_height) {
        let _ = crate::display_geometry::set_window_origin(&window, x, y);
    }
    crate::floating_window::prepare(&window);
    crate::native::watch_pointer(&window, PIN_POINTER_EVENT);
    // The user has just asked for it, so Esc closes it.
    crate::floating_window::show_with_keyboard(&window);
    Ok(())
}

/// Pins an image that only exists in the editor, sent as raw PNG bytes.
#[tauri::command]
pub async fn pin_capture_data(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(app_error("readImageFailed"));
    };
    let path = work_dir(&app, "pins")?.join(format!("pin-{}.png", Uuid::new_v4()));
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    pin_capture(app, path.to_string_lossy().to_string()).await
}

/// Tells a pin whether the pointer is over it.
const PIN_POINTER_EVENT: &str = "pin-pointer";

/// Resizes the pin that calls it, as close to this size as its screen allows. `hold` is the
/// point that stays still, as a share of the width and the height from the top left corner,
/// unless `keep_on_screen` has to move the pin to show all of it.
#[tauri::command]
pub fn resize_pin(
    window: WebviewWindow,
    width: f64,
    height: f64,
    hold: (f64, f64),
    keep_on_screen: bool,
) -> Result<(), String> {
    if !window.label().starts_with("pin-") {
        return Err("not a pin window".into());
    }
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let room = monitor.map(|monitor| {
        let area = crate::display_geometry::monitor_work_area(&monitor);
        (area.width, area.height)
    });
    let size = resized_pin(width, height, room).ok_or("not a valid size")?;
    crate::native::resize_around(&window, size, hold, keep_on_screen);
    Ok(())
}

/// Closes the pin window that owns `label`.
#[tauri::command]
pub fn close_pin_window(app: AppHandle, label: String) -> Result<(), String> {
    if !label.starts_with("pin-") {
        return Err("not a pin window".into());
    }
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.close();
        crate::hand_focus_back(&app);
    }
    Ok(())
}

/// Pinned images never cover more than this share of the screen.
const PIN_MAX_SCREEN_SHARE: f64 = 0.82;
/// Room for the close button, also in captures of a single line.
const PIN_MIN_WIDTH: f64 = 120.0;
const PIN_MIN_HEIGHT: f64 = 40.0;

/// `width` x `height`, or the closest size with the same shape that fits in `room` and still
/// has a place for the close button.
fn resized_pin(width: f64, height: f64, room: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let valid = |side: f64| side.is_finite() && side >= 1.0;
    if !valid(width) || !valid(height) {
        return None;
    }
    let largest = room.map_or(f64::INFINITY, |(room_width, room_height)| {
        (room_width / width).min(room_height / height)
    });
    let smallest = (PIN_MIN_WIDTH / width).max(PIN_MIN_HEIGHT / height);
    let scale = 1.0_f64.min(largest).max(smallest);
    Some(((width * scale).round(), (height * scale).round()))
}

fn pin_window_size(monitor: Option<&Monitor>, width: u32, height: u32) -> (f64, f64) {
    let scale = monitor.map(|monitor| monitor.scale_factor()).unwrap_or(1.0);
    let screen = monitor.map(|monitor| {
        let size = monitor.size();
        (
            size.width as f64 / monitor.scale_factor(),
            size.height as f64 / monitor.scale_factor(),
        )
    });
    pin_size_on_screen(width, height, scale, screen)
}

/// Window size, in points, for an image of `width` x `height` pixels shown on a screen
/// with this scale and size in points.
fn pin_size_on_screen(
    width: u32,
    height: u32,
    scale: f64,
    screen: Option<(f64, f64)>,
) -> (f64, f64) {
    let scale = scale.max(1.0);
    let logical_width = width as f64 / scale;
    let logical_height = height as f64 / scale;
    let (screen_width, screen_height) = screen.unwrap_or((logical_width, logical_height));
    fit_pin_size(
        logical_width,
        logical_height,
        screen_width * PIN_MAX_SCREEN_SHARE,
        screen_height * PIN_MAX_SCREEN_SHARE,
    )
}

fn pin_window_origin(
    app: &AppHandle,
    monitor: Option<&Monitor>,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    let (x, y) = crate::display_geometry::cursor_point(app)?;
    let area = crate::display_geometry::monitor_work_area(monitor?);
    Some(crate::display_geometry::popover_origin(
        crate::display_geometry::DesktopRect {
            x,
            y,
            width: 0.0,
            height: 0.0,
        },
        (width, height),
        area,
    ))
}

/// Scales `(width, height)` down until it fits inside `(max_width, max_height)`.
fn fit_pin_size(width: f64, height: f64, max_width: f64, max_height: f64) -> (f64, f64) {
    let width = width.max(PIN_MIN_WIDTH);
    let height = height.max(PIN_MIN_HEIGHT);
    let scale = (max_width / width).min(max_height / height).min(1.0);
    (
        (width * scale).round().max(PIN_MIN_WIDTH),
        (height * scale).round().max(PIN_MIN_HEIGHT),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_pin_size_keeps_small_images_at_native_size() {
        assert_eq!(fit_pin_size(400.0, 300.0, 1000.0, 800.0), (400.0, 300.0));
    }

    #[test]
    fn fit_pin_size_scales_down_wide_images() {
        let (width, height) = fit_pin_size(3000.0, 1000.0, 1000.0, 1000.0);
        assert_eq!(width, 1000.0);
        assert_eq!(height, 333.0);
    }

    #[test]
    fn fit_pin_size_scales_down_tall_images() {
        let (width, height) = fit_pin_size(500.0, 4000.0, 1000.0, 500.0);
        assert_eq!(height, 500.0);
        assert!(width < 500.0);
    }

    #[test]
    fn pin_size_follows_the_scale_of_the_screen_it_is_shown_on() {
        // 800 x 600 points captured on a 1x screen and pinned there.
        assert_eq!(
            pin_size_on_screen(800, 600, 1.0, Some((1920.0, 1080.0))),
            (800.0, 600.0)
        );
        // The same points captured on a Retina screen and pinned there.
        assert_eq!(
            pin_size_on_screen(1600, 1200, 2.0, Some((1512.0, 982.0))),
            (800.0, 600.0)
        );
    }

    #[test]
    fn pin_size_is_limited_by_the_screen_it_is_shown_on() {
        let (width, height) = pin_size_on_screen(3000, 1000, 1.0, Some((1000.0, 1000.0)));
        assert_eq!(width, 820.0);
        assert_eq!(height, 273.0);
    }

    #[test]
    fn fit_pin_size_never_returns_a_degenerate_window() {
        let (width, height) = fit_pin_size(1.0, 1.0, 0.5, 0.5);
        assert!(width >= PIN_MIN_WIDTH);
        assert!(height >= PIN_MIN_HEIGHT);
    }

    #[test]
    fn a_pin_takes_the_size_it_is_given_when_it_fits() {
        let room = Some((1512.0, 900.0));
        assert_eq!(resized_pin(900.0, 600.0, room), Some((900.0, 600.0)));
        assert_eq!(resized_pin(300.0, 200.0, room), Some((300.0, 200.0)));
    }

    #[test]
    fn a_pin_grows_only_up_to_its_screen_and_keeps_its_shape() {
        let room = Some((1200.0, 900.0));
        assert_eq!(resized_pin(3000.0, 1500.0, room), Some((1200.0, 600.0)));
        assert_eq!(resized_pin(1000.0, 3000.0, room), Some((300.0, 900.0)));
    }

    #[test]
    fn a_pin_always_has_room_for_its_close_button() {
        let room = Some((1200.0, 900.0));
        assert_eq!(resized_pin(60.0, 40.0, room), Some((120.0, 80.0)));
        assert_eq!(resized_pin(200.0, 10.0, room), Some((800.0, 40.0)));
        // Too long and flat for both limits: the button wins.
        assert_eq!(resized_pin(4000.0, 40.0, room), Some((4000.0, 40.0)));
    }

    #[test]
    fn a_pin_refuses_a_size_that_is_not_one() {
        for side in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(resized_pin(side, 100.0, None), None);
            assert_eq!(resized_pin(100.0, side, None), None);
        }
    }
}
