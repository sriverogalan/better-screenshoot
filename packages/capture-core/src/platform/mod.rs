use crate::provider::CaptureProvider;

mod macos;
mod xcap_helpers;

pub use macos::{
    frontmost_app_pid, last_pixel_layout, window_is_on_screen, window_title_evidence,
    windows_look_blank, WindowTitleEvidence,
};

pub fn create_provider() -> Box<dyn CaptureProvider> {
    Box::new(macos::MacOSProvider::new())
}
