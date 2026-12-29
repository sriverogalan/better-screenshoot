use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use dispatch2::DispatchQueue;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFNumberType, CFString, CGPoint, CGRect, CGSize,
};
#[allow(deprecated)]
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreate, CGBitmapInfo, CGColorSpace, CGContext,
    CGDataProvider, CGDisplayBounds, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
    CGRectMakeWithDictionaryRepresentation,
    CGWindowImageOption, CGWindowLevelForKey, CGWindowLevelKey, CGWindowListCopyWindowInfo,
    CGWindowListCreate, CGWindowListCreateImage, CGWindowListCreateImageFromArray,
    CGWindowListOption,
};
use xcap::{Monitor, Window};

use crate::encode::encode_png;
use crate::error::{CaptureError, CaptureResult};
use crate::platform::xcap_helpers::region_to_u32;
use crate::provider::CaptureProvider;
use crate::types::{CaptureImage, DisplayInfo, Region, WindowInfo};

pub struct MacOSProvider;

/// macOS reports menu-bar extras (Wi-Fi, battery, Control Center, clock, ...) as regular
/// windows owned by these system processes. None of them are real application windows,
/// so they must never show up in the "capture a window" picker.
const SYSTEM_UI_OWNERS: &[&str] = &[
    "Window Server",
    "Dock",
    "Control Center",
    "SystemUIServer",
    "NotificationCenter",
    "Notification Center",
    "Spotlight",
    "loginwindow",
    "TextInputMenuAgent",
    "TextInputSwitcher",
    "ControlStrip",
    // Accessibility and input helpers that expose invisible overlay windows.
    "Accessibility Services",
    "AccessibilityVisualsAgent",
    "CursorUIViewService",
    "AutoFill",
    "AutoFillHelper",
    "WallpaperAgent",
    "universalaccessd",
];

/// Menu-bar icons are tiny (well under 60px in either dimension); real app windows are not.
/// Used together with `SYSTEM_UI_OWNERS` in case Apple ships a new agent name we don't know.
const MIN_CAPTURABLE_WINDOW_SIZE: u32 = 60;

/// How long we're willing to wait for macOS to switch Spaces and bring a window
/// onscreen after activating its owning app.
const SPACE_SWITCH_TIMEOUT: Duration = Duration::from_millis(1500);
const SPACE_SWITCH_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// `kCGWindowIsOnscreen` flips to true as soon as the Space *transition starts*, well
/// before the slide animation finishes compositing the destination Space. Capturing
/// immediately produces a blank/transitional frame, so we wait out the animation once
/// the window is reported onscreen. macOS's default Spaces animation is ~350-400ms;
/// this is generous enough even with "Reduce Motion" off.
const SPACE_SWITCH_SETTLE_DELAY: Duration = Duration::from_millis(500);

/// A window as reported by `CGWindowListCopyWindowInfo`, independent of xcap's own
/// listing (which is hardcoded to the currently active Space only).
struct RawWindow {
    id: u32,
    pid: u32,
    app_name: String,
    title: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    on_screen: bool,
    /// `kCGWindowLayer`. Real application windows sit at layer 0; menu-bar extras,
    /// tooltips, overlays and accessibility helpers use higher layers.
    layer: i32,
}

fn cf_dict_value(dict: &CFDictionary, key: &str) -> Option<*const c_void> {
    unsafe {
        let cf_key = CFString::from_str(key);
        let key_ref = cf_key.as_ref() as *const CFString;
        let value = dict.value(key_ref.cast());
        if value.is_null() {
            None
        } else {
            Some(value)
        }
    }
}

fn cf_dict_string(dict: &CFDictionary, key: &str) -> Option<String> {
    let value = cf_dict_value(dict, key)? as *const CFString;
    Some(unsafe { (*value).to_string() })
}

fn cf_dict_i32(dict: &CFDictionary, key: &str) -> Option<i32> {
    let value = cf_dict_value(dict, key)? as *const CFNumber;
    let mut out: i32 = 0;
    let ok = unsafe { (*value).value(CFNumberType::IntType, &mut out as *mut _ as *mut c_void) };
    ok.then_some(out)
}

fn cf_dict_bool(dict: &CFDictionary, key: &str) -> Option<bool> {
    let value = cf_dict_value(dict, key)? as *const CFBoolean;
    Some(unsafe { (*value).value() })
}

