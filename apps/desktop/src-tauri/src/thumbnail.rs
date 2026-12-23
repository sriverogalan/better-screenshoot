//! The floating thumbnail: a small preview of the capture just taken, in a corner of the
//! screen, with what people usually do next. It leaves by itself after a few seconds.
//!
//! It follows the mouse to another display, so it is always where the user is.
//!
//! There is one at a time. It never takes the keyboard when it appears, and it stays out
//! of the next capture: [`capture_prep`] hides it and [`watch`] brings it back once no
//! capture is running.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

use crate::commands::capture::{add_to_library, work_dir, SavedCapture};
use crate::display_geometry::{self, DesktopRect};
use crate::errors::app_error;
use crate::{capture_prep, capture_session, editor, native, region_selector};

/// Window size in points. The page lays the image and the buttons out inside it.
const SIZE: (f64, f64) = (248.0, 196.0);
const MARGIN: f64 = 16.0;
const TIME_ON_SCREEN: Duration = Duration::from_secs(6);
const TICK: Duration = Duration::from_millis(100);
/// Shown anyway if the page has not said it is ready by then.
const READY_TIMEOUT: Duration = Duration::from_secs(2);
/// Choosing a region and recording it are two steps with a gap in between. The thumbnail
/// waits this long without a capture, so it does not flash in that gap.
const QUIET_BEFORE_SHOWING: Duration = Duration::from_millis(200);
/// The mouse has to stay this long on another display before the thumbnail goes there, so
/// that crossing the edge by accident does not take it away.
const SETTLED_ON_DISPLAY: Duration = Duration::from_millis(300);
/// Longest side of the image that follows the mouse while dragging. macOS draws it at
/// its real size, and a whole capture would cover the screen.
const DRAG_ICON_SIDE: u32 = 180;

/// What the page needs to know.
#[derive(Debug, Clone, Serialize)]
pub struct ThumbnailState {
    pub capture: SavedCapture,
    pub drag_icon: String,
}

struct Current {
    label: String,
    state: ThumbnailState,
    ready: bool,
    /// The user was in the library or the editor before touching the thumbnail.
    user_in_app: bool,
}

static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<Current>> {
    CURRENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Runs `action` on the thumbnail that owns `label`, if it has not been replaced.
fn with_current<T>(label: &str, action: impl FnOnce(&mut Current) -> T) -> Option<T> {
    current()
        .as_mut()
        .filter(|current| current.label == label)
        .map(action)
}

/// The thumbnail's window, if there is one.
pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    let label = current().as_ref()?.label.clone();
    app.get_webview_window(&label)
}

/// Shows `capture` in the corner, in place of any earlier thumbnail.
///
/// `expires` is false for a capture that is nowhere else, neither in the library nor in
/// the clipboard: that one waits for the user.
pub async fn present(app: &AppHandle, capture: &SavedCapture, expires: bool) -> Result<(), String> {
    let source = PathBuf::from(&capture.file_path);
    let icon_path = work_dir(app, "pins")?.join(format!("drag-{}.png", Uuid::new_v4()));
    let drag_icon =
        tauri::async_runtime::spawn_blocking(move || write_drag_icon(&source, &icon_path))
            .await
            .map_err(|error| error.to_string())??;

    dismiss(app);
    let label = format!("thumbnail-{}", &Uuid::new_v4().to_string()[..8]);
    *current() = Some(Current {
        label: label.clone(),
        state: ThumbnailState {
            capture: capture.clone(),
            drag_icon,
        },
        ready: false,
        user_in_app: false,
    });

    let window = match WebviewWindowBuilder::new(app, &label, WebviewUrl::App("/thumbnail".into()))
        .title("Better Screenshoot")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        // One click on a button is enough, without activating the window first.
        .accept_first_mouse(true)
        .shadow(true)
        .visible(false)
        .build()
    {
        Ok(window) => window,
        Err(error) => {
            *current() = None;
            return Err(error.to_string());
        }
    };

    let area = display_geometry::monitor_under_cursor(app)
        .or_else(|| window.primary_monitor().ok().flatten())
        .map(|monitor| display_geometry::monitor_work_area(&monitor));
    match area {
        Some(area) => place(&window, area),
        None => crate::app_warn!("thumbnail: there is no display to put it on"),
    }
    native::disable_window_animation(&window);
    native::make_non_activating(&window);
    native::raise_above_everything(&window);
    capture_prep::return_hidden_windows(app);

    tauri::async_runtime::spawn(watch(app.clone(), window, area, expires));
    Ok(())
}

