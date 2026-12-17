//! The macOS screenshot selector: the same crosshair and window highlight as ⇧⌘4.

#[cfg(target_os = "macos")]
use std::{
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

#[cfg(target_os = "macos")]
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Area,
    Window,
}

#[cfg(target_os = "macos")]
static SELECTOR_PID: AtomicU32 = AtomicU32::new(0);

/// Closes the selector if it is open, so the library or another capture can take over.
pub fn cancel_interactive_capture() {
    #[cfg(target_os = "macos")]
    {
        let pid = SELECTOR_PID.swap(0, Ordering::SeqCst);
        if pid != 0 {
            let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
        }
    }
}

/// Lets the user pick an area or a window. `None` means they cancelled.
#[cfg(target_os = "macos")]
pub async fn capture_interactive(
    app: &AppHandle,
    selection: Selection,
) -> Result<Option<Vec<u8>>, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("system-captures");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join(format!("selection-{}.png", uuid::Uuid::new_v4()));

    tauri::async_runtime::spawn_blocking(move || {
        let mut command = Command::new("/usr/sbin/screencapture");
        match selection {
            Selection::Area => command.args(["-i", "-x"]),
            // Window mode from the start, and the window alone, without its shadow.
            Selection::Window => command.args(["-i", "-W", "-o", "-x"]),
        };
        let mut child = command
            .args(["-t", "png"])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("could not start the system selector: {error}"))?;
        let pid = child.id();
        SELECTOR_PID.store(pid, Ordering::SeqCst);

        // The user can take as long as they want to choose.
        let status = loop {
            crate::capture_session::keep_alive();
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(error) => break Err(error.to_string()),
            }
        };
        let _ = SELECTOR_PID.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
        status?;

        // Cancelling leaves no file behind, whatever the exit code says.
        let bytes = std::fs::read(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        Ok((!bytes.is_empty()).then_some(bytes))
    })
    .await
    .map_err(|error| error.to_string())?
}
