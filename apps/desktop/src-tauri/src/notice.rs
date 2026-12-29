//! A short message near the bottom of the screen, for actions that leave nothing else to
//! see. It never takes the keyboard, and clicks go through it.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

use crate::display_geometry::{self, DesktopRect};
use crate::{capture_session, native, region_selector};

const SIZE: (f64, f64) = (360.0, 76.0);
const MARGIN: f64 = 32.0;
const TIME_ON_SCREEN: Duration = Duration::from_millis(2500);
const TICK: Duration = Duration::from_millis(50);
/// Shown anyway if the page has not said it is ready by then.
const READY_TIMEOUT: Duration = Duration::from_secs(2);
/// The page cuts the preview to what fits; this only keeps a long text out of it.
const PREVIEW_LETTERS: usize = 120;
/// Longest wait for a capture that has its result to end. It takes a moment.
const END_OF_CAPTURE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Notice {
    /// It stays until another one replaces it.
    Reading,
    Text { preview: String },
    Code { preview: String },
    Nothing,
    /// A capture that is shown nowhere else was copied and saved, or only one of them.
    Captured,
    Copied,
    Saved,
}

impl Notice {
    pub fn text(text: &str) -> Self {
        Self::Text { preview: preview(text) }
    }

    pub fn code(text: &str) -> Self {
        Self::Code { preview: preview(text) }
    }

    /// What happened to a capture that was copied, saved or both.
    pub fn capture(copied: bool, saved: bool) -> Self {
        match (copied, saved) {
            (true, true) => Self::Captured,
            (true, false) => Self::Copied,
            _ => Self::Saved,
        }
    }
}

/// The start of a text, in one line.
fn preview(text: &str) -> String {
    // Enough words for the preview, whatever the length of the text.
    let words: Vec<&str> = text.split_whitespace().take(PREVIEW_LETTERS).collect();
    words.join(" ").chars().take(PREVIEW_LETTERS).collect()
}

struct Current {
    label: String,
    notice: Notice,
    ready: bool,
    time_left: Duration,
}

impl Current {
    fn new(label: String, notice: Notice) -> Self {
        Self { label, notice, ready: false, time_left: TIME_ON_SCREEN }
    }

    fn replace(&mut self, notice: Notice) {
        self.notice = notice;
        self.time_left = TIME_ON_SCREEN;
    }

    /// `false` once the user has had time to read it.
    fn tick(&mut self, visible: bool, elapsed: Duration) -> bool {
        if visible && self.notice != Notice::Reading {
            self.time_left = self.time_left.saturating_sub(elapsed);
        }
        !self.time_left.is_zero()
    }
}

static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<Current>> {
    CURRENT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_current<T>(label: &str, action: impl FnOnce(&mut Current) -> T) -> Option<T> {
    current()
        .as_mut()
        .filter(|current| current.label == label)
        .map(action)
}

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    let label = current().as_ref()?.label.clone();
    app.get_webview_window(&label)
}

/// `true` while the user is choosing or taking a capture: the notice must not be in it.
fn capture_in_progress() -> bool {
    capture_session::is_active() || region_selector::is_open()
}

/// Shows `notice` once the capture that asks for it has ended.
pub fn show_after_capture(app: &AppHandle, notice: Notice) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let asked = Instant::now();
        while capture_in_progress() && asked.elapsed() < END_OF_CAPTURE {
            tokio::time::sleep(TICK).await;
        }
        show(&app, notice);
    });
}

/// Shows `notice`, in the same window if there is already one.
pub fn show(app: &AppHandle, notice: Notice) {
    if capture_in_progress() {
        return dismiss(app);
    }
    if let Some(window) = window(app) {
        with_current(window.label(), |current| current.replace(notice.clone()));
        let _ = app.emit_to(window.label(), "notice-changed", notice);
        return;
    }
    if let Err(error) = open(app, notice) {
        *current() = None;
        crate::app_warn!("the notice could not be shown: {error}");
    }
}

