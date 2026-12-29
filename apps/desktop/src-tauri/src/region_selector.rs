//! Picking a region with a live, transparent overlay.
//!
//! macOS has its own selector for stills, which returns an image. Recording a GIF or a
//! scrolling page needs the coordinates instead, and so does repeating the last region, so
//! they use this overlay. The user can choose it for every region too. It shows the real
//! screen underneath rather than a frozen picture of it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use capture_core::types::DisplayInfo;
use capture_core::WindowPlace;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::state::AppState;
use crate::{capture_prep, display_geometry, native};

const OVERLAY_LABEL: &str = "overlay";
/// macOS gives a press on the topmost row of the screen to nobody, so the overlay starts
/// a little above it. The view takes these rows into account.
const ROWS_ABOVE_SCREEN: f64 = 2.0;
const FOLLOW_INTERVAL: Duration = Duration::from_millis(90);
/// Longest wait for the overlay to leave the screen. It normally takes a frame or two.
const LEAVE_TIMEOUT: Duration = Duration::from_millis(1_500);
const LEAVE_POLL: Duration = Duration::from_millis(8);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorState {
    /// `area`, `scroll` or `gif`.
    pub tool: String,
    pub display: DisplayInfo,
    /// Windows that a click picks, front to back. Only for `scroll`.
    pub windows: Vec<PickableWindow>,
}

/// The part of a window that is on the display, in points from its corner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickableWindow {
    pub pid: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Smallest side of a window that can be picked.
const MIN_WINDOW_SIDE: i32 = 100;

impl SelectorState {
    fn new(tool: String, display: DisplayInfo) -> Self {
        let windows = if tool == "scroll" {
            on_display(&display, capture_core::windows_in_sight())
        } else {
            Vec::new()
        };
        Self {
            tool,
            display,
            windows,
        }
    }
}

fn on_display(display: &DisplayInfo, windows: Vec<WindowPlace>) -> Vec<PickableWindow> {
    windows
        .into_iter()
        .filter_map(|window| {
            let left = (window.x - display.x).max(0);
            let top = (window.y - display.y).max(0);
            let right = (window.x - display.x + window.width as i32).min(display.width as i32);
            let bottom = (window.y - display.y + window.height as i32).min(display.height as i32);
            let (width, height) = (right - left, bottom - top);
            (width >= MIN_WINDOW_SIDE && height >= MIN_WINDOW_SIDE).then_some(PickableWindow {
                pid: window.pid,
                x: left,
                y: top,
                width: width as u32,
                height: height as u32,
            })
        })
        .collect()
}

/// Every time the selector opens or closes a new turn starts. Work left over from an
/// earlier turn (a window about to be shown, a move to another screen) finds its turn
/// over and does nothing. Without this the overlay could come back after being closed
/// and stay, dimming the screen and whatever was being recorded.
struct Selector {
    turn: u64,
    /// From the moment it is asked for, before it has a screen.
    open: bool,
    state: Option<SelectorState>,
}

impl Selector {
    const fn new() -> Self {
        Self {
            turn: 0,
            open: false,
            state: None,
        }
    }

    fn open(&mut self) -> u64 {
        self.turn += 1;
        self.open = true;
        self.state = None;
        self.turn
    }

    fn close(&mut self) {
        self.turn += 1;
        self.open = false;
        self.state = None;
    }

    /// Puts the selector on a screen. `false` if `turn` is over.
    fn place(&mut self, turn: u64, state: &SelectorState) -> bool {
        if turn != self.turn {
            return false;
        }
        self.state = Some(state.clone());
        true
    }

    fn placed(&self, turn: u64) -> Option<SelectorState> {
        self.state.clone().filter(|_| turn == self.turn)
    }
}

static SELECTOR: Mutex<Selector> = Mutex::new(Selector::new());
/// Number of the overlay in the window server, or 0. A window that was never on screen
/// may not have one, so it is read every time the overlay is shown.
#[cfg(target_os = "macos")]
static OVERLAY_NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn selector() -> std::sync::MutexGuard<'static, Selector> {
    SELECTOR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `true` from the moment the selector is asked for until it is closed.
pub fn is_open() -> bool {
    selector().open
}

