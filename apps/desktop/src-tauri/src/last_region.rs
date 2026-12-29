//! The region of the last capture, so it can be taken again without selecting it.
//!
//! Only the app's own selector tells where the region was; the macOS one returns just the
//! image. It is kept in memory: after a restart the screens may not be the same.

use std::sync::{Mutex, MutexGuard};

use capture_core::types::{DisplayInfo, Region};

#[derive(Debug, Clone, PartialEq)]
struct LastRegion {
    display: DisplayInfo,
    region: Region,
}

impl LastRegion {
    /// Where to capture now. `None` if its screen is gone or has another size, because the
    /// same coordinates would show something else.
    fn place(&self, displays: &[DisplayInfo]) -> Option<(u32, Region)> {
        displays
            .iter()
            .find(|display| display.id == self.display.id)
            .filter(|display| {
                (display.width, display.height) == (self.display.width, self.display.height)
            })
            .map(|display| (display.id, self.region))
    }
}

static LAST: Mutex<Option<LastRegion>> = Mutex::new(None);

fn last() -> MutexGuard<'static, Option<LastRegion>> {
    LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn remember(displays: &[DisplayInfo], display_id: u32, region: Region) {
    *last() = displays
        .iter()
        .find(|display| display.id == display_id)
        .map(|display| LastRegion { display: display.clone(), region });
}

/// The last region was picked with the macOS selector, so nobody knows where it was.
/// Repeating an older one would capture the wrong place without a word.
pub fn forget() {
    *last() = None;
}

pub fn place(displays: &[DisplayInfo]) -> Option<(u32, Region)> {
    last().as_ref()?.place(displays)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: Region = Region { x: 40, y: 60, width: 300, height: 200 };

    fn display(id: u32, width: u32) -> DisplayInfo {
        DisplayInfo {
            id,
            name: "Test".into(),
            width,
            height: 900,
            scale_factor: 2.0,
            is_primary: id == 1,
            x: 0,
            y: 0,
        }
    }

    #[test]
    fn it_is_repeated_only_on_the_same_screen() {
        let last = LastRegion { display: display(2, 1440), region: REGION };
        assert_eq!(last.place(&[display(1, 1440), display(2, 1440)]), Some((2, REGION)));
        assert_eq!(last.place(&[display(1, 1440)]), None, "unplugged");
        assert_eq!(last.place(&[display(2, 1920)]), None, "another resolution");
    }

    #[test]
    fn a_screen_that_moved_keeps_its_region() {
        let last = LastRegion { display: display(2, 1440), region: REGION };
        let moved = DisplayInfo { x: -1440, ..display(2, 1440) };
        assert_eq!(last.place(&[moved]), Some((2, REGION)));
    }

    /// One test for the shared state: tests run at the same time.
    #[test]
    fn it_is_known_until_a_capture_with_the_macos_selector() {
        let displays = [display(1, 1440)];
        assert_eq!(place(&displays), None);
        remember(&displays, 1, REGION);
        assert_eq!(place(&displays), Some((1, REGION)));
        assert_eq!(place(&displays), Some((1, REGION)), "it can be repeated many times");
        forget();
        assert_eq!(place(&displays), None);
    }
}
