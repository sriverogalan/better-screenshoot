//! Capture tools that go beyond a single still frame: text extraction, window
//! capture, scrolling capture, short GIF recording, and pinning an image on screen.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;
use uuid::Uuid;

use capture_core::types::{Region, WindowInfo};
use capture_core::{PushOutcome, ScrollStitcher};

use crate::commands::capture::{finalize_capture, SavedCapture};
use crate::errors::{app_error, AppErrorPayload};
use crate::state::AppState;

/// Gap between captured frames while recording a scrolling page.
const SCROLL_FRAME_INTERVAL_MS: u64 = 320;
/// Stop scrolling capture once this long passes without new content.
const SCROLL_IDLE_TIMEOUT_MS: u64 = 1_500;
/// Hard cap so a forgotten capture cannot run forever.
const SCROLL_MAX_DURATION_MS: u64 = 30_000;
/// Frames per second stored in a recorded GIF.
const GIF_FPS: u64 = 10;
/// Longest GIF recording, in milliseconds.
const GIF_MAX_DURATION_MS: u64 = 15_000;
const GIF_DEFAULT_DURATION_MS: u64 = 5_000;

/// Which tool is waiting for the user to pick a region in the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionTool {
    None,
    Scroll,
    Gif,
}

static PENDING_TOOL: AtomicU8 = AtomicU8::new(0);

fn set_pending_tool(tool: RegionTool) {
    let value = match tool {
        RegionTool::None => 0,
        RegionTool::Scroll => 1,
        RegionTool::Gif => 2,
    };
    PENDING_TOOL.store(value, Ordering::SeqCst);
}

fn take_pending_tool() -> RegionTool {
    match PENDING_TOOL.swap(0, Ordering::SeqCst) {
        1 => RegionTool::Scroll,
        2 => RegionTool::Gif,
        _ => RegionTool::None,
    }
}

#[derive(Debug, Serialize)]
pub struct ExtractedText {
    pub text: String,
    /// Number of text blocks Vision found. Zero means the capture had no text.
    pub blocks: usize,
    pub supported: bool,
}

/// Recognizes text in a captured image (base64, no data-URL prefix).
#[tauri::command]
pub async fn extract_text(png_base64: String) -> Result<ExtractedText, String> {
    if !capture_core::is_ocr_supported() {
        return Ok(ExtractedText {
            text: String::new(),
            blocks: 0,
            supported: false,
        });
    }

    let bytes = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(&png_base64)
            .map_err(|_| app_error("readImageFailed"))?
    };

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

