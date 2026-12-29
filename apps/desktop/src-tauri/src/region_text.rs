//! Copies the text or the QR code of a region the user picks. The picture itself is not
//! kept: it goes neither to the library nor to the editor.

use std::time::Duration;

use capture_core::QrCode;
use tauri::AppHandle;

use crate::commands::tools::copy_text_to_clipboard;
use crate::errors::{parse_invoke_error, AppErrorPayload};
use crate::notice::{self, Notice};
use crate::shortcuts::report_capture_error;

/// A code that covers this part of the region is what the user wants, not what is around it.
const MAIN_CODE: f64 = 0.1;
/// Reading is usually faster than this. After an update macOS can take half a minute.
const SLOW: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
enum Found {
    Text(String),
    Code(String),
    Nothing,
}

/// The code the user was after, if it takes a good part of the region.
fn main_code(codes: &[QrCode]) -> Option<Found> {
    codes
        .first()
        .filter(|code| code.share >= MAIN_CODE)
        .map(|code| Found::Code(code.text.clone()))
}

/// What to copy from a region without a code that stands out: its text, or else a small code.
fn text_or_code(text: &str, codes: &[QrCode]) -> Found {
    let text = text.trim();
    match codes.first() {
        _ if !text.is_empty() => Found::Text(text.to_string()),
        Some(code) => Found::Code(code.text.clone()),
        None => Found::Nothing,
    }
}

fn read(png: &[u8]) -> Result<Found, String> {
    let codes = capture_core::read_qr_codes(png).unwrap_or_else(|error| {
        crate::app_warn!("could not look for codes: {error}");
        Vec::new()
    });
    if let Some(code) = main_code(&codes) {
        return Ok(code);
    }
    let result = capture_core::recognize_png(png).map_err(|error| {
        AppErrorPayload::new("textRecognitionFailed")
            .with_detail("message", error.to_string())
            .to_invoke_error()
    })?;
    Ok(text_or_code(&result.text, &codes))
}

/// Reads the picture, copies what it says and tells the user.
pub async fn copy_from(app: &AppHandle, png: Vec<u8>) {
    let mut reading = tauri::async_runtime::spawn_blocking(move || read(&png));
    let found = match tokio::time::timeout(SLOW, &mut reading).await {
        Ok(found) => found,
        Err(_) => {
            notice::show(app, Notice::Reading);
            reading.await
        }
    };
    let copied = found
        .map_err(|error| error.to_string())
        .and_then(|found| found)
        .and_then(|found| {
            if let Found::Text(text) | Found::Code(text) = &found {
                copy_text_to_clipboard(app.clone(), text.clone())?;
            }
            Ok(found)
        });
    match copied {
        Ok(Found::Text(text)) => notice::show(app, Notice::text(&text)),
        Ok(Found::Code(text)) => notice::show(app, Notice::code(&text)),
        Ok(Found::Nothing) => notice::show(app, Notice::Nothing),
        Err(error) => {
            notice::dismiss(app);
            crate::app_warn!("the text of the region was not copied: {error}");
            report_capture_error(app, &parse_invoke_error(&error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(share: f64) -> QrCode {
        QrCode {
            text: "https://example.com".into(),
            share,
        }
    }

    #[test]
    fn a_code_that_fills_the_region_wins_over_the_text_around_it() {
        assert_eq!(main_code(&[code(0.4)]), Some(Found::Code("https://example.com".into())));
        assert_eq!(main_code(&[code(0.02)]), None);
        assert_eq!(main_code(&[]), None);
    }

    #[test]
    fn a_small_code_counts_only_when_there_is_no_text() {
        let codes = [code(0.02)];
        assert_eq!(text_or_code(" Hola\nmundo\n", &codes), Found::Text("Hola\nmundo".into()));
        assert_eq!(text_or_code(" \n", &codes), Found::Code("https://example.com".into()));
        assert_eq!(text_or_code("", &[]), Found::Nothing);
    }
}