fn cf_dict_rect(dict: &CFDictionary) -> Option<(i32, i32, u32, u32)> {
    let bounds_value = cf_dict_value(dict, "kCGWindowBounds")? as *const CFDictionary;
    let mut rect = Default::default();
    let ok = unsafe { CGRectMakeWithDictionaryRepresentation(Some(&*bounds_value), &mut rect) };
    if !ok {
        return None;
    }
    Some((
        rect.origin.x as i32,
        rect.origin.y as i32,
        rect.size.width as u32,
        rect.size.height as u32,
    ))
}

/// Lists every window macOS knows about, regardless of which Space it lives on.
/// Unlike xcap's `Window::all()` (which always passes `OptionOnScreenOnly`), this can
/// see windows on other desktops so they aren't silently missing from the picker.
fn list_raw_windows() -> Vec<RawWindow> {
    list_windows_with(CGWindowListOption::ExcludeDesktopElements)
}

fn list_windows_with(options: CGWindowListOption) -> Vec<RawWindow> {
    unsafe {
        let Some(cf_array) = CGWindowListCopyWindowInfo(options, 0) else {
            return Vec::new();
        };

        let count = cf_array.count();
        let mut result = Vec::with_capacity(count as usize);

        for i in 0..count {
            let dict_ref = cf_array.value_at_index(i) as *const CFDictionary;
            if dict_ref.is_null() {
                continue;
            }
            let dict = &*dict_ref;

            let (Some(id), Some(pid), Some((x, y, width, height))) = (
                cf_dict_i32(dict, "kCGWindowNumber"),
                cf_dict_i32(dict, "kCGWindowOwnerPID"),
                cf_dict_rect(dict),
            ) else {
                continue;
            };

            result.push(RawWindow {
                id: id as u32,
                pid: pid as u32,
                app_name: cf_dict_string(dict, "kCGWindowOwnerName").unwrap_or_default(),
                title: cf_dict_string(dict, "kCGWindowName").unwrap_or_default(),
                x,
                y,
                width,
                height,
                on_screen: cf_dict_bool(dict, "kCGWindowIsOnscreen").unwrap_or(false),
                layer: cf_dict_i32(dict, "kCGWindowLayer").unwrap_or(0),
            });
        }

        result
    }
}

/// The app whose window is in front, ignoring this one.
pub fn frontmost_app_pid() -> Option<u32> {
    let own_pid = std::process::id();
    // On-screen windows are listed front to back.
    list_windows_with(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
    )
    .into_iter()
    .find(|window| is_capturable_raw_window(window, own_pid))
    .map(|window| window.pid)
}

/// Where a window is on the desktop, in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlace {
    pub pid: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The windows of other apps on screen, front to back.
pub fn windows_in_sight() -> Vec<WindowPlace> {
    let own_pid = std::process::id();
    list_windows_with(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
    )
    .into_iter()
    .filter(|window| is_ordinary_window(window, own_pid))
    .map(|window| WindowPlace {
        pid: window.pid,
        x: window.x,
        y: window.y,
        width: window.width,
        height: window.height,
    })
    .collect()
}

/// What the window list says about the Screen Recording permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowTitleEvidence {
    /// Ordinary windows of other apps.
    pub windows: usize,
    /// How many of those have a title this process can read.
    pub titled: usize,
}

/// macOS hides the titles of other apps' windows from a process without Screen Recording
/// access. Reading the list does not capture anything or show a prompt.
pub fn window_title_evidence() -> WindowTitleEvidence {
    count_window_titles(&list_raw_windows(), std::process::id())
}

/// Whether the windows of other apps come out as one flat colour, which is what macOS hands
/// out instead of their content when the permission is missing. `None` without windows.
///
/// Looks at single windows, so this app's own windows on top do not count, and leaves out
/// their edges, where the rounded corners are.
pub fn windows_look_blank() -> Option<bool> {
    const EDGE: f64 = 30.0;
    const WINDOWS: usize = 3;
    let own_pid = std::process::id();
    let mut windows: Vec<RawWindow> = list_windows_with(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
    )
    .into_iter()
    .filter(|window| is_ordinary_window(window, own_pid))
    .filter(|window| window.width >= 200 && window.height >= 200)
    .collect();
    windows.sort_by_key(|window| std::cmp::Reverse(window.width as u64 * window.height as u64));
    if windows.is_empty() {
        return None;
    }
    Some(windows.iter().take(WINDOWS).all(|window| {
        let inside = CGRect::new(
            CGPoint::new(window.x as f64 + EDGE, window.y as f64 + EDGE),
            CGSize::new(
                window.width as f64 - EDGE * 2.0,
                window.height as f64 - EDGE * 2.0,
            ),
        );
        #[allow(deprecated)]
        let image = CGWindowListCreateImage(
            inside,
            CGWindowListOption::OptionIncludingWindow,
            window.id,
            CGWindowImageOption::NominalResolution,
        );
        rgba_from_cg_image(image.as_deref()).map_or(true, |image| is_flat(&image))
    }))
}

