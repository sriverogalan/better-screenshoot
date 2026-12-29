//! Taking a still capture, keeping it, and the actions the editor runs on it.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use capture_core::encode::jpeg_from_png_bytes;
use capture_core::types::{CaptureImage, DisplayInfo, Region};
use chrono::Local;
use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::errors::{app_error, AppErrorPayload};
use crate::shortcuts::setting;
use crate::notice::{self, Notice};
use crate::state::{AfterCapture, AppState};
use crate::{capture_prep, capture_session, clipboard, editor, last_region, thumbnail};

const EXPORT_JPEG_QUALITY: u8 = 90;
/// Working files are kept this long in case something still points at them.
const CACHE_MAX_AGE: Duration = Duration::from_secs(3 * 24 * 60 * 60);

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SavedCapture {
    pub id: String,
    pub file_path: String,
    pub width: u32,
    pub height: u32,
    pub created_at: String,
    /// It has an entry in the history. Otherwise it only exists as a working file.
    pub in_library: bool,
    /// Just taken, as opposed to opened from the history.
    pub fresh: bool,
}

/// A path in the library, `{save_directory}/YYYY-MM-DD/BetterScreenshoot-HHMMSS.{ext}`,
/// that no file uses yet, and the moment it stands for.
pub(crate) fn library_file_path(
    save_directory: &str,
    extension: &str,
) -> Result<(PathBuf, String), String> {
    let now = Local::now();
    let dir = library_day_dir(save_directory, now)?;
    Ok((unique_path(&dir, now, extension), now.to_rfc3339()))
}

