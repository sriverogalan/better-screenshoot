//! What can be done with a capture besides saving it: reading its text and pinning it.
//! Also the window list for systems without a window selector.

use std::path::PathBuf;

use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, Monitor, State, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use capture_core::types::WindowInfo;

use crate::commands::capture::work_dir;
use crate::errors::{app_error, AppErrorPayload};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ExtractedText {
    pub text: String,
    /// Number of text blocks Vision found. Zero means the capture had no text.
    pub blocks: usize,
    pub supported: bool,
}

/// Recognizes the text of an image sent as raw bytes.
#[tauri::command]
pub async fn extract_text(request: Request<'_>) -> Result<ExtractedText, String> {
    if !capture_core::is_ocr_supported() {
        return Ok(ExtractedText {
            text: String::new(),
            blocks: 0,
            supported: false,
        });
    }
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
        supported: true,
    })
}

/// `true` when this platform can extract text from a capture.
#[tauri::command]
pub fn ocr_supported() -> bool {
    capture_core::is_ocr_supported()
}

/// `true` when this platform can leave desktop icons out of a capture.
#[tauri::command]
pub fn desktop_cleanup_supported() -> bool {
    cfg!(target_os = "macos")
}

/// Copies plain text to the system clipboard.
#[tauri::command]
pub fn copy_text_to_clipboard(app: AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    app.clipboard()
        .write_text(text)
        .map_err(|_| app_error("clipboardCopyFailed"))
}

#[derive(Debug, Serialize)]
pub struct CaptureWindowEntry {
    pub id: u64,
    pub title: String,
    pub app_name: String,
    pub width: u32,
    pub height: u32,
    pub on_current_space: bool,
}

impl From<WindowInfo> for CaptureWindowEntry {
    fn from(window: WindowInfo) -> Self {
        Self {
            id: window.id,
            title: window.title,
            app_name: window.app_name,
            width: window.width,
            height: window.height,
            on_current_space: window.on_current_space,
        }
    }
}

/// Windows the user can capture, those on the current desktop first.
#[tauri::command]
pub async fn list_capture_windows(
    state: State<'_, AppState>,
) -> Result<Vec<CaptureWindowEntry>, String> {
    let mut windows: Vec<CaptureWindowEntry> = state
        .provider
        .list_windows()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(CaptureWindowEntry::from)
        .collect();

    windows.sort_by(|a, b| {
        b.on_current_space
            .cmp(&a.on_current_space)
            .then_with(|| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()))
    });
    Ok(windows)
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
    let url = format!("/pin?src={}", urlencoding::encode(&file_path));

    let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
        .title("Better Screenshoot")
        .inner_size(logical_width, logical_height)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(true)
        .build()
        .map_err(|error| error.to_string())?;

    if let Some((x, y)) = pin_window_origin(&app, monitor.as_ref(), logical_width, logical_height)
    {
        let _ = crate::display_geometry::set_window_origin(&window, x, y);
    }
    let _ = window.show();
    let _ = window.set_focus();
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

/// Closes the pin window that owns `label`.
#[tauri::command]
pub fn close_pin_window(app: AppHandle, label: String) -> Result<(), String> {
    if !label.starts_with("pin-") {
        return Err("not a pin window".into());
    }
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.close();
    }
    Ok(())
}

/// Pinned images never cover more than this share of the screen.
const PIN_MAX_SCREEN_SHARE: f64 = 0.82;
const PIN_MIN_SIDE: f64 = 120.0;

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
    let width = width.max(PIN_MIN_SIDE);
    let height = height.max(1.0);
    let scale = (max_width / width).min(max_height / height).min(1.0);
    (
        (width * scale).round().max(PIN_MIN_SIDE),
        (height * scale).round().max(1.0),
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
        assert!(width >= PIN_MIN_SIDE);
        assert!(height >= 1.0);
    }

    #[test]
    fn window_entries_keep_the_fields_the_picker_needs() {
        let info = WindowInfo {
            id: 42,
            title: "Inbox".into(),
            app_name: "Mail".into(),
            width: 800,
            height: 600,
            x: 10,
            y: 20,
            on_current_space: true,
        };
        let entry = CaptureWindowEntry::from(info);
        assert_eq!(entry.id, 42);
        assert_eq!(entry.app_name, "Mail");
        assert_eq!(entry.title, "Inbox");
        assert!(entry.on_current_space);
    }
}