fn place(window: &WebviewWindow, area: DesktopRect) {
    let (x, y) = corner_origin(SIZE, area);
    match display_geometry::set_window_origin(window, x, y) {
        Ok(()) => crate::app_trace!("thumbnail: placed in the usable area of {area}"),
        Err(error) => crate::app_warn!("thumbnail: could not be placed: {error}"),
    }
}

/// Bottom right of the usable area, clear of the Dock.
fn corner_origin(size: (f64, f64), area: DesktopRect) -> (f64, f64) {
    (
        (area.x + area.width - size.0 - MARGIN).max(area.x),
        (area.y + area.height - size.1 - MARGIN).max(area.y),
    )
}

fn write_drag_icon(source: &Path, target: &Path) -> Result<String, String> {
    image::ImageReader::open(source)
        .map_err(|error| error.to_string())?
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .decode()
        .map_err(|error| error.to_string())?
        .thumbnail(DRAG_ICON_SIDE, DRAG_ICON_SIDE)
        .to_rgba8()
        .save(target)
        .map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attention {
    /// The mouse is over it: the time starts again when it leaves.
    Hovered,
    /// Out of sight, or in the middle of a click or a drag: the time stands still.
    Paused,
    None,
}

/// Time left on screen.
struct Lifetime(Duration);

impl Lifetime {
    /// `false` once the time is over.
    fn tick(&mut self, attention: Attention, elapsed: Duration) -> bool {
        match attention {
            Attention::Hovered => self.0 = TIME_ON_SCREEN,
            Attention::Paused => {}
            Attention::None => self.0 = self.0.saturating_sub(elapsed),
        }
        !self.0.is_zero()
    }
}

/// Tells a mouse brought to the thumbnail from one that was already in that corner, where
/// choosing a region often leaves it. The second kind would keep the thumbnail forever.
#[derive(Default)]
struct Pointer {
    resting: Option<(f64, f64)>,
    moved: bool,
}

impl Pointer {
    /// `true` when the mouse is inside `bounds` and has moved since the first call.
    fn is_over(&mut self, position: (f64, f64), bounds: DesktopRect) -> bool {
        let resting = *self.resting.get_or_insert(position);
        self.moved |= position != resting;
        self.moved && bounds.contains(position.0, position.1)
    }
}

/// Decides when the thumbnail goes to the display where the mouse is.
struct Follower {
    /// Usable area of the display the thumbnail is on.
    area: Option<DesktopRect>,
    /// Another one the mouse is on, and for how long.
    next: Option<(DesktopRect, Duration)>,
}

impl Follower {
    fn new(area: Option<DesktopRect>) -> Self {
        Self { area, next: None }
    }

    /// The area to move to, once the mouse has settled there. `under_mouse` is `None` when
    /// it is unknown or the thumbnail must stay where it is.
    fn tick(&mut self, under_mouse: Option<DesktopRect>, elapsed: Duration) -> Option<DesktopRect> {
        let Some(area) = under_mouse.filter(|area| Some(*area) != self.area) else {
            self.next = None;
            return None;
        };
        let settled = match self.next {
            Some((next, time)) if next == area => time + elapsed,
            _ => Duration::ZERO,
        };
        if settled < SETTLED_ON_DISPLAY {
            self.next = Some((area, settled));
            return None;
        }
        *self = Self::new(Some(area));
        Some(area)
    }
}

/// `true` while a capture is being prepared or taken.
fn capture_in_progress() -> bool {
    capture_session::is_active() || region_selector::is_open()
}

/// Shows the thumbnail when nothing is being captured, and closes it when its time is up.
async fn watch(
    app: AppHandle,
    window: WebviewWindow,
    area: Option<DesktopRect>,
    expires: bool,
) {
    let mut follower = Follower::new(area);
    let mut lifetime = Lifetime(TIME_ON_SCREEN);
    let mut pointer = Pointer::default();
    let mut waited = Duration::ZERO;
    let mut quiet = Duration::ZERO;
    let mut last = Instant::now();
    loop {
        tokio::time::sleep(TICK).await;
        let elapsed = last.elapsed();
        last = Instant::now();
        waited += elapsed;
        let Some(ready) = with_current(window.label(), |current| current.ready) else {
            return;
        };

        quiet = if capture_in_progress() {
            Duration::ZERO
        } else {
            quiet + elapsed
        };
        let visible = window.is_visible().unwrap_or(false);
        if !visible && quiet >= QUIET_BEFORE_SHOWING && (ready || waited >= READY_TIMEOUT) {
            show(&window);
        }

        note_where_the_user_is(&app, &window);
        // In the middle of a click or a drag it stays under the mouse.
        let under_mouse = if native::mouse_button_is_down() {
            None
        } else {
            display_geometry::monitor_under_cursor(&app)
                .map(|monitor| display_geometry::monitor_work_area(&monitor))
        };
        if let Some(area) = follower.tick(under_mouse, elapsed) {
            place(&window, area);
            // The user has not seen it there yet, and the mouse may already be in that corner.
            lifetime = Lifetime(TIME_ON_SCREEN);
            pointer = Pointer::default();
        }
        // The page cannot tell: a webview gets no hover events in an inactive app.
        let attention = if !visible || native::mouse_button_is_down() {
            Attention::Paused
        } else if is_under_cursor(&app, &window, &mut pointer) {
            Attention::Hovered
        } else {
            Attention::None
        };
        if !lifetime.tick(attention, elapsed) && expires {
            close(&app, &window);
            return;
        }
    }
}

/// Checked again on the main thread, where captures hide windows too: one that starts now
/// either stops this or hides the window afterwards.
fn show(window: &WebviewWindow) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if !capture_in_progress() {
            native::show_without_focus(&target);
        }
    });
}

