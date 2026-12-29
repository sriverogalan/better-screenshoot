//! What can be done with a capture besides saving it: reading its text and pinning it.

use std::path::PathBuf;

use capture_core::OcrResult;
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

use crate::commands::capture::work_dir;
use crate::errors::{app_error, AppErrorPayload};

#[derive(Debug, Serialize)]
pub struct ExtractedText {
    /// Everything that was read. Empty means the capture had no text.
    pub text: String,
    /// The same, line by line, with the place of each word.
    pub lines: Vec<ExtractedLine>,
}

#[derive(Debug, Serialize)]
pub struct ExtractedLine {
    pub paragraph_start: bool,
    pub words: Vec<ExtractedWord>,
}

/// Its box goes from 0 to 1 over the size of the image, from the top left.
#[derive(Debug, Serialize)]
pub struct ExtractedWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<OcrResult> for ExtractedText {
    fn from(result: OcrResult) -> Self {
        let (width, height) = (result.width.max(1) as f64, result.height.max(1) as f64);
        let lines = result
            .lines
            .into_iter()
            .map(|line| ExtractedLine {
                paragraph_start: line.paragraph_start,
                words: line
                    .words
                    .into_iter()
                    .map(|word| ExtractedWord {
                        text: word.text,
                        x: word.x / width,
                        y: word.y / height,
                        width: word.width / width,
                        height: word.height / height,
                    })
                    .collect(),
            })
            .collect();
        Self {
            text: result.text,
            lines,
        }
    }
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

    Ok(result.into())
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
    let (picture_width, picture_height) = pin_picture_size(monitor.as_ref(), width, height);
    let (logical_width, logical_height) = window_for_picture(picture_width, picture_height);

    let label = format!("pin-{}", &Uuid::new_v4().to_string()[..8]);
    let url = format!(
        "/pin?src={}&width={picture_width}&height={picture_height}",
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

/// Shows the pin that calls it at `scale` times the size it was pinned at, `width` x `height`,
/// or as close to it as its screen allows. Returns the scale it has now. `hold` is the point
/// that stays still, as a share of the width and the height from the top left corner, unless
/// `keep_on_screen` has to move the pin to show all of it.
#[tauri::command]
pub fn resize_pin(
    window: WebviewWindow,
    width: f64,
    height: f64,
    scale: f64,
    hold: (f64, f64),
    keep_on_screen: bool,
) -> Result<f64, String> {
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
    let scale = allowed_scale((width, height), scale, room).ok_or("not a valid size")?;
    let size = window_for_picture(width * scale, height * scale);
    crate::native::resize_around(&window, size, hold, keep_on_screen);
    Ok(scale)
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
/// Room for the close button. The window of a thinner picture is larger than the picture.
const PIN_MIN_WINDOW_SIDE: f64 = 40.0;
/// A picture can be made smaller until its longest side is this long.
const PIN_MIN_LONGEST_SIDE: f64 = 120.0;

fn window_for_picture(width: f64, height: f64) -> (f64, f64) {
    (
        width.round().max(PIN_MIN_WINDOW_SIDE),
        height.round().max(PIN_MIN_WINDOW_SIDE),
    )
}

/// `scale`, or the closest one that fits in `room` and can still be seen.
fn allowed_scale(picture: (f64, f64), scale: f64, room: Option<(f64, f64)>) -> Option<f64> {
    let (width, height) = picture;
    let valid = |value: f64| value.is_finite() && value > 0.0;
    if !valid(width) || !valid(height) || !valid(scale) {
        return None;
    }
    let largest = room.map_or(f64::INFINITY, |(room_width, room_height)| {
        (room_width / width).min(room_height / height)
    });
    // A picture that was already smaller stays as it was.
    let smallest = (PIN_MIN_LONGEST_SIDE / width.max(height)).min(1.0);
    Some(scale.min(largest).max(smallest))
}

fn pin_picture_size(monitor: Option<&Monitor>, width: u32, height: u32) -> (f64, f64) {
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

/// Size, in points, for an image of `width` x `height` pixels shown on a screen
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
    let width = width.max(1.0);
    let height = height.max(1.0);
    let scale = (max_width / width).min(max_height / height).min(1.0);
    (width * scale, height * scale)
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
        assert_eq!(height.round(), 333.0);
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
        assert_eq!((width.round(), height.round()), (820.0, 273.0));
    }

    #[test]
    fn a_thin_picture_gets_a_wider_window_and_keeps_its_own_shape() {
        // A long scroll capture and a single line of text.
        assert_eq!(fit_pin_size(30.0, 600.0, 1000.0, 800.0), (30.0, 600.0));
        assert_eq!(window_for_picture(30.0, 600.0), (40.0, 600.0));
        assert_eq!(window_for_picture(500.0, 18.0), (500.0, 40.0));
        // Larger, neither has empty bands.
        assert_eq!(window_for_picture(60.0, 1200.0), (60.0, 1200.0));
        // Nor a small square.
        assert_eq!(window_for_picture(60.0, 60.0), (60.0, 60.0));
    }

    #[test]
    fn a_pin_takes_the_scale_it_is_given_when_it_fits() {
        let room = Some((1512.0, 900.0));
        assert_eq!(allowed_scale((600.0, 400.0), 1.5, room), Some(1.5));
        assert_eq!(allowed_scale((600.0, 400.0), 0.5, room), Some(0.5));
        assert_eq!(allowed_scale((60.0, 60.0), 4.0, room), Some(4.0));
    }

    #[test]
    fn a_pin_grows_only_up_to_its_screen() {
        let room = Some((1200.0, 900.0));
        assert_eq!(allowed_scale((600.0, 300.0), 9.0, room), Some(2.0));
        assert_eq!(allowed_scale((100.0, 300.0), 9.0, room), Some(3.0));
    }

    #[test]
    fn a_pin_never_gets_too_small_to_use() {
        let room = Some((1200.0, 900.0));
        assert_eq!(allowed_scale((600.0, 400.0), 0.01, room), Some(0.2));
        assert_eq!(allowed_scale((80.0, 800.0), 0.01, room), Some(0.15));
        // It was already smaller than that.
        assert_eq!(allowed_scale((60.0, 60.0), 0.01, room), Some(1.0));
    }

    #[test]
    fn a_pin_refuses_a_scale_that_is_not_one() {
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(allowed_scale((bad, 100.0), 1.0, None), None);
            assert_eq!(allowed_scale((100.0, bad), 1.0, None), None);
            assert_eq!(allowed_scale((100.0, 100.0), bad, None), None);
        }
    }
}