/// The display under the mouse, or the main one.
fn active_display(app: &AppHandle) -> Option<DisplayInfo> {
    let displays = app.state::<AppState>().provider.list_displays().ok()?;
    let under_cursor = display_geometry::cursor_point(app).and_then(|(x, y)| {
        displays.iter().find(|display| {
            let (left, top) = (display.x as f64, display.y as f64);
            x >= left
                && x < left + display.width as f64
                && y >= top
                && y < top + display.height as f64
        })
    });
    under_cursor
        .or_else(|| displays.iter().find(|display| display.is_primary))
        .or(displays.first())
        .cloned()
}

/// Opens the overlay on the screen under the mouse.
pub fn open(app: &AppHandle, tool: &str) {
    let app = app.clone();
    let tool = tool.to_string();
    let turn = selector().open();
    crate::app_trace!("selector {turn}: opening for {tool}");
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            capture_prep::hide_app_windows_before_capture(&app).await;
            let Some(display) = active_display(&app) else {
                selector().close();
                capture_prep::restore_hidden_windows(&app);
                let _ = app.emit(
                    "capture-error",
                    crate::errors::AppErrorPayload::new("noDisplaysFound"),
                );
                return;
            };
            show_on(&app, turn, SelectorState::new(tool, display));
            follow_mouse(&app, turn).await;
        });
    });
}

fn cover(overlay: &WebviewWindow, display: &DisplayInfo) {
    let _ = display_geometry::set_window_origin(
        overlay,
        display.x as f64,
        display.y as f64 - ROWS_ABOVE_SCREEN,
    );
    let _ = display_geometry::set_window_size(
        overlay,
        display.width as f64,
        display.height as f64 + ROWS_ABOVE_SCREEN,
    );
}

/// Gives the hidden overlay its style and size when the app starts. Resized only when first shown,
/// its page could still have the old height when the user pressed the mouse.
pub fn prepare(app: &AppHandle) {
    let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) else {
        return;
    };
    native::make_non_activating(&overlay);
    if let Some(display) = active_display(app) {
        cover(&overlay, &display);
    }
}

fn show_on(app: &AppHandle, turn: u64, state: SelectorState) {
    let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) else {
        crate::app_warn!("selector {turn}: there is no overlay window");
        return;
    };
    if !selector().place(turn, &state) {
        crate::app_trace!("selector {turn}: closed before it was shown");
        return;
    }
    let _ = app.emit_to(OVERLAY_LABEL, "overlay-show", &state);
    // Windows are shown and hidden on the main thread. Checked there, the turn cannot end
    // between the check and the window appearing without a later `hide` taking it away.
    let _ = app.run_on_main_thread(move || {
        if selector().placed(turn).is_none() {
            crate::app_trace!("selector {turn}: closed before it was shown");
            return;
        }
        cover(&overlay, &state.display);
        native::raise_above_everything(&overlay);
        let _ = overlay.show();
        let _ = overlay.set_focus();
        #[cfg(target_os = "macos")]
        match native::window_number(&overlay) {
            Some(number) => OVERLAY_NUMBER.store(number, std::sync::atomic::Ordering::SeqCst),
            None => crate::app_warn!("selector {turn}: the overlay has no window number"),
        }
    });
}

/// Moves the overlay when the mouse goes to another screen, so any of them can be used.
async fn follow_mouse(app: &AppHandle, turn: u64) {
    loop {
        tokio::time::sleep(FOLLOW_INTERVAL).await;
        let Some(state) = selector().placed(turn) else {
            return;
        };
        if native::mouse_button_is_down() {
            continue;
        }
        if let Some(display) = active_display(app) {
            if display.id != state.display.id {
                show_on(app, turn, SelectorState::new(state.tool, display));
            }
        }
    }
}

/// What the overlay is being used for. It asks when it loads after being opened.
#[tauri::command]
pub fn region_selector_state() -> Option<SelectorState> {
    selector().state.clone()
}

pub fn dismiss(app: &AppHandle) {
    selector().close();
    if let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) {
        if let Err(error) = overlay.hide() {
            crate::app_warn!("the overlay could not be hidden: {error}");
        }
    }
}

/// The overlay's number, once the window server has given it one.
fn overlay_number() -> Option<u32> {
    Some(OVERLAY_NUMBER.load(std::sync::atomic::Ordering::SeqCst)).filter(|number| *number != 0)
}

