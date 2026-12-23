use tauri::{AppHandle, Manager, State};

use crate::shortcuts::register_hotkeys;
use crate::state::{save_settings, AppState, SystemCaptureMode};
use crate::system_shortcuts::{self, SystemCaptureModeResult, SystemCaptureStatus};
use crate::{app_trace, app_warn};

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_system_capture_status(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemCaptureStatus, String> {
    let app_data_dir = app_data_dir(&app)?;
    let settings = state.settings.lock().map_err(|error| error.to_string())?;
    system_shortcuts::build_status(&app_data_dir, &settings)
}

#[tauri::command]
pub async fn set_system_capture_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: SystemCaptureMode,
) -> Result<SystemCaptureModeResult, String> {
    let app_data_dir = app_data_dir(&app)?;

    let result = {
        let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
        system_shortcuts::apply_mode(&app_data_dir, &mut settings, mode)?
    };

    save_settings(&app, &state)?;
    register_hotkeys(&app)?;
    if let Ok(settings) = state.settings.lock().map(|settings| settings.clone()) {
        super::settings::announce_settings(&app, &settings);
    }

    Ok(result)
}

/// Runs at start, before the app registers its own shortcuts. Returns a message for the user
/// when there is something to tell.
pub fn reconcile_system_capture(
    app: &AppHandle,
    state: &AppState,
) -> Result<Option<String>, String> {
    let app_data_dir = app_data_dir(app)?;
    let (mode, result) = {
        let mut settings = state.settings.lock().map_err(|error| error.to_string())?;
        let status = system_shortcuts::build_status(&app_data_dir, &settings)?;
        if !system_shortcuts::should_repair_at_start(&status) {
            return Ok(None);
        }

        let mode = settings.system_capture_mode;
        match system_shortcuts::apply_mode(&app_data_dir, &mut settings, mode) {
            Ok(result) => (mode, result),
            Err(error) if mode == SystemCaptureMode::ReplaceSystem => {
                app_warn!("macOS shortcuts could not be replaced again: {error}");
                return Ok(status.message_code);
            }
            Err(error) => return Err(error),
        }
    };

    if mode == SystemCaptureMode::ReplaceSystem {
        app_trace!("macOS shortcuts were active again and have been replaced");
        // Nothing to tell: the shortcuts are what the user chose.
        return Ok(result.status.message_code);
    }

    save_settings(app, state)?;
    register_hotkeys(app)?;
    Ok(Some(result.message_code))
}