fn is_flat(image: &image::RgbaImage) -> bool {
    let mut pixels = image.as_raw().chunks_exact(4);
    let first = pixels.next();
    pixels.all(|pixel| Some(pixel) == first)
}

/// Leaves out system processes: some of their windows keep a title without permission.
/// Unlike `is_capturable_raw_window`, having no title never excludes a window here.
fn count_window_titles(windows: &[RawWindow], own_pid: u32) -> WindowTitleEvidence {
    let ordinary = windows
        .iter()
        .filter(|window| is_ordinary_window(window, own_pid));
    let mut evidence = WindowTitleEvidence {
        windows: 0,
        titled: 0,
    };
    for window in ordinary {
        evidence.windows += 1;
        evidence.titled += usize::from(!window.title.trim().is_empty());
    }
    evidence
}

fn is_ordinary_window(window: &RawWindow, own_pid: u32) -> bool {
    window.pid != own_pid
        && window.layer == 0
        && !window.app_name.is_empty()
        && !SYSTEM_UI_OWNERS.contains(&window.app_name.as_str())
        && window.width >= MIN_CAPTURABLE_WINDOW_SIZE
        && window.height >= MIN_CAPTURABLE_WINDOW_SIZE
}

fn is_capturable_raw_window(window: &RawWindow, own_pid: u32) -> bool {
    if window.pid == own_pid {
        return false;
    }
    if window.app_name.is_empty() {
        return false;
    }
    if SYSTEM_UI_OWNERS.contains(&window.app_name.as_str()) {
        return false;
    }
    // Layer 0 is the normal application window layer. Anything above it is a floating
    // panel, tooltip, overlay or system chrome, none of which the user means to capture.
    if window.layer != 0 {
        return false;
    }
    // Untitled windows are usually helper surfaces; keep titled ones only.
    window.width >= MIN_CAPTURABLE_WINDOW_SIZE
        && window.height >= MIN_CAPTURABLE_WINDOW_SIZE
        && (!window.title.trim().is_empty() || window.width * window.height > 250_000)
}

/// Brings the owning app (and whichever Space its window lives on) to the front.
/// Returns false if no running app has that pid.
/// `NSRunningApplication` activation is an AppKit call: it must run on the main thread
/// to reliably trigger the Space switch. `capture_window` runs on a background thread
/// (via `spawn_blocking`), so we hop onto the main queue and block until it's done.
fn activate_app(pid: u32) -> bool {
    let mut activated = false;
    DispatchQueue::main().exec_sync(|| {
        activated = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as _)
            .map(|app| app.activateWithOptions(NSApplicationActivationOptions::empty()))
            .unwrap_or(false);
    });
    activated
}

