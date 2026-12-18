//! Copying captures to the macOS pasteboard.

use std::path::Path;

use tauri::AppHandle;

use crate::errors::app_error;

pub fn is_gif(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("gif"))
}

/// Copies encoded image bytes (PNG or JPEG) as an image.
pub fn copy_image(_app: &AppHandle, bytes: &[u8]) -> Result<(), String> {
    let is_png = bytes.starts_with(b"\x89PNG");
    let converted;
    let png = if is_png {
        bytes
    } else {
        let decoded = image::load_from_memory(bytes).map_err(|_| app_error("readImageFailed"))?;
        converted = capture_core::encode::encode_png(decoded.to_rgba8())
            .map_err(|error| error.to_string())?
            .png_bytes;
        &converted
    };
    crate::native::copy_png(png)
        .then_some(())
        .ok_or_else(|| app_error("clipboardCopyFailed"))
}

/// Copies a capture from disk: GIFs as files, so they stay animated, the rest as images.
pub fn copy_file(app: &AppHandle, path: &Path) -> Result<(), String> {
    if is_gif(path) {
        return crate::native::copy_file(&path.to_string_lossy())
            .then_some(())
            .ok_or_else(|| app_error("clipboardCopyFailed"));
    }
    let bytes = std::fs::read(path).map_err(|_| app_error("readImageFailed"))?;
    copy_image(app, &bytes)
}