fn library_day_dir(save_directory: &str, now: chrono::DateTime<Local>) -> Result<PathBuf, String> {
    let dir = PathBuf::from(save_directory).join(now.format("%Y-%m-%d").to_string());
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

fn unique_path(dir: &Path, now: chrono::DateTime<Local>, extension: &str) -> PathBuf {
    let stamp = now.format("%H%M%S").to_string();
    let primary = dir.join(format!("BetterScreenshoot-{stamp}.{extension}"));
    if !primary.exists() {
        return primary;
    }
    let suffix = &Uuid::new_v4().to_string()[..6];
    dir.join(format!("BetterScreenshoot-{stamp}-{suffix}.{extension}"))
}

/// Working files: captures the user chose not to keep, and pinned images.
pub(crate) fn work_dir(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join(name);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

/// Deletes working files from earlier days. Runs once, at startup.
pub fn clean_work_dirs(app: &AppHandle) {
    for name in ["captures", "pins", "system-captures"] {
        let Ok(dir) = work_dir(app, name) else {
            continue;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                .is_some_and(|age| age > CACHE_MAX_AGE);
            if old {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Writes through a temporary file, so a failure never leaves half an image behind.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let partial = path.with_extension("part");
    std::fs::write(&partial, bytes)
        .and_then(|()| std::fs::rename(&partial, path))
        .map_err(|error| {
            let _ = std::fs::remove_file(&partial);
            error.to_string()
        })
}

fn image_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .into_dimensions()
        .map_err(|error| error.to_string())
}

pub(crate) async fn add_to_library(
    app: &AppHandle,
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Result<SavedCapture, String> {
    let save_directory = setting(app, |settings| settings.save_directory.clone());
    let (path, created_at) = library_file_path(&save_directory, "png")?;
    write_file(&path, bytes)?;
    let record = SavedCapture {
        id: Uuid::new_v4().to_string(),
        file_path: path.to_string_lossy().into_owned(),
        width,
        height,
        created_at,
        in_library: true,
        fresh: true,
    };
    crate::commands::history::insert_record(
        app,
        &record.id,
        &record.file_path,
        width,
        height,
        &record.created_at,
    )
    .await?;
    let _ = app.emit("history-changed", ());
    Ok(record)
}

/// Stores a capture according to the settings and shows it where they say.
///
/// With "save captures" on there is one file and one history entry, the one the editor
/// works on. With it off the capture is a working file until the user saves it.
pub(crate) async fn finalize_capture(
    app: &AppHandle,
    image: CaptureImage,
) -> Result<SavedCapture, String> {
    let (auto_copy, auto_save) = setting(app, |settings| (settings.auto_copy, settings.auto_save));
    crate::app_trace!(
        "captured {}x{} pixels, mouse on the display of {}",
        image.width,
        image.height,
        crate::display_geometry::describe_display_under_cursor(app)
    );

    let mut saved = None;
    if auto_save {
        match add_to_library(app, &image.png_bytes, image.width, image.height).await {
            Ok(record) => saved = Some(record),
            // The folder may be gone or on a disconnected disk. Keep the capture anyway.
            Err(_) => {
                let _ = app.emit("capture-warning", AppErrorPayload::new("autoSaveFailed"));
            }
        }
    }
    let record = match saved {
        Some(record) => record,
        None => {
            let id = Uuid::new_v4().to_string();
            // Named like the saved ones: this is the file that gets dragged into other apps.
            let path = unique_path(&work_dir(app, "captures")?, Local::now(), "png");
            write_file(&path, &image.png_bytes)?;
            SavedCapture {
                id,
                file_path: path.to_string_lossy().into_owned(),
                width: image.width,
                height: image.height,
                created_at: Local::now().to_rfc3339(),
                in_library: false,
                fresh: true,
            }
        }
    };

    let copied = auto_copy && clipboard::copy_image(app, &image.png_bytes).is_ok();
    if auto_copy && !copied {
        let _ = app.emit(
            "capture-warning",
            AppErrorPayload::new("clipboardCopyFailed"),
        );
    }

    let as_asked = copied == auto_copy && record.in_library == auto_save;
    show_result(app, &record, copied, as_asked).await?;
    Ok(record)
}

/// Where a capture is shown. `kept` is false when it is neither in the clipboard nor in the
/// library: not shown either, it would be lost. `as_asked` is false when copying or saving
/// it failed: only the editor has room to say so and lets the user save it.
fn shown_in(after: AfterCapture, kept: bool, as_asked: bool) -> AfterCapture {
    match after {
        _ if !as_asked => AfterCapture::Editor,
        AfterCapture::Nothing if !kept => AfterCapture::Thumbnail,
        after => after,
    }
}

/// Shows a capture where the settings say, as [`shown_in`] decides.
pub(crate) async fn show_result(
    app: &AppHandle,
    record: &SavedCapture,
    copied: bool,
    as_asked: bool,
) -> Result<(), String> {
    let after = setting(app, |settings| settings.after_capture);
    let kept = copied || record.in_library;
    match shown_in(after, kept, as_asked) {
        AfterCapture::Nothing => {
            capture_prep::return_hidden_windows(app);
            notice::show_after_capture(app, Notice::capture(copied, record.in_library));
            return Ok(());
        }
        AfterCapture::Thumbnail => match thumbnail::present(app, record, kept).await {
            Ok(()) => return Ok(()),
            Err(error) => crate::app_warn!("no thumbnail, opening the editor: {error}"),
        },
        AfterCapture::Editor => {}
    }
    editor::present(app, record)
}

pub(crate) fn capture_from_png_bytes(bytes: Vec<u8>) -> Result<CaptureImage, String> {
    let (width, height) = image_dimensions(&bytes)?;
    Ok(CaptureImage {
        width,
        height,
        png_bytes: bytes,
        rgba_bytes: Vec::new(),
    })
}

/// The display under the mouse. Bounds and cursor use the same units on every platform.
pub(crate) fn display_under_cursor(app: &AppHandle) -> Option<DisplayInfo> {
    let (x, y) = crate::display_geometry::cursor_point(app)?;
    app.state::<AppState>()
        .provider
        .list_displays()
        .ok()?
        .into_iter()
        .find(|display| {
            let (left, top) = (display.x as f64, display.y as f64);
            x >= left
                && x < left + display.width as f64
                && y >= top
                && y < top + display.height as f64
        })
}

/// The region picked in the overlay, for a still or for a recording. With `window_pid` it is
/// a whole window of that app.
#[tauri::command]
pub async fn complete_region_selection(
    app: AppHandle,
    tool: String,
    display_id: u32,
    region: Region,
    window_pid: Option<u32>,
) -> Result<(), String> {
    crate::region_selector::dismiss(&app);
    let kind = match tool.as_str() {
        "gif" => crate::recorder::Kind::Gif,
        "scroll" => crate::recorder::Kind::Scroll,
        _ => {
            if let Err(error) = capture_region(app.clone(), display_id, region).await {
                capture_prep::restore_hidden_windows(&app);
                let error = crate::errors::parse_invoke_error(&error);
                crate::shortcuts::report_capture_error(&app, &error);
            }
            return Ok(());
        }
    };
    crate::recorder::record(app, kind, display_id, region, window_pid).await;
    Ok(())
}

async fn capture_region(app: AppHandle, display_id: u32, region: Region) -> Result<(), String> {
    let session = capture_session::CaptureSessionGuard::begin(&app);
    if !session.is_owner() {
        return Err(app_error("captureAlreadyRunning"));
    }
    let image = grab_region(&app, display_id, region).await?;
    // The user opened the library or the settings meanwhile.
    if !session.is_current() {
        return Ok(());
    }
    if let Ok(displays) = app.state::<AppState>().provider.list_displays() {
        last_region::remember(&displays, display_id, region);
    }
    finalize_capture(&app, image).await.map(|_| ())
}

/// The pixels of a region, once the selector is out of the picture.
pub(crate) async fn grab_region(
    app: &AppHandle,
    display_id: u32,
    region: Region,
) -> Result<CaptureImage, String> {
    crate::region_selector::wait_until_gone(app).await?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        worker
            .state::<AppState>()
            .provider
            .capture_region(display_id, region)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_capture_in_editor(app: AppHandle, capture_id: String) -> Result<(), String> {
    let record = crate::commands::history::get_record_by_id(&app, &capture_id)?;
    if !Path::new(&record.file_path).exists() {
        return Err(app_error("captureFileMissing"));
    }
    editor::present(
        &app,
        &SavedCapture {
            id: record.id,
            file_path: record.file_path,
            width: record.width.max(0) as u32,
            height: record.height.max(0) as u32,
            created_at: record.created_at,
            in_library: true,
            fresh: false,
        },
    )
}

/// Removes a capture: to the Trash if it was in the history, for good if it was only a
/// working file.
#[tauri::command]
pub async fn discard_capture(
    app: AppHandle,
    capture_id: String,
    file_path: String,
) -> Result<(), String> {
    crate::commands::history::delete_record_if_exists(&app, &capture_id)?;
    let path = PathBuf::from(&file_path);
    if path.starts_with(work_dir(&app, "captures")?) {
        let _ = std::fs::remove_file(path);
    }
    let _ = app.emit("history-changed", ());
    Ok(())
}

// Images travel from the editor as raw bytes. As base64 inside JSON, a full-screen
// capture took seconds.

fn body_bytes<'a>(request: &'a Request<'_>) -> Result<&'a [u8], String> {
    match request.body() {
        InvokeBody::Raw(bytes) if !bytes.is_empty() => Ok(bytes),
        _ => Err(app_error("readImageFailed")),
    }
}

fn header(request: &Request<'_>, name: &str) -> String {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

#[tauri::command]
pub async fn copy_edited_image(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    clipboard::copy_image(&app, body_bytes(&request)?)
}

/// Copies a capture of the history: images as images, GIFs as files.
#[tauri::command]
pub async fn copy_capture_file(app: AppHandle, file_path: String) -> Result<(), String> {
    clipboard::copy_file(&app, Path::new(&file_path))
}

/// Saves the edited image over the capture being edited, or adds it to the history if it
/// was not there.
#[tauri::command]
pub async fn save_edited_image(
    app: AppHandle,
    request: Request<'_>,
) -> Result<SavedCapture, String> {
    let png = body_bytes(&request)?;
    let (width, height) = image_dimensions(png)?;
    let id = header(&request, "x-capture-id");

    let Ok(existing) = crate::commands::history::get_record_by_id(&app, &id) else {
        return add_to_library(&app, png, width, height).await;
    };

    let path = PathBuf::from(&existing.file_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let encoded = encode_for(&path, png)?;
    write_file(&path, &encoded)?;
    crate::commands::history::update_dimensions(&app, &id, width, height)?;
    let _ = app.emit("history-changed", ());
    Ok(SavedCapture {
        id,
        file_path: existing.file_path,
        width,
        height,
        created_at: existing.created_at,
        in_library: true,
        fresh: false,
    })
}

fn is_jpeg_path(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg")
    })
}

/// The bytes a file with this name should contain.
fn encode_for<'a>(path: &Path, png: &'a [u8]) -> Result<std::borrow::Cow<'a, [u8]>, String> {
    if is_jpeg_path(path) {
        return jpeg_from_png_bytes(png, EXPORT_JPEG_QUALITY)
            .map(Into::into)
            .map_err(|error| error.to_string());
    }
    Ok(png.into())
}

/// "Save as…" with the system dialog. The extension decides between PNG and JPEG.
/// Returns `false` if the user cancelled.
#[tauri::command]
pub async fn export_edited_image(app: AppHandle, request: Request<'_>) -> Result<bool, String> {
    let png = body_bytes(&request)?;
    let name = format!(
        "BetterScreenshoot {}",
        Local::now().format("%Y-%m-%d %H.%M.%S")
    );
    let mut dialog = rfd::AsyncFileDialog::new()
        .add_filter("PNG", &["png"])
        .add_filter("JPEG", &["jpg", "jpeg"])
        .set_file_name(format!("{name}.png"));
    if let Some(window) = app.get_webview_window(editor::EDITOR_LABEL) {
        dialog = dialog.set_parent(&window);
    }
    let Some(file) = dialog.save_file().await else {
        return Ok(false);
    };
    let mut path = file.path().to_path_buf();
    if path.extension().is_none() {
        path.set_extension("png");
    }
    write_file(&path, &encode_for(&path, png)?)?;
    Ok(true)
}

/// Fallback for images the asset protocol cannot serve.
#[tauri::command]
pub async fn read_capture_data_url(file_path: String) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let bytes = std::fs::read(&file_path).map_err(|_| app_error("readImageFailed"))?;
    if bytes.is_empty() {
        return Err(app_error("readImageFailed"));
    }
    let path = Path::new(&file_path);
    let mime = if clipboard::is_gif(path) {
        "image/gif"
    } else if is_jpeg_path(path) {
        "image/jpeg"
    } else {
        "image/png"
    };
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bs-lib-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn moment() -> chrono::DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 10, 26, 14, 30, 52)
            .single()
            .expect("valid local datetime")
    }

    #[test]
    fn a_capture_goes_unseen_only_when_it_is_kept_somewhere() {
        use AfterCapture::{Editor, Nothing, Thumbnail};
        assert_eq!(shown_in(Nothing, true, true), Nothing);
        assert_eq!(shown_in(Nothing, false, true), Thumbnail, "it would be lost");
        assert_eq!(shown_in(Nothing, true, false), Editor, "saving or copying failed");
        assert_eq!(shown_in(Thumbnail, false, true), Thumbnail);
        assert_eq!(shown_in(Editor, true, true), Editor);
    }

    #[test]
    fn library_day_dir_nests_under_date_folder() {
        let root = temp_dir();
        let day = library_day_dir(root.to_str().unwrap(), moment()).unwrap();
        assert!(day.ends_with("2026-10-26"));
        assert!(day.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn two_captures_in_the_same_second_do_not_collide() {
        let root = temp_dir();
        let first = unique_path(&root, moment(), "png");
        assert!(first.ends_with("BetterScreenshoot-143052.png"));
        std::fs::write(&first, b"x").unwrap();
        assert_ne!(first, unique_path(&root, moment(), "png"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_extension_decides_the_format() {
        let png = capture_core::encode::encode_png(image::RgbaImage::new(4, 4))
            .unwrap()
            .png_bytes;
        let jpeg = encode_for(Path::new("a.JPG"), &png).unwrap();
        assert!(jpeg.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert_eq!(&*encode_for(Path::new("a.png"), &png).unwrap(), &png[..]);
    }

    #[test]
    fn writing_replaces_the_file_and_leaves_nothing_else() {
        let root = temp_dir();
        let path = root.join("a.png");
        write_file(&path, b"one").unwrap();
        write_file(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