fn is_under_cursor(app: &AppHandle, window: &WebviewWindow, pointer: &mut Pointer) -> bool {
    match (
        display_geometry::cursor_point(app),
        display_geometry::window_bounds(window),
    ) {
        (Some(position), Some(bounds)) => pointer.is_over(position, bounds),
        _ => false,
    }
}

fn note_where_the_user_is(app: &AppHandle, window: &WebviewWindow) {
    if window.is_focused().unwrap_or(false) {
        return;
    }
    let in_app = capture_prep::user_is_in_app(app);
    with_current(window.label(), |current| current.user_in_app = in_app);
}

/// Takes the thumbnail away. Clicking on it made this the active app, so the user goes
/// back to where they were.
fn close(app: &AppHandle, window: &WebviewWindow) {
    let Some(user_in_app) = with_current(window.label(), |current| current.user_in_app) else {
        return;
    };
    let had_focus = window.is_focused().unwrap_or(false);
    dismiss(app);
    if had_focus && !user_in_app {
        native::activate_previous_app(app);
    }
}

/// Takes the thumbnail away and leaves the focus alone.
pub fn dismiss(app: &AppHandle) {
    let window = window(app);
    *current() = None;
    if let Some(window) = window {
        let _ = window.destroy();
    }
}

#[tauri::command]
pub fn thumbnail_state(window: WebviewWindow) -> Option<ThumbnailState> {
    with_current(window.label(), |current| current.state.clone())
}

/// The page has drawn the image, so the window can appear without a flash.
#[tauri::command]
pub fn thumbnail_ready(window: WebviewWindow) {
    with_current(window.label(), |current| current.ready = true);
}

#[tauri::command]
pub async fn close_thumbnail(app: AppHandle, window: WebviewWindow) {
    close(&app, &window);
}

#[tauri::command]
pub async fn edit_thumbnail(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let Some(state) = thumbnail_state(window) else {
        return Ok(());
    };
    if !Path::new(&state.capture.file_path).exists() {
        return Err(app_error("captureFileMissing"));
    }
    // Presenting it in the editor takes the thumbnail away.
    editor::present(&app, &state.capture)
}

