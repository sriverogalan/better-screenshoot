//! Capture delay: a short countdown before the shutter, so menus, hover states and
//! tooltips can be set up before the frame is taken.

use std::future::Future;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Label of the countdown window. Kept apart from the capture windows so hiding
/// everything before a capture can close it first.
pub const COUNTDOWN_LABEL: &str = "countdown";

/// Longest delay the UI offers. Anything longer is a mistake, not an intent.
pub const MAX_DELAY_SECS: u32 = 30;

/// Clamps a requested delay into the supported range.
pub fn clamp_delay(secs: u32) -> u32 {
    secs.min(MAX_DELAY_SECS)
}

/// How a countdown ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownOutcome {
    /// The delay is over (or there was none): take the picture.
    Finished,
    /// The user asked for something else meanwhile: do not capture.
    Cancelled,
}

/// Shows the countdown window and waits for the delay to elapse, then closes it.
///
/// The window is closed *before* the caller takes the frame, so the counter never
/// appears in the capture. Returns [`CountdownOutcome::Cancelled`] when the window was
/// closed early, for example because the user opened the library.
pub async fn run_countdown(app: &AppHandle, secs: u32) -> CountdownOutcome {
    let secs = clamp_delay(secs);
    if secs == 0 {
        return CountdownOutcome::Finished;
    }

    let _ = close_countdown(app);

    let url = format!("/countdown?secs={secs}");
    let window = match WebviewWindowBuilder::new(app, COUNTDOWN_LABEL, WebviewUrl::App(url.into()))
        .title("Better Screenshoot")
        .inner_size(132.0, 132.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .shadow(false)
        .content_protected(true)
        .visible(false)
        .build()
    {
        Ok(window) => window,
        Err(_error) => {
            // Without the window there is nothing to count down, so do not delay the capture.
            return CountdownOutcome::Finished;
        }
    };

    if let Some(monitor) = crate::display_geometry::monitor_under_cursor(app)
        .or_else(|| window.current_monitor().ok().flatten())
    {
        let area = crate::display_geometry::monitor_work_area(&monitor);
        let (x, y) = crate::display_geometry::centered_origin((132.0, 132.0), area);
        let _ = crate::display_geometry::set_window_origin(&window, x, y);
    }
    // A window that fades out was still faintly visible in the picture.
    crate::native::disable_window_animation(&window);

    crate::native::make_non_activating(&window);
    crate::native::raise_above_everything(&window);
    let _ = window.show();

    let outcome = count_down(
        secs,
        crate::capture_session::keep_alive,
        // Closed because the user asked for something else.
        || app.get_webview_window(COUNTDOWN_LABEL).is_some(),
        || tokio::time::sleep(Duration::from_secs(1)),
    )
    .await;
    if outcome == CountdownOutcome::Cancelled {
        return outcome;
    }

    let _ = close_countdown(app);
    // Give the compositor a moment to remove it before the caller captures.
    tokio::time::sleep(Duration::from_millis(80)).await;
    CountdownOutcome::Finished
}

/// Waits `secs` ticks, and stops early once the countdown is no longer showing.
async fn count_down<Fut: Future<Output = ()>>(
    secs: u32,
    mut keep_alive: impl FnMut(),
    mut still_showing: impl FnMut() -> bool,
    mut tick: impl FnMut() -> Fut,
) -> CountdownOutcome {
    for _ in 0..secs {
        keep_alive();
        tick().await;
        if !still_showing() {
            return CountdownOutcome::Cancelled;
        }
    }
    CountdownOutcome::Finished
}

/// Closes the countdown window if it exists.
pub fn close_countdown(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(COUNTDOWN_LABEL) {
        window.destroy().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_delay_means_no_countdown() {
        assert_eq!(clamp_delay(0), 0);
    }

    #[test]
    fn keeps_a_normal_delay_untouched() {
        assert_eq!(clamp_delay(3), 3);
        assert_eq!(clamp_delay(5), 5);
        assert_eq!(clamp_delay(10), 10);
    }

    #[test]
    fn clamps_an_absurd_delay() {
        assert_eq!(clamp_delay(600), MAX_DELAY_SECS);
    }

    #[test]
    fn a_full_countdown_finishes() {
        let mut ticks = 0;
        let outcome = tauri::async_runtime::block_on(count_down(
            3,
            || {},
            || true,
            || {
                ticks += 1;
                std::future::ready(())
            },
        ));
        assert_eq!(outcome, CountdownOutcome::Finished);
        assert_eq!(ticks, 3);
    }

    #[test]
    fn closing_the_countdown_cancels_it() {
        let mut checks = 0;
        let outcome = tauri::async_runtime::block_on(count_down(
            5,
            || {},
            || {
                checks += 1;
                // The user opens the library during the second second.
                checks < 2
            },
            || std::future::ready(()),
        ));
        assert_eq!(outcome, CountdownOutcome::Cancelled);
        assert_eq!(checks, 2, "it stops at the first check after the window closed");
    }
}
