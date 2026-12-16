pub mod encode;
pub mod error;
pub mod gif;
pub mod ocr;
pub mod platform;
pub mod provider;
pub mod stitch;
pub mod types;

pub use error::{CaptureError, CaptureResult};
pub use gif::{encode_gif, gif_frame_count};
pub use ocr::{is_supported as is_ocr_supported, recognize_png, OcrBlock, OcrResult};
pub use platform::create_provider;
pub use provider::CaptureProvider;
pub use stitch::{stitch_frames, PushOutcome, ScrollStitcher};
pub use types::{CaptureImage, DisplayInfo, Region, WindowInfo};