/// `true` when this platform can hide desktop icons while capturing.
#[tauri::command]
pub fn desktop_cleanup_supported() -> bool {
    crate::desktop_cleanup::is_supported()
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

/// Windows the user can capture, ordered front-most app first.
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

/// Captures a single window and opens it in the editor.
#[tauri::command]
pub async fn capture_window(app: AppHandle, window_id: u64) -> Result<SavedCapture, String> {
    let gen = crate::capture_session::begin(&app);
    if gen == 0 {
        return Err(app_error("captureAlreadyRunning"));
    }

    crate::capture_prep::hide_app_windows_before_capture(&app).await;
    crate::window_layout::set_main_editor_mode(false);
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }

    // Giving the user a moment here is what makes capturing a menu or a tooltip possible.
    let delay = crate::shortcuts::capture_delay_secs(&app);
    if delay > 0 {
        crate::countdown::run_countdown(&app, delay).await;
    }

    // Holds for the whole capture and restores the desktop on drop.
    let _desktop = crate::desktop_cleanup::DesktopIconsGuard::start(
        &app,
        crate::shortcuts::should_hide_desktop_icons(&app),
    )
    .await;

    let app_capture = app.clone();
    let image = tauri::async_runtime::spawn_blocking(move || {
        let state = app_capture.state::<AppState>();
        state
            .provider
            .capture_window(window_id)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?;

    let image = match image {
        Ok(image) => image,
        Err(error) => {
            crate::capture_session::end_generation(&app, gen);
            return Err(error);
        }
    };

    let state = app.state::<AppState>();
    finalize_capture(&app, &state, image).await
}

fn region_rgba(state: &AppState, display_id: u32, region: Region) -> Result<RgbaImage, String> {
    let capture = state
        .provider
        .capture_region(display_id, region)
        .map_err(|error| error.to_string())?;
    let decoded = image::load_from_memory(&capture.png_bytes).map_err(|error| error.to_string())?;
    Ok(decoded.to_rgba8())
}

fn notify(app: &AppHandle, body: &str) {
    let _ = app
        .notification()
        .builder()
        .title("Better Screenshoot")
        .body(body)
        .show();
}

fn localized_notice(app: &AppHandle, en: &str, es: &str) -> String {
    let locale = app
        .state::<AppState>()
        .settings
        .lock()
        .map(|settings| settings.locale.clone())
        .unwrap_or_else(|_| "en".into());
    match locale.as_str() {
        "es" => es.into(),
        _ => en.into(),
    }
}

/// Opens the region selector so the next pick starts `tool` instead of a still capture.
#[tauri::command]
pub fn start_region_tool(app: AppHandle, tool: String) {
    let parsed = match tool.as_str() {
        "scroll" => RegionTool::Scroll,
        "gif" => RegionTool::Gif,
        _ => RegionTool::None,
    };
    set_pending_tool(parsed);
    crate::shortcuts::show_region_selector(&app);
}

/// Which tool the overlay should run, if any. The overlay keeps it so it can show a hint.
#[tauri::command]
pub fn pending_region_tool() -> String {
    match PENDING_TOOL.load(Ordering::SeqCst) {
        1 => "scroll".into(),
        2 => "gif".into(),
        _ => String::new(),
    }
}

/// Drops a pending tool (the user cancelled the selector).
#[tauri::command]
pub fn clear_pending_region_tool() {
    set_pending_tool(RegionTool::None);
    crate::shortcuts::clear_selector_preview();
}

/// Called by the overlay once the user picked a region for a pending tool.
#[tauri::command]
pub async fn complete_region_tool(
    app: AppHandle,
    display_id: u32,
    region: Region,
) -> Result<(), String> {
    crate::shortcuts::clear_selector_preview();

    match take_pending_tool() {
        RegionTool::Scroll => {
            capture_scroll_region(app, display_id, region, None).await?;
        }
        RegionTool::Gif => {
            capture_gif_region(app, display_id, region, None).await?;
        }
        RegionTool::None => {}
    }
    Ok(())
}

/// Captures a region repeatedly until the page stops moving, then saves one tall image.
///
/// The user scrolls by hand: no synthetic input events are posted, so the capture works
/// in any app and needs no Accessibility permission beyond the global shortcuts.
#[tauri::command]
pub async fn capture_scroll_region(
    app: AppHandle,
    display_id: u32,
    region: Region,
    max_duration_ms: Option<u64>,
) -> Result<SavedCapture, String> {
    if !region.validate() {
        return Err(app_error("invalidRegion"));
    }

    let gen = crate::capture_session::begin(&app);
    if gen == 0 {
        return Err(app_error("captureAlreadyRunning"));
    }

    crate::capture_prep::hide_app_windows_before_capture(&app).await;
    notify(
        &app,
        &localized_notice(
            &app,
            "Scroll the page now. Capture stops when you stop scrolling.",
            "Desplaza la página ahora. La captura termina cuando dejas de desplazarte.",
        ),
    );

    let max_duration = max_duration_ms
        .unwrap_or(SCROLL_MAX_DURATION_MS)
        .min(SCROLL_MAX_DURATION_MS);

    let app_capture = app.clone();
    let stitched = tauri::async_runtime::spawn_blocking(move || {
        record_scroll_frames(&app_capture, display_id, region, max_duration)
    })
    .await
    .map_err(|error| error.to_string())?;

    let stitched = match stitched {
        Ok(image) => image,
        Err(error) => {
            crate::capture_session::end_generation(&app, gen);
            return Err(error);
        }
    };

    let mut png_bytes = Vec::new();
    {
        use image::ImageEncoder;
        let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
        encoder
            .write_image(
                stitched.as_raw(),
                stitched.width(),
                stitched.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|error| error.to_string())?;
    }

    let capture = capture_core::types::CaptureImage {
        width: stitched.width(),
        height: stitched.height(),
        png_bytes,
        rgba_bytes: Vec::new(),
    };

    let state = app.state::<AppState>();
    finalize_capture(&app, &state, capture).await
}

fn record_scroll_frames(
    app: &AppHandle,
    display_id: u32,
    region: Region,
    max_duration_ms: u64,
) -> Result<RgbaImage, String> {
    let started = Instant::now();
    let mut stitcher: Option<ScrollStitcher> = None;
    let mut last_progress = Instant::now();

    while started.elapsed() < Duration::from_millis(max_duration_ms) {
        let frame = {
            let state = app.state::<AppState>();
            region_rgba(&state, display_id, region)?
        };

        match stitcher.as_mut() {
            None => stitcher = Some(ScrollStitcher::new(frame)),
            Some(current) => match current.push(&frame) {
                PushOutcome::Appended(_) => last_progress = Instant::now(),
                PushOutcome::Duplicate | PushOutcome::NoOverlap => {
                    if last_progress.elapsed() > Duration::from_millis(SCROLL_IDLE_TIMEOUT_MS) {
                        break;
                    }
                }
            },
        }

        std::thread::sleep(Duration::from_millis(SCROLL_FRAME_INTERVAL_MS));
    }

    match stitcher {
        Some(stitcher) if stitcher.height() > region.height => Ok(stitcher.image().clone()),
        _ => Err(app_error("scrollNothingCaptured")),
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecordedGif {
    pub file_path: String,
    pub width: u32,
    pub height: u32,
    pub frames: usize,
    pub created_at: String,
}

/// Records a region as a short, looping GIF and stores it next to the other captures.
#[tauri::command]
pub async fn capture_gif_region(
    app: AppHandle,
    display_id: u32,
    region: Region,
    duration_ms: Option<u64>,
) -> Result<RecordedGif, String> {
    if !region.validate() {
        return Err(app_error("invalidRegion"));
    }

    let gen = crate::capture_session::begin(&app);
    if gen == 0 {
        return Err(app_error("captureAlreadyRunning"));
    }

    crate::capture_prep::hide_app_windows_before_capture(&app).await;
    notify(
        &app,
        &localized_notice(
            &app,
            "Recording a GIF. It stops on its own.",
            "Grabando un GIF. Termina solo.",
        ),
    );

    let duration = duration_ms
        .unwrap_or(GIF_DEFAULT_DURATION_MS)
        .clamp(500, GIF_MAX_DURATION_MS);

    let app_capture = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        record_gif(&app_capture, display_id, region, duration)
    })
    .await
    .map_err(|error| error.to_string())?;

    crate::capture_session::end_generation(&app, gen);

    match result {
        Ok((id, recorded)) => {
            crate::commands::history::insert_record(
                &app,
                &id,
                &recorded.file_path,
                recorded.width,
                recorded.height,
                &recorded.created_at,
            )
            .await?;
            let _ = app.emit("history-changed", ());
            Ok(recorded)
        }
        Err(error) => Err(error),
    }
}

fn record_gif(
    app: &AppHandle,
    display_id: u32,
    region: Region,
    duration_ms: u64,
) -> Result<(String, RecordedGif), String> {
    let interval = Duration::from_millis((1000 / GIF_FPS).max(20));
    let started = Instant::now();
    let mut frames: Vec<RgbaImage> = Vec::new();

    while started.elapsed() < Duration::from_millis(duration_ms) {
        let frame = {
            let state = app.state::<AppState>();
            region_rgba(&state, display_id, region)?
        };
        frames.push(frame);
        std::thread::sleep(interval);
    }

    if frames.is_empty() {
        return Err(app_error("gifNothingRecorded"));
    }

    // Identical consecutive frames add nothing and make the file bigger.
    frames.dedup_by(|a, b| a.as_raw() == b.as_raw());

    let bytes = capture_core::encode_gif(&frames).map_err(|error| error.to_string())?;
    let frame_count = capture_core::gif_frame_count(&bytes).unwrap_or(frames.len());

    let (save_directory, auto_copy) = {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().map_err(|error| error.to_string())?;
        (settings.save_directory.clone(), settings.auto_copy)
    };

    let (id, path, created_at, width, height) = save_recording(&save_directory, &bytes)?;

    if auto_copy {
        copy_file_to_clipboard(app, &path);
    }

    let recorded = RecordedGif {
        file_path: path,
        width,
        height,
        frames: frame_count,
        created_at,
    };
    Ok((id, recorded))
}

fn save_recording(
    save_directory: &str,
    bytes: &[u8],
) -> Result<(String, String, String, u32, u32), String> {
    let now = chrono::Local::now();
    let day = now.format("%Y-%m-%d").to_string();
    let dir = PathBuf::from(save_directory).join(day);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;

    let stamp = now.format("%H%M%S").to_string();
    let mut path = dir.join(format!("BetterScreenshoot-{stamp}.gif"));
    if path.exists() {
        path = dir.join(format!(
            "BetterScreenshoot-{stamp}-{}.gif",
            &Uuid::new_v4().to_string()[..6]
        ));
    }
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;

    let dimensions = image::load_from_memory(bytes)
        .map(|image| (image.width(), image.height()))
        .unwrap_or((0, 0));

    Ok((
        Uuid::new_v4().to_string(),
        path.to_string_lossy().to_string(),
        now.to_rfc3339(),
        dimensions.0,
        dimensions.1,
    ))
}

#[cfg(target_os = "macos")]
fn copy_file_to_clipboard(app: &AppHandle, path: &str) {
    // A GIF is not an image the clipboard manager can encode; put the file itself
    // on the pasteboard so it can be pasted into Finder, Slack, or Mail.
    let _ = app;
    let _ = std::process::Command::new("osascript")
        .args([
            "-e",
            &format!(
                "set the clipboard to (POSIX file \"{}\")",
                path.replace('"', "")
            ),
        ])
        .status();
}

#[cfg(not(target_os = "macos"))]
fn copy_file_to_clipboard(app: &AppHandle, path: &str) {
    let _ = (app, path);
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
    let (logical_width, logical_height) = pin_window_size(&app, width, height);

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

    if let Some((x, y)) = pin_window_origin(&app, logical_width, logical_height) {
        let _ = crate::display_geometry::set_window_origin(&window, x, y);
    }
    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
}

/// Pins an image that only exists in the editor (base64 PNG) and opens it on screen.
#[tauri::command]
pub async fn pin_capture_data(app: AppHandle, png_base64: String) -> Result<(), String> {
    let bytes = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(&png_base64)
            .map_err(|_| app_error("readImageFailed"))?
    };

    let dir = app
        .path()
        .cache_dir()
        .map_err(|error| error.to_string())?
        .join("pins");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join(format!("pin-{}.png", Uuid::new_v4()));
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

fn pin_window_size(app: &AppHandle, width: u32, height: u32) -> (f64, f64) {
    let monitor = app.primary_monitor().ok().flatten();
    let scale = monitor
        .as_ref()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0)
        .max(1.0);

    let logical_width = width as f64 / scale;
    let logical_height = height as f64 / scale;

    let (screen_width, screen_height) = monitor
        .map(|monitor| {
            let size = monitor.size();
            (
                size.width as f64 / monitor.scale_factor(),
                size.height as f64 / monitor.scale_factor(),
            )
        })
        .unwrap_or((logical_width, logical_height));

    fit_pin_size(
        logical_width,
        logical_height,
        screen_width * PIN_MAX_SCREEN_SHARE,
        screen_height * PIN_MAX_SCREEN_SHARE,
    )
}

fn pin_window_origin(app: &AppHandle, width: f64, height: f64) -> Option<(f64, f64)> {
    let (x, y) = crate::display_geometry::cursor_point(app)?;
    let monitor = crate::display_geometry::monitor_under_cursor(app)?;
    let area = crate::display_geometry::monitor_work_area(&monitor);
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

    #[test]
    fn pending_tool_is_consumed_once() {
        set_pending_tool(RegionTool::Scroll);
        assert_eq!(take_pending_tool(), RegionTool::Scroll);
        assert_eq!(take_pending_tool(), RegionTool::None);
    }

    #[test]
    fn clearing_a_pending_tool_leaves_nothing_behind() {
        set_pending_tool(RegionTool::Gif);
        set_pending_tool(RegionTool::None);
        assert_eq!(take_pending_tool(), RegionTool::None);
    }
}