fn is_on_screen(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(number) = overlay_number() {
        return capture_core::window_is_on_screen(number);
    }
    app.get_webview_window(OVERLAY_LABEL)
        .is_some_and(|overlay| overlay.is_visible().unwrap_or(false))
}

/// Waits until a dismissed overlay is out of the picture. It dims the screen, so nothing
/// may be captured before, and a capture that cannot be clean is an error.
pub async fn wait_until_gone(app: &AppHandle) -> Result<(), String> {
    let started = Instant::now();
    if !wait_while(|| is_on_screen(app), LEAVE_TIMEOUT).await {
        crate::app_warn!("the overlay was still on screen after {LEAVE_TIMEOUT:?}");
        dismiss(app);
        return Err(crate::errors::app_error("captureFailed"));
    }
    crate::app_trace!(
        "the overlay left the screen in {:?}, according to {}",
        started.elapsed(),
        match overlay_number() {
            Some(_) => "the window server",
            None => "the app only",
        }
    );
    Ok(())
}

/// `false` if `condition` still holds after `timeout`.
async fn wait_while(mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while condition() {
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(LEAVE_POLL).await;
    }
    true
}

/// The user cancelled: whatever was open before comes back.
#[tauri::command]
pub fn cancel_region_selector(app: AppHandle) {
    dismiss(&app);
    if crate::capture_session::is_active() {
        return;
    }
    capture_prep::go_back(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_screen(id: u32) -> SelectorState {
        SelectorState {
            tool: "gif".into(),
            display: DisplayInfo {
                id,
                name: "Test".into(),
                width: 1440,
                height: 900,
                scale_factor: 2.0,
                is_primary: true,
                x: 0,
                y: 0,
            },
            windows: Vec::new(),
        }
    }

    #[test]
    fn only_the_part_of_a_window_on_the_display_is_picked() {
        let display = DisplayInfo {
            x: 1440,
            y: -100,
            ..on_screen(1).display
        };
        let window = |x, y, width, height| WindowPlace {
            pid: 5,
            x,
            y,
            width,
            height,
        };
        let windows = vec![
            window(1500, 0, 600, 500),
            // Half on the display to the left.
            window(1240, -100, 400, 300),
            window(0, 0, 1440, 900),
            // Only a strip of it.
            window(1400, 0, 100, 500),
        ];
        let places: Vec<_> = on_display(&display, windows)
            .iter()
            .map(|window| (window.x, window.y, window.width, window.height))
            .collect();
        assert_eq!(places, [(60, 100, 600, 500), (0, 0, 200, 300)]);
    }

    #[test]
    fn a_move_to_another_screen_does_not_reopen_a_closed_selector() {
        let mut selector = Selector::new();
        let turn = selector.open();
        assert!(selector.place(turn, &on_screen(1)));
        // `follow_mouse` has read the state and is looking for the display.
        assert!(selector.placed(turn).is_some());
        selector.close();
        assert!(!selector.place(turn, &on_screen(2)));
        assert!(selector.state.is_none());
    }

    #[test]
    fn a_window_waiting_to_be_shown_is_not_shown_after_closing() {
        let mut selector = Selector::new();
        let turn = selector.open();
        selector.place(turn, &on_screen(1));
        selector.close();
        assert!(selector.placed(turn).is_none());
    }

    #[test]
    fn opening_twice_leaves_only_the_second_one_in_charge() {
        let mut selector = Selector::new();
        let first = selector.open();
        let second = selector.open();
        assert!(!selector.place(first, &on_screen(1)));
        assert!(selector.place(second, &on_screen(2)));
        assert!(selector.placed(first).is_none(), "the first stops following");
        assert_eq!(selector.placed(second).unwrap().display.id, 2);
    }

    #[tokio::test]
    async fn the_wait_ends_with_the_overlay_or_gives_up() {
        let mut checks = 0;
        let left = wait_while(
            || {
                checks += 1;
                checks < 4
            },
            Duration::from_secs(5),
        )
        .await;
        assert!(left);
        assert_eq!(checks, 4);
        assert!(!wait_while(|| true, Duration::from_millis(30)).await);
    }
}