/// Adds a capture that was only a working file to the library.
#[tauri::command]
pub async fn save_thumbnail(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<ThumbnailState>, String> {
    let Some(state) = thumbnail_state(window.clone()) else {
        return Ok(None);
    };
    if state.capture.in_library {
        return Ok(Some(state));
    }
    let bytes =
        std::fs::read(&state.capture.file_path).map_err(|_| app_error("captureFileMissing"))?;
    let saved = add_to_library(&app, &bytes, state.capture.width, state.capture.height).await?;
    Ok(with_current(window.label(), |current| {
        current.state.capture = saved;
        current.state.clone()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn it_leaves_when_its_time_is_up() {
        let mut lifetime = Lifetime(TIME_ON_SCREEN);
        for _ in 0..5 {
            assert!(lifetime.tick(Attention::None, SECOND));
        }
        assert!(!lifetime.tick(Attention::None, SECOND));
    }

    #[test]
    fn the_mouse_over_it_starts_the_time_again() {
        let mut lifetime = Lifetime(SECOND * 2);
        assert!(lifetime.tick(Attention::None, SECOND));
        assert!(lifetime.tick(Attention::Hovered, SECOND));
        assert_eq!(lifetime.0, TIME_ON_SCREEN);
    }

    #[test]
    fn a_drag_or_a_capture_stops_the_time() {
        let mut lifetime = Lifetime(SECOND);
        for _ in 0..60 {
            assert!(lifetime.tick(Attention::Paused, SECOND));
        }
        assert!(!lifetime.tick(Attention::None, SECOND));
    }

    #[test]
    fn a_mouse_that_was_already_there_does_not_keep_it() {
        let bounds = DesktopRect {
            x: 100.0,
            y: 100.0,
            width: 50.0,
            height: 50.0,
        };
        let mut pointer = Pointer::default();
        assert!(!pointer.is_over((120.0, 120.0), bounds));
        assert!(!pointer.is_over((120.0, 120.0), bounds));
        assert!(pointer.is_over((121.0, 120.0), bounds), "it moved");
        assert!(pointer.is_over((121.0, 120.0), bounds), "and stays over it");
        assert!(!pointer.is_over((10.0, 10.0), bounds));
    }

    const LAPTOP: DesktopRect = DesktopRect {
        x: 0.0,
        y: 33.0,
        width: 1728.0,
        height: 1084.0,
    };
    const EXTERNAL: DesktopRect = DesktopRect {
        x: -336.0,
        y: -1415.0,
        width: 2560.0,
        height: 1415.0,
    };

    #[test]
    fn it_follows_a_mouse_that_settles_on_another_display() {
        let mut follower = Follower::new(Some(LAPTOP));
        assert_eq!(follower.tick(Some(LAPTOP), TICK), None);
        for _ in 0..3 {
            assert_eq!(follower.tick(Some(EXTERNAL), TICK), None);
        }
        assert_eq!(follower.tick(Some(EXTERNAL), TICK), Some(EXTERNAL));
        assert_eq!(follower.tick(Some(EXTERNAL), SECOND), None, "it is there");
        follower.tick(Some(LAPTOP), TICK);
        assert_eq!(follower.tick(Some(LAPTOP), SECOND), Some(LAPTOP), "and back");
    }

    #[test]
    fn crossing_the_edge_or_dragging_does_not_move_it() {
        let mut follower = Follower::new(Some(LAPTOP));
        for _ in 0..10 {
            assert_eq!(follower.tick(Some(EXTERNAL), TICK), None);
            assert_eq!(follower.tick(Some(EXTERNAL), TICK), None);
            assert_eq!(follower.tick(Some(LAPTOP), TICK), None);
        }
        for _ in 0..10 {
            assert_eq!(follower.tick(Some(EXTERNAL), TICK), None);
            assert_eq!(follower.tick(None, SECOND), None, "button down");
        }
    }

    #[test]
    fn it_sits_in_the_corner_of_the_screen_in_use() {
        // A screen above and to the left of the main one.
        let area = DesktopRect {
            x: -336.0,
            y: -1415.0,
            width: 2560.0,
            height: 1415.0,
        };
        let (x, y) = corner_origin(SIZE, area);
        assert_eq!(x + SIZE.0 + MARGIN, 2224.0);
        assert_eq!(y + SIZE.1 + MARGIN, 0.0);
    }

    #[test]
    fn the_drag_icon_is_small_whatever_the_capture() {
        let dir = std::env::temp_dir().join(format!("bs-thumb-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (source, target) = (dir.join("a.png"), dir.join("icon.png"));
        image::RgbaImage::new(1200, 600).save(&source).unwrap();
        write_drag_icon(&source, &target).unwrap();
        assert_eq!(image::image_dimensions(&target).unwrap(), (180, 90));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
