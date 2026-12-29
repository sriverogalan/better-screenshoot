use crate::provider::CaptureProvider;

mod macos;
mod stream;
mod xcap_helpers;

pub use macos::{
    frontmost_app_pid, last_pixel_layout, window_is_on_screen, windows_in_sight, window_title_evidence,
    windows_look_blank, WindowPlace, WindowTitleEvidence,
};
pub use stream::{RegionStream, FRAMES_PER_SECOND};

pub fn create_provider() -> Box<dyn CaptureProvider> {
    Box::new(macos::MacOSProvider::new())
}
