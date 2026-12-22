//! One capture at a time.
//!
//! A capture holds a [`CaptureSessionGuard`] from the moment it starts hiding windows
//! until its result is on screen; dropping it ends the session on every path, errors
//! included. Opening the library or the settings aborts the session: the capture notices
//! through [`CaptureSessionGuard::is_current`] and stops touching the screen.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter};

/// Token of the running capture, or 0.
static CURRENT: AtomicU64 = AtomicU64::new(0);
static NEXT: AtomicU64 = AtomicU64::new(0);
static LAST_SIGN_OF_LIFE_MS: AtomicU64 = AtomicU64::new(0);

/// A session silent for this long is considered dead, so one bug cannot disable capturing
/// until the app restarts. Anything that waits for the user calls [`keep_alive`].
const STALE_MS: u64 = 8_000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn is_active() -> bool {
    CURRENT.load(Ordering::SeqCst) != 0
        && now_ms().saturating_sub(LAST_SIGN_OF_LIFE_MS.load(Ordering::SeqCst)) <= STALE_MS
}

pub fn keep_alive() {
    LAST_SIGN_OF_LIFE_MS.store(now_ms(), Ordering::SeqCst);
}

/// Claims the session. Returns 0 when another capture is still running.
fn claim() -> u64 {
    if is_active() {
        return 0;
    }
    let token = NEXT.fetch_add(1, Ordering::SeqCst) + 1;
    keep_alive();
    CURRENT.store(token, Ordering::SeqCst);
    token
}

fn release(token: u64) -> bool {
    token != 0
        && CURRENT
            .compare_exchange(token, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}

/// Ends whatever capture is running because the user asked for something else.
pub fn abort(app: &AppHandle) {
    if CURRENT.swap(0, Ordering::SeqCst) != 0 {
        let _ = app.emit("capture-session-ended", ());
    }
}

pub struct CaptureSessionGuard {
    app: AppHandle,
    token: u64,
}

impl CaptureSessionGuard {
    pub fn begin(app: &AppHandle) -> Self {
        let token = claim();
        if token != 0 {
            let _ = app.emit("capture-session-active", ());
        }
        Self {
            app: app.clone(),
            token,
        }
    }

    /// `false` when another capture was already running.
    pub fn is_owner(&self) -> bool {
        self.token != 0
    }

    /// `false` once the capture was aborted.
    pub fn is_current(&self) -> bool {
        self.check().is_current()
    }

    /// A copy of [`Self::is_current`] the capture can carry into other tasks.
    pub fn check(&self) -> SessionCheck {
        SessionCheck(self.token)
    }
}

/// Tells whether one capture session is still running, without owning it.
#[derive(Debug, Clone, Copy)]
pub struct SessionCheck(u64);

impl SessionCheck {
    /// `false` once the capture was aborted or has ended.
    pub fn is_current(&self) -> bool {
        self.0 != 0 && CURRENT.load(Ordering::SeqCst) == self.0
    }
}

impl Drop for CaptureSessionGuard {
    fn drop(&mut self) {
        if release(self.token) {
            let _ = self.app.emit("capture-session-ended", ());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the session is process-wide state.
    #[test]
    fn only_one_capture_runs_and_a_dead_one_is_replaced() {
        let first = claim();
        assert_ne!(first, 0);
        assert_eq!(claim(), 0, "a running capture is not interrupted");
        assert!(SessionCheck(first).is_current());
        assert!(!SessionCheck(0).is_current());

        LAST_SIGN_OF_LIFE_MS.store(now_ms() - STALE_MS - 1, Ordering::SeqCst);
        let second = claim();
        assert_ne!(second, 0, "a dead session does not block the next capture");

        assert!(!release(first), "the dead capture cannot end the new one");
        assert!(
            !SessionCheck(first).is_current(),
            "a replaced capture sees that it is no longer current"
        );
        assert!(is_active());
        assert!(release(second));
        assert!(!is_active());
        assert!(!release(0));
    }
}
