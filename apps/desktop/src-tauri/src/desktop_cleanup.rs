//! Repairs desktops that version 0.9.0 could leave without icons.
//!
//! That version hid the icons by changing a Finder preference and restarting Finder
//! around every capture. Captures now leave the icons out while composing the image, so
//! the only thing left to do is undo a change an earlier crash may have left behind.

use std::path::PathBuf;
use std::process::Command;

use tauri::{AppHandle, Manager};

const FINDER_DOMAIN: &str = "com.apple.finder";
const CREATE_DESKTOP_KEY: &str = "CreateDesktop";
/// Left behind while icons are hidden, so a crash can be repaired on the next launch.
const MARKER_FILE: &str = "desktop-icons-hidden.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviousDesktopState {
    /// The key existed and was false.
    Hidden,
    /// The key existed and was true.
    Shown,
    /// The key did not exist at all; macOS treats that as shown.
    Unset,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct MarkerFile {
    previous: PreviousDesktopState,
}

impl serde::Serialize for PreviousDesktopState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            PreviousDesktopState::Hidden => "hidden",
            PreviousDesktopState::Shown => "shown",
            PreviousDesktopState::Unset => "unset",
        })
    }
}

impl<'de> serde::Deserialize<'de> for PreviousDesktopState {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "hidden" => PreviousDesktopState::Hidden,
            "shown" => PreviousDesktopState::Shown,
            _ => PreviousDesktopState::Unset,
        })
    }
}

fn marker_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(MARKER_FILE))
}

#[cfg(target_os = "macos")]
fn write_create_desktop(value: bool) -> Result<(), String> {
    let status = Command::new("defaults")
        .args([
            "write",
            FINDER_DOMAIN,
            CREATE_DESKTOP_KEY,
            "-bool",
            if value { "true" } else { "false" },
        ])
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err("could not write the Finder preference".into());
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn write_create_desktop(_value: bool) -> Result<(), String> {
    Err("hiding desktop icons is only available on macOS".into())
}

#[cfg(target_os = "macos")]
fn delete_create_desktop() -> Result<(), String> {
    // Restores the "never configured" state for users who had not touched it.
    let _ = Command::new("defaults")
        .args(["delete", FINDER_DOMAIN, CREATE_DESKTOP_KEY])
        .status();
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn delete_create_desktop() -> Result<(), String> {
    Ok(())
}

/// Restarts Finder so it picks up the preference it only reads at launch.
#[cfg(target_os = "macos")]
fn restart_finder() -> Result<(), String> {
    let status = Command::new("killall")
        .args(["Finder"])
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err("could not restart Finder".into());
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn restart_finder() -> Result<(), String> {
    Err("hiding desktop icons is only available on macOS".into())
}

/// Puts the user's desktop back exactly as it was.
pub fn restore_desktop_icons(app: &AppHandle, previous: PreviousDesktopState) -> Result<(), String> {
    let result = match previous {
        PreviousDesktopState::Unset => delete_create_desktop(),
        PreviousDesktopState::Shown => write_create_desktop(true),
        PreviousDesktopState::Hidden => write_create_desktop(false),
    };

    if result.is_ok() {
        restart_finder()?;
    }

    let _ = std::fs::remove_file(marker_path(app)?);
    result
}

/// Repairs a desktop left hidden by a crash during an earlier capture.
///
/// Called at startup; does nothing when there is no marker. The restore is always
/// attempted: even when the icons were already hidden by the user, putting the recorded
/// state back is a no-op and it clears the marker so the next launch stays quiet.
pub fn restore_if_left_hidden(app: &AppHandle) {
    let Ok(path) = marker_path(app) else {
        return;
    };
    let Ok(encoded) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(marker) = serde_json::from_str::<MarkerFile>(&encoded) else {
        // An unreadable marker is worse than useless: drop it rather than loop forever.
        let _ = std::fs::remove_file(&path);
        return;
    };

    let _ = restore_desktop_icons(app, marker.previous);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_state_round_trips_through_the_marker() {
        for state in [
            PreviousDesktopState::Hidden,
            PreviousDesktopState::Shown,
            PreviousDesktopState::Unset,
        ] {
            let marker = MarkerFile { previous: state };
            let encoded = serde_json::to_string(&marker).unwrap();
            let decoded: MarkerFile = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded.previous, state);
        }
    }

    #[test]
    fn an_unknown_marker_value_is_treated_as_unset() {
        // A future version writing something new must not leave icons hidden.
        let decoded: MarkerFile =
            serde_json::from_str(r#"{"previous":"something-new"}"#).unwrap();
        assert_eq!(decoded.previous, PreviousDesktopState::Unset);
    }
}
