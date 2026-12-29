#[cfg(not(target_os = "macos"))]
compile_error!("Better Screenshoot only supports macOS.");

pub mod codes;
pub mod encode;
pub mod error;
pub mod gif;
pub mod ocr;
pub mod platform;
pub mod provider;
pub mod stitch;
pub mod types;

pub use codes::{read_qr_codes, QrCode};
pub use error::{CaptureError, CaptureResult};
pub use gif::{gif_dimensions, GifRecorder};
pub use ocr::{recognize_png, OcrLine, OcrResult, OcrWord};
pub use platform::create_provider;
pub use platform::{
    frontmost_app_pid, last_pixel_layout, window_is_on_screen, window_title_evidence,
    windows_look_blank, WindowTitleEvidence,
};
pub use provider::CaptureProvider;
pub use stitch::{PushOutcome, ScrollStitcher};
pub use types::{CaptureImage, DisplayInfo, Region, WindowInfo};