fn open(app: &AppHandle, notice: Notice) -> Result<(), String> {
    let label = format!("notice-{}", &Uuid::new_v4().to_string()[..8]);
    *current() = Some(Current::new(label.clone(), notice));
    let window = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("/notice".into()))
        .title("Better Screenshoot")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;
    let _ = window.set_ignore_cursor_events(true);

    let area = display_geometry::monitor_under_cursor(app)
        .or_else(|| window.primary_monitor().ok().flatten())
        .map(|monitor| display_geometry::monitor_work_area(&monitor));
    if let Some(area) = area {
        let (x, y) = origin(area);
        let _ = display_geometry::set_window_origin(&window, x, y);
    }
    native::disable_window_animation(&window);
    native::make_non_activating(&window);
    native::show_on_every_space(&window);
    native::raise_above_everything(&window);
    tauri::async_runtime::spawn(watch(app.clone(), window));
    Ok(())
}

/// Centred, a little above the bottom of the usable area.
fn origin(area: DesktopRect) -> (f64, f64) {
    let (x, _) = display_geometry::centered_origin(SIZE, area);
    (x, (area.y + area.height - SIZE.1 - MARGIN).max(area.y))
}

/// Shows the window once its page is drawn, and closes it when its time is up.
async fn watch(app: AppHandle, window: WebviewWindow) {
    let opened = Instant::now();
    let mut last = opened;
    loop {
        tokio::time::sleep(TICK).await;
        let elapsed = last.elapsed();
        last = Instant::now();
        let visible = window.is_visible().unwrap_or(false);
        let Some((ready, stays)) = with_current(window.label(), |current| {
            (current.ready, current.tick(visible, elapsed))
        }) else {
            return;
        };
        if !stays {
            return dismiss(&app);
        }
        if !visible && (ready || opened.elapsed() >= READY_TIMEOUT) {
            let target = window.clone();
            let _ = window.run_on_main_thread(move || {
                // Captures take it away on this thread too, so it cannot come back in one.
                if with_current(target.label(), |_| ()).is_some() {
                    native::show_without_focus(&target);
                }
            });
        }
    }
}

pub fn dismiss(app: &AppHandle) {
    let window = window(app);
    *current() = None;
    if let Some(window) = window {
        let _ = window.destroy();
    }
}

#[tauri::command]
pub fn notice_state(window: WebviewWindow) -> Option<Notice> {
    with_current(window.label(), |current| current.notice.clone())
}

/// The page has drawn the message, so the window can appear without a flash.
#[tauri::command]
pub fn notice_ready(window: WebviewWindow) {
    with_current(window.label(), |current| current.ready = true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_is_one_short_line() {
        assert_eq!(preview("  Hola\n\n mundo\t!"), "Hola mundo !");
        let long = preview(&"ñandú ".repeat(5_000));
        assert_eq!(long.chars().count(), PREVIEW_LETTERS);
    }

    #[test]
    fn it_says_only_what_happened_to_the_capture() {
        assert_eq!(Notice::capture(true, true), Notice::Captured);
        assert_eq!(Notice::capture(true, false), Notice::Copied);
        assert_eq!(Notice::capture(false, true), Notice::Saved);
        // The page looks its text and its icon up by this name.
        assert_eq!(
            serde_json::to_string(&Notice::capture(true, true)).unwrap(),
            r#"{"kind":"captured"}"#
        );
    }

    #[test]
    fn it_waits_while_reading_and_leaves_after_the_result() {
        let mut current = Current::new("notice-1".into(), Notice::Reading);
        assert!(current.tick(true, Duration::from_secs(40)));
        current.replace(Notice::Nothing);
        assert!(current.tick(true, TIME_ON_SCREEN - TICK));
        assert!(!current.tick(true, TICK));
    }

    #[test]
    fn its_time_starts_when_it_can_be_seen() {
        let mut current = Current::new("notice-1".into(), Notice::text("hola"));
        assert!(current.tick(false, Duration::from_secs(10)));
        assert!(!current.tick(true, TIME_ON_SCREEN));
    }

    #[test]
    fn it_sits_centred_above_the_bottom() {
        let area = DesktopRect { x: 100.0, y: 25.0, width: 1360.0, height: 800.0 };
        assert_eq!(origin(area), (600.0, 717.0));
    }
}