fn wait_until_onscreen(window_id: u64) -> bool {
    let deadline = Instant::now() + SPACE_SWITCH_TIMEOUT;
    loop {
        let onscreen = list_raw_windows()
            .into_iter()
            .any(|w| w.id as u64 == window_id && w.on_screen);
        if onscreen {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(SPACE_SWITCH_POLL_INTERVAL);
    }
}

impl MacOSProvider {
    pub fn new() -> Self {
        Self
    }

    fn find_window(id: u64) -> CaptureResult<Window> {
        let windows = Window::all().map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
        windows
            .into_iter()
            .find(|w| w.id().unwrap_or(0) as u64 == id)
            .ok_or(CaptureError::WindowNotFound(id))
    }
}

impl CaptureProvider for MacOSProvider {
    fn list_displays(&self) -> CaptureResult<Vec<DisplayInfo>> {
        let monitors = Monitor::all().map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
        if monitors.is_empty() {
            return Err(CaptureError::PermissionDenied(
                "macOS returned no displays. Enable Screen Recording for Better Screenshoot in System Settings → Privacy & Security.".into(),
            ));
        }

        Ok(monitors
            .into_iter()
            .map(|monitor| DisplayInfo {
                id: monitor.id().unwrap_or(0) as u32,
                name: monitor.friendly_name().unwrap_or_else(|_| "Display".into()),
                width: monitor.width().unwrap_or(0),
                height: monitor.height().unwrap_or(0),
                scale_factor: monitor.scale_factor().unwrap_or(1.0) as f64,
                is_primary: monitor.is_primary().unwrap_or(false),
                x: monitor.x().unwrap_or(0),
                y: monitor.y().unwrap_or(0),
            })
            .collect())
    }

    fn list_windows(&self) -> CaptureResult<Vec<WindowInfo>> {
        let own_pid = std::process::id();
        Ok(list_raw_windows()
            .into_iter()
            .filter(|w| is_capturable_raw_window(w, own_pid))
            .map(|window| WindowInfo {
                id: window.id as u64,
                title: window.title,
                app_name: window.app_name,
                width: window.width,
                height: window.height,
                x: window.x,
                y: window.y,
                on_current_space: window.on_screen,
            })
            .collect())
    }

    /// Takes the screen the same way as a region, so screens that give 16 bits per
    /// channel go through the same pixel conversion.
    fn capture_display_rgba(&self, display_id: u32) -> CaptureResult<image::RgbaImage> {
        let bounds = CGDisplayBounds(display_id);
        if bounds.size.width < 1.0 || bounds.size.height < 1.0 {
            return Err(CaptureError::DisplayNotFound(display_id));
        }
        #[allow(deprecated)]
        let image = CGWindowListCreateImage(
            bounds,
            CGWindowListOption::OptionOnScreenOnly,
            0,
            CGWindowImageOption::Default,
        );
        rgba_from_cg_image(image.as_deref())
    }

    fn capture_display(&self, display_id: u32) -> CaptureResult<CaptureImage> {
        let image = self.capture_display_rgba(display_id)?;
        encode_png(image)
    }

    fn capture_window(&self, window_id: u64) -> CaptureResult<CaptureImage> {
        // Fast path: the window is already on the active Space, xcap can see it directly.
        if let Ok(window) = Self::find_window(window_id) {
            let image = window
                .capture_image()
                .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
            return encode_png(image);
        }

        // Not visible on the current Space: find its owner via the raw (all-spaces)
        // listing, activate that app so macOS switches to its Space, then retry.
        let owner_pid = list_raw_windows()
            .into_iter()
            .find(|w| w.id as u64 == window_id)
            .map(|w| w.pid)
            .ok_or(CaptureError::WindowNotFound(window_id))?;

        if !activate_app(owner_pid) || !wait_until_onscreen(window_id) {
            return Err(CaptureError::WindowActivationFailed(window_id));
        }
        thread::sleep(SPACE_SWITCH_SETTLE_DELAY);

        let window = Self::find_window(window_id)?;
        let image = window
            .capture_image()
            .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
        encode_png(image)
    }

    fn capture_region_rgba(
        &self,
        display_id: u32,
        region: Region,
    ) -> CaptureResult<image::RgbaImage> {
        if !region.validate() {
            return Err(CaptureError::InvalidRegion {
                message: "width and height must be greater than zero".into(),
            });
        }
        let bounds = CGDisplayBounds(display_id);
        if bounds.size.width < 1.0 {
            return Err(CaptureError::DisplayNotFound(display_id));
        }
        let (x, y, width, height) = region_to_u32(region)?;
        // A selection dragged to the very edge can round one point past it.
        let width = (width as f64).min(bounds.size.width - x as f64);
        let height = (height as f64).min(bounds.size.height - y as f64);
        if width < 1.0 || height < 1.0 {
            return Err(CaptureError::InvalidRegion {
                message: "the region is outside the display".into(),
            });
        }
        let rect = CGRect::new(
            CGPoint::new(bounds.origin.x + x as f64, bounds.origin.y + y as f64),
            CGSize::new(width, height),
        );
        #[allow(deprecated)]
        let image = CGWindowListCreateImage(
            rect,
            CGWindowListOption::OptionOnScreenOnly,
            0,
            CGWindowImageOption::Default,
        );
        rgba_from_cg_image(image.as_deref())
    }

    /// Composes the display from every window on it except the ones that hold the desktop
    /// icons and the mouse pointer, which the window server lists as one more. Nothing on the user's desktop is touched.
    fn capture_display_without_icons(&self, display_id: u32) -> CaptureResult<CaptureImage> {
        let windows = CGWindowListCreate(CGWindowListOption::OptionOnScreenOnly, 0)
            .ok_or_else(|| CaptureError::CaptureFailed("no window list".into()))?;
        let left_out = [
            CGWindowLevelKey::DesktopIconWindowLevelKey,
            CGWindowLevelKey::CursorWindowLevelKey,
        ]
        .map(|key| CGWindowLevelForKey(key));
        let left_out: Vec<u32> = list_windows_with(CGWindowListOption::OptionOnScreenOnly)
            .into_iter()
            .filter(|window| left_out.contains(&window.layer))
            .map(|window| window.id)
            .collect();

        let mut ids: Vec<*const c_void> = (0..windows.count())
            .map(|index| unsafe { windows.value_at_index(index) })
            .filter(|id| !left_out.contains(&(*id as usize as u32)))
            .collect();
        let kept =
            unsafe { CFArray::new(None, ids.as_mut_ptr(), ids.len() as isize, std::ptr::null()) }
                .ok_or_else(|| CaptureError::CaptureFailed("no window list".into()))?;

        #[allow(deprecated)]
        let image = unsafe {
            CGWindowListCreateImageFromArray(
                CGDisplayBounds(display_id),
                &kept,
                CGWindowImageOption::Default,
            )
        };
        encode_png(rgba_from_cg_image(image.as_deref())?)
    }
}

/// Whether the window server is showing this window right now. Asking AppKit is not
/// enough: a window it has just hidden can still be in the next picture of the screen.
pub fn window_is_on_screen(window_number: u32) -> bool {
    list_windows_with(CGWindowListOption::OptionOnScreenOnly)
        .iter()
        .any(|window| window.id == window_number)
}

/// Layout of the last image received, for the log: `bits per pixel << 32 | bitmap info`.
static LAST_LAYOUT: AtomicU64 = AtomicU64::new(0);

/// Pixel layout of the last image the window server returned.
pub fn last_pixel_layout() -> String {
    let layout = LAST_LAYOUT.load(Ordering::Relaxed);
    format!("{}bpp info={:#x}", layout >> 32, layout as u32)
}

/// Copies a `CGImage` into an RGBA buffer. The window server normally uses 8-bit BGRA;
/// any other layout (HDR screens can give 16 bits per channel) is converted by Core
/// Graphics, since read as BGRA it would be grey noise.
fn rgba_from_cg_image(image: Option<&CGImage>) -> CaptureResult<image::RgbaImage> {
    let failed = || CaptureError::CaptureFailed("the window server returned no image".into());
    let image = image.ok_or_else(failed)?;
    let width = CGImage::width(Some(image));
    let height = CGImage::height(Some(image));
    if width == 0 || height == 0 {
        return Err(failed());
    }
    let bits = CGImage::bits_per_pixel(Some(image));
    let info = CGImage::bitmap_info(Some(image));
    LAST_LAYOUT.store((bits as u64) << 32 | info.0 as u64, Ordering::Relaxed);

    let alpha = CGImageAlphaInfo(info.0 & CGBitmapInfo::AlphaInfoMask.0);
    let is_bgra = bits == 32
        && CGImage::bits_per_component(Some(image)) == 8
        && info.0 & CGBitmapInfo::ByteOrderInfoMask.0 == CGImageByteOrderInfo::Order32Little.0
        && [
            CGImageAlphaInfo::PremultipliedFirst,
            CGImageAlphaInfo::First,
            CGImageAlphaInfo::NoneSkipFirst,
        ]
        .contains(&alpha);
    if !is_bgra {
        return convert_with_core_graphics(image, width, height);
    }

    let stride = CGImage::bytes_per_row(Some(image));
    let provider = CGImage::data_provider(Some(image)).ok_or_else(failed)?;
    let data = CGDataProvider::data(Some(&provider))
        .ok_or_else(failed)?
        .to_vec();

    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in data.chunks(stride.max(1)).take(height) {
        let row = row.get(..width * 4).ok_or_else(failed)?;
        for bgra in row.chunks_exact(4) {
            pixels.extend_from_slice(&[bgra[2], bgra[1], bgra[0], 255]);
        }
    }
    image::RgbaImage::from_raw(width as u32, height as u32, pixels).ok_or_else(failed)
}

fn convert_with_core_graphics(
    image: &CGImage,
    width: usize,
    height: usize,
) -> CaptureResult<image::RgbaImage> {
    let failed = || CaptureError::CaptureFailed("could not convert the screen image".into());
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).ok_or_else(failed)?;
    let mut pixels = vec![0u8; width * height * 4];
    // SAFETY: the buffer holds `height` rows of `width * 4` bytes and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            CGImageAlphaInfo::NoneSkipLast.0,
        )
    }
    .ok_or_else(failed)?;
    let area = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(width as f64, height as f64),
    );
    CGContext::draw_image(Some(&context), area, Some(image));
    drop(context);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    image::RgbaImage::from_raw(width as u32, height as u32, pixels).ok_or_else(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(app_name: &str, title: &str, width: u32, height: u32, layer: i32) -> RawWindow {
        RawWindow {
            id: 1,
            pid: 4242,
            app_name: app_name.into(),
            title: title.into(),
            x: 0,
            y: 0,
            width,
            height,
            on_screen: true,
            layer,
        }
    }

    /// Needs a screen and Screen Recording permission: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn captures_the_region_that_was_asked_for() {
        let provider = MacOSProvider::new();
        for display in provider.list_displays().unwrap() {
            let full = provider.capture_display_rgba(display.id).unwrap();
            let scale = full.width() / display.width;
            let region = Region {
                x: display.width as i32 / 2,
                y: display.height as i32 / 2,
                width: display.width / 2,
                height: display.height / 2,
            };
            let part = provider.capture_region_rgba(display.id, region).unwrap();
            assert_eq!(part.width(), region.width * scale);
            let same = part
                .enumerate_pixels()
                .filter(|(x, y, pixel)| {
                    let other =
                        full.get_pixel(x + region.x as u32 * scale, y + region.y as u32 * scale);
                    (0..3).all(|c| other[c].abs_diff(pixel[c]) < 8)
                })
                .count();
            let share = same as f64 / (part.width() * part.height()) as f64;
            assert!(share > 0.95, "display {}: {share}", display.id);
            if let Ok(dir) = std::env::var("BS_PROBE_DIR") {
                part.save(format!("{dir}/region-{}.png", display.id))
                    .unwrap();
                let clean = provider.capture_display_without_icons(display.id).unwrap();
                std::fs::write(format!("{dir}/clean-{}.png", display.id), clean.png_bytes).unwrap();
            }
        }
    }

    /// The full-screen capture used to come from xcap. On a normal 8-bit screen the new
    /// path must give the same picture. Needs a screen and Screen Recording permission:
    /// `cargo test -p capture-core -- --ignored`.
    #[test]
    #[ignore]
    fn full_screen_matches_the_old_xcap_capture() {
        let provider = MacOSProvider::new();
        for monitor in Monitor::all().unwrap() {
            let id = monitor.id().unwrap();
            let old = monitor.capture_image().unwrap();
            let new = provider.capture_display_rgba(id).unwrap();
            assert_eq!(
                (new.width(), new.height()),
                (old.width(), old.height()),
                "display {id}"
            );
            let same = new
                .enumerate_pixels()
                .filter(|(x, y, pixel)| {
                    let other = old.get_pixel(*x, *y);
                    (0..3).all(|c| other[c].abs_diff(pixel[c]) < 8)
                })
                .count();
            let share = same as f64 / (new.width() * new.height()) as f64;
            assert!(share > 0.95, "display {id}: {share}");
        }
    }

    /// A two-pixel picture, orange and blue, from raw bytes in the given layout.
    fn two_pixels(bytes: &[u8], bits: usize, info: u32) -> CaptureResult<image::RgbaImage> {
        use objc2_core_foundation::CFData;
        use objc2_core_graphics::CGColorRenderingIntent;
        let data = CFData::from_bytes(bytes);
        let provider = CGDataProvider::with_cf_data(Some(&data)).unwrap();
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
        let image = unsafe {
            CGImage::new(
                2,
                1,
                bits,
                bits * 4,
                bytes.len(),
                Some(&space),
                CGBitmapInfo(info),
                Some(&provider),
                std::ptr::null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
        .unwrap();
        rgba_from_cg_image(Some(&image))
    }

    fn assert_orange_and_blue(image: &image::RgbaImage) {
        for (pixel, expected) in image.pixels().zip([[255u8, 128, 0], [0, 64, 255]]) {
            for channel in 0..3 {
                assert!(
                    pixel[channel].abs_diff(expected[channel]) <= 2,
                    "{pixel:?} is not {expected:?}"
                );
            }
        }
    }

    #[test]
    fn reads_the_usual_layout() {
        let bgra = [0, 128, 255, 255, 255, 64, 0, 255];
        let info = CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::NoneSkipFirst.0;
        assert_orange_and_blue(&two_pixels(&bgra, 8, info).unwrap());
    }

    #[test]
    fn converts_sixteen_bits_per_channel() {
        let rgba: Vec<u8> = [65535u16, 32896, 0, 65535, 0, 16448, 65535, 65535]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let info = CGImageByteOrderInfo::Order16Little.0 | CGImageAlphaInfo::PremultipliedLast.0;
        assert_orange_and_blue(&two_pixels(&rgba, 16, info).unwrap());
    }

    #[test]
    fn a_display_that_does_not_exist_is_reported_as_missing() {
        let error = MacOSProvider::new()
            .capture_display_rgba(u32::MAX)
            .unwrap_err();
        assert!(matches!(error, CaptureError::DisplayNotFound(u32::MAX)));
    }

    #[test]
    fn a_window_that_does_not_exist_is_not_on_screen() {
        assert!(!window_is_on_screen(u32::MAX));
    }

    #[test]
    fn title_evidence_counts_windows_of_other_apps_with_and_without_title() {
        let mut windows = vec![
            raw("Brave Browser", "", 1440, 900, 0),
            raw("Notes", "", 800, 600, 0),
        ];
        let hidden = count_window_titles(&windows, 1);
        assert_eq!((hidden.windows, hidden.titled), (2, 0));

        windows[0].title = "YouTube".into();
        let readable = count_window_titles(&windows, 1);
        assert_eq!((readable.windows, readable.titled), (2, 1));
    }

    #[test]
    fn title_evidence_ignores_windows_that_prove_nothing() {
        // The window server's own windows keep their titles without permission.
        let windows = [
            raw("Window Server", "Menubar", 1440, 24, 24),
            raw("Dock", "Dock", 1440, 900, 0),
            raw("Brave Browser", "tooltip", 200, 80, 3),
            raw("Some App", "helper", 10, 10, 0),
        ];
        assert_eq!(count_window_titles(&windows, 1).windows, 0);

        let own = [raw("Better Screenshoot", "Library", 980, 660, 0)];
        assert_eq!(count_window_titles(&own, 4242).windows, 0);
    }

    #[test]
    fn keeps_a_normal_titled_app_window() {
        assert!(is_capturable_raw_window(
            &raw("Brave Browser", "YouTube", 1440, 900, 0),
            1
        ));
    }

    #[test]
    fn keeps_a_large_untitled_window() {
        // Some apps report no title but are clearly real windows.
        assert!(is_capturable_raw_window(
            &raw("Some App", "", 1200, 800, 0),
            1
        ));
    }

    #[test]
    fn drops_floating_panels_and_overlays() {
        // Small helper surfaces sit above layer 0 (tooltips, autofill, cursor helpers).
        assert!(!is_capturable_raw_window(
            &raw("CursorUIViewService", "CursorUIViewService", 64, 64, 8),
            1
        ));
        assert!(!is_capturable_raw_window(
            &raw("AutoFill", "AutoFill", 322, 251, 3),
            1
        ));
    }

    #[test]
    fn drops_system_chrome_by_owner_name() {
        for owner in [
            "Control Center",
            "Notification Center",
            "Accessibility Services",
            "AccessibilityVisualsAgent",
            "Dock",
        ] {
            assert!(
                !is_capturable_raw_window(&raw(owner, "Something", 400, 300, 0), 1),
                "{owner} should never be listed"
            );
        }
    }

    #[test]
    fn drops_our_own_windows() {
        let own_pid = 4242;
        assert!(!is_capturable_raw_window(
            &raw("Better Screenshoot", "History", 980, 660, 0),
            own_pid
        ));
    }

    #[test]
    fn drops_tiny_untitled_windows() {
        assert!(!is_capturable_raw_window(
            &raw("Some App", "", 40, 30, 0),
            1
        ));
    }
}
