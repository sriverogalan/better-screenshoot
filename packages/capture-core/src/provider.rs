use crate::encode::encode_png;
use crate::error::CaptureResult;
use crate::types::{CaptureImage, DisplayInfo, Region, WindowInfo};

pub trait CaptureProvider: Send + Sync {
    fn list_displays(&self) -> CaptureResult<Vec<DisplayInfo>>;

    fn list_windows(&self) -> CaptureResult<Vec<WindowInfo>>;

    fn capture_display_rgba(&self, display_id: u32) -> CaptureResult<image::RgbaImage>;

    fn capture_display(&self, display_id: u32) -> CaptureResult<CaptureImage>;

    fn capture_window(&self, window_id: u64) -> CaptureResult<CaptureImage>;

    /// Raw pixels of `region`, which is given in the units [`DisplayInfo`] uses for its
    /// size: points on macOS, pixels elsewhere. On a Retina screen the returned image is
    /// therefore larger than the region.
    fn capture_region_rgba(
        &self,
        display_id: u32,
        region: Region,
    ) -> CaptureResult<image::RgbaImage>;

    fn capture_region(&self, display_id: u32, region: Region) -> CaptureResult<CaptureImage> {
        encode_png(self.capture_region_rgba(display_id, region)?)
    }

    /// A display without the icons on its desktop. Platforms that cannot leave them out
    /// return the display as it is.
    fn capture_display_without_icons(&self, display_id: u32) -> CaptureResult<CaptureImage> {
        self.capture_display(display_id)
    }

    fn capture_primary_display(&self) -> CaptureResult<CaptureImage> {
        let displays = self.list_displays()?;
        let primary = displays
            .iter()
            .find(|d| d.is_primary)
            .or(displays.first())
            .ok_or(crate::error::CaptureError::NoDisplays)?;
        self.capture_display(primary.id)
    }
}
