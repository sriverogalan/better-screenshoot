use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::errors::app_error;
use crate::state::AppState;

/// Its own file: the frontend saves the whole settings object it loaded earlier, which would
/// overwrite a value written here in the meantime.
const GRANT_RECORD_FILE: &str = "screen-recording-grant.json";

/// The system prompt appears at most once per run, or once more after a repair.
static ACCESS_REQUESTED: AtomicBool = AtomicBool::new(false);

/// The last answer and what it was based on, to log only the changes.
static LAST_ACCESS: Mutex<Option<(bool, TitleCheck, CaptureAccess)>> = Mutex::new(None);

/// Whether this process may see the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureAccess {
    Granted,
    /// An earlier version had it. macOS ties the grant to the app's signature, so an update
    /// can leave the switch on in System Settings without it applying to this build.
    Stale,
    Missing,
    /// macOS says no and there is no window to check that against, or it says yes and the
    /// windows say no. Restarting the app settles both.
    Unknown,
}

/// What other apps' windows reveal about the permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TitleCheck {
    Readable,
    Hidden,
    NoWindows,
}

/// The last version that had access. `None` after a repair: the old grant is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct GrantRecord {
    granted_version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CaptureStatus {
    pub displays_found: usize,
    pub screen_capture_granted: bool,
    #[serde(rename = "messageCode")]
    pub message_code: String,
    #[serde(rename = "messageParams", skip_serializing_if = "Option::is_none")]
    pub message_params: Option<serde_json::Value>,
    pub dev_binary_path: Option<String>,
}

#[cfg(target_os = "macos")]
mod macos_screen_capture {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub fn CGPreflightScreenCaptureAccess() -> bool;
        pub fn CGRequestScreenCaptureAccess() -> bool;
    }
}

#[cfg(target_os = "macos")]
fn macos_screen_capture_granted() -> bool {
    unsafe { macos_screen_capture::CGPreflightScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
fn macos_screen_capture_granted() -> bool {
    true
}

#[cfg(target_os = "macos")]
fn macos_request_screen_capture() -> bool {
    unsafe { macos_screen_capture::CGRequestScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
fn macos_request_screen_capture() -> bool {
    true
}

/// The program macOS has to allow when running from `pnpm dev`. A published build has no
/// use for it, and showing it there only confuses.
fn dev_binary_hint() -> Option<String> {
    dev_binary_hint_for(cfg!(debug_assertions))
}

fn dev_binary_hint_for(debug_build: bool) -> Option<String> {
    if !debug_build {
        return None;
    }
    std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
}

/// `preflight` is what macOS answers for this process, and it is wrong in both directions
/// until the app restarts: still `false` after the user grants access, and still `true`
/// after they take it away. In that second case captures come out plain grey.
///
/// `blank` says whether other windows come out as a flat colour. It is only asked when the
/// titles contradict a yes, because some apps never give their windows a title.
fn decide_access(
    preflight: bool,
    titles: TitleCheck,
    blank: impl FnOnce() -> bool,
    had_access_before: bool,
) -> CaptureAccess {
    match (preflight, titles) {
        (_, TitleCheck::Readable) | (true, TitleCheck::NoWindows) => CaptureAccess::Granted,
        (true, TitleCheck::Hidden) if !blank() => CaptureAccess::Granted,
        // Taken away while the app runs. Only a restart makes macOS answer properly, and
        // the notice for this case offers one.
        (true, TitleCheck::Hidden) => CaptureAccess::Unknown,
        (false, TitleCheck::NoWindows) => CaptureAccess::Unknown,
        _ if had_access_before => CaptureAccess::Stale,
        _ => CaptureAccess::Missing,
    }
}

/// Whether a different version of the app had access. Versions up to 0.9.1 left no record,
/// so there a finished setup stands in for it.
fn had_access_before(record: Option<&GrantRecord>, version: &str, setup_finished: bool) -> bool {
    match record {
        Some(record) => record
            .granted_version
            .as_deref()
            .is_some_and(|granted| granted != version),
        None => setup_finished,
    }
}

fn read_grant_record(path: &Path) -> Option<GrantRecord> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_grant_record(path: &Path, granted_version: Option<&str>) {
    let record = GrantRecord {
        granted_version: granted_version.map(String::from),
    };
    if read_grant_record(path).as_ref() == Some(&record) {
        return;
    }
    // Losing the record only means a less precise message, so it must not stop a capture.
    if let Ok(contents) = serde_json::to_string_pretty(&record) {
        let _ = std::fs::write(path, contents);
    }
}

fn grant_record_path(app: &AppHandle) -> Option<PathBuf> {
    let settings = crate::state::settings_path(app).ok()?;
    Some(settings.with_file_name(GRANT_RECORD_FILE))
}

#[cfg(target_os = "macos")]
fn check_titles() -> TitleCheck {
    let evidence = capture_core::window_title_evidence();
    match (evidence.windows, evidence.titled) {
        (0, _) => TitleCheck::NoWindows,
        (_, 0) => TitleCheck::Hidden,
        _ => TitleCheck::Readable,
    }
}

#[cfg(target_os = "macos")]
fn windows_look_blank() -> bool {
    capture_core::windows_look_blank().unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
fn windows_look_blank() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
fn check_titles() -> TitleCheck {
    TitleCheck::NoWindows
}

/// With the first capture, macOS asks whether the app may keep capturing without its own
/// window picker. That notice came up in the middle of a recording, so a capture of one
/// point, thrown away, brings it up as soon as there is access. macOS repeats it monthly.
fn settle_system_notice(app: &AppHandle) {
    let provider = &app.state::<AppState>().provider;
    let display = provider
        .list_displays()
        .ok()
        .and_then(|displays| displays.into_iter().find(|display| display.is_primary));
    if let Some(display) = display {
        let point = capture_core::types::Region {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let taken = provider.capture_region_rgba(display.id, point).is_ok();
        crate::app_trace!("first capture with this version: {taken}");
    }
}

/// Reads the current access and remembers a grant, so that a later version can tell a lost
/// one from one that was never given.
fn current_access(app: &AppHandle) -> CaptureAccess {
    let version = app.package_info().version.to_string();
    let path = grant_record_path(app);
    let record = path.as_deref().and_then(read_grant_record);
    let setup_finished = app
        .state::<AppState>()
        .settings
        .lock()
        .map(|settings| settings.onboarding_completed)
        .unwrap_or(false);

    let (preflight, titles) = (macos_screen_capture_granted(), check_titles());
    let access = decide_access(
        preflight,
        titles,
        windows_look_blank,
        had_access_before(record.as_ref(), &version, setup_finished),
    );
    let last = LAST_ACCESS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .replace((preflight, titles, access));
    if last != Some((preflight, titles, access)) {
        crate::app_trace!("access: {access:?}, macOS says {preflight}, window titles {titles:?}");
    }
    // With `preflight` still at no the app is about to restart to pick up the grant, and
    // that would take the notice with it. The next start comes back here.
    if access == CaptureAccess::Granted && preflight {
        let known = record.is_some_and(|record| record.granted_version.as_ref() == Some(&version));
        if let (false, Some(path)) = (known, path) {
            settle_system_notice(app);
            write_grant_record(&path, Some(&version));
        }
    }
    access
}

/// Whether a capture may start. Without permission macOS does not fail: it returns the
/// wallpaper or a flat image, so anything short of a confirmed grant is a no.
pub fn capture_allowed(app: &AppHandle) -> bool {
    current_access(app) == CaptureAccess::Granted
}

fn permission_message_code(
    displays_found: usize,
    access: CaptureAccess,
) -> (&'static str, Option<serde_json::Value>) {
    match access {
        CaptureAccess::Stale => ("macosPermissionStale", None),
        CaptureAccess::Missing => ("macosPermissionRequired", None),
        CaptureAccess::Unknown => ("macosPermissionUnknown", None),
        CaptureAccess::Granted if displays_found > 0 => (
            "displaysDetected",
            Some(serde_json::json!({ "count": displays_found })),
        ),
        CaptureAccess::Granted if cfg!(target_os = "macos") => {
            ("macosPermissionGrantedNoDisplays", None)
        }
        CaptureAccess::Granted => ("noDisplaysDetected", None),
    }
}

/// Listing displays never needs the permission, so finding some says nothing about it.
fn compute_capture_status(displays_found: usize, access: CaptureAccess) -> CaptureStatus {
    let (message_code, message_params) = permission_message_code(displays_found, access);
    CaptureStatus {
        displays_found,
        screen_capture_granted: displays_found > 0 && access == CaptureAccess::Granted,
        message_code: message_code.into(),
        message_params,
        dev_binary_path: dev_binary_hint(),
    }
}

#[tauri::command]
pub async fn get_capture_status(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CaptureStatus, String> {
    let displays = state.provider.list_displays().unwrap_or_default();
    Ok(compute_capture_status(displays.len(), current_access(&app)))
}

/// Asks macOS for access. Returns whether the app has it now, not whether a prompt appeared.
#[tauri::command]
pub fn request_screen_capture_permission(app: AppHandle) -> bool {
    if capture_allowed(&app) {
        return true;
    }
    if ACCESS_REQUESTED.swap(true, Ordering::SeqCst) {
        return false;
    }
    macos_request_screen_capture()
}

/// Forgets this app's own entry, so that the next request starts from zero.
#[tauri::command]
pub fn reset_screen_capture_permission(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("tccutil")
            .args(["reset", "ScreenCapture", &app.config().identifier])
            .status()
            .map_err(|_| app_error("repairScreenRecordingPermissionFailed"))?;
        if !status.success() {
            return Err(app_error("repairScreenRecordingPermissionFailed"));
        }
    }

    if let Some(path) = grant_record_path(&app) {
        write_grant_record(&path, None);
    }
    ACCESS_REQUESTED.store(false, Ordering::SeqCst);
    Ok(())
}

#[cfg(target_os = "macos")]
const SYSTEM_SCREENSHOT_SHORTCUTS_URL: &str =
    "x-apple.systempreferences:com.apple.Keyboard-Settings.extension?Screenshots";

#[cfg(target_os = "macos")]
const SCREEN_RECORDING_PRIVACY_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

#[tauri::command]
pub fn open_screen_recording_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(SCREEN_RECORDING_PRIVACY_URL)
            .spawn()
            .map_err(|_| app_error("openSystemSettingsFailed"))?;
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(app_error("macosOnly"))
    }
}

#[tauri::command]
pub fn open_system_screenshot_shortcuts_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(SYSTEM_SCREENSHOT_SHORTCUTS_URL)
            .spawn()
            .map_err(|_| app_error("openSystemSettingsFailed"))?;
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(app_error("macosShortcutsOnly"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_development_build_names_its_binary() {
        assert_eq!(dev_binary_hint_for(false), None);
        assert!(dev_binary_hint_for(true).is_some());
    }

    fn granted_by(version: &str) -> GrantRecord {
        GrantRecord {
            granted_version: Some(version.into()),
        }
    }

    /// Access without permission, as the first launch of `version` would see it.
    fn denied(record: Option<GrantRecord>, version: &str, setup_finished: bool) -> CaptureAccess {
        let before = had_access_before(record.as_ref(), version, setup_finished);
        decide_access(false, TitleCheck::Hidden, || true, before)
    }

    #[test]
    fn granted_when_macos_says_so_even_if_no_window_has_a_title() {
        for titles in [
            TitleCheck::Readable,
            TitleCheck::Hidden,
            TitleCheck::NoWindows,
        ] {
            assert_eq!(decide_access(true, titles, || false, true), CaptureAccess::Granted);
        }
    }

    /// macOS keeps answering yes to a running app after the user takes the access away, and
    /// hands out plain grey.
    #[test]
    fn not_granted_when_access_was_taken_away_while_running() {
        for before in [true, false] {
            assert_eq!(
                decide_access(true, TitleCheck::Hidden, || true, before),
                CaptureAccess::Unknown
            );
        }
    }

    #[test]
    fn granted_when_titles_are_readable_before_the_app_restarts() {
        for before in [true, false] {
            assert_eq!(
                decide_access(false, TitleCheck::Readable, || true, before),
                CaptureAccess::Granted
            );
        }
    }

    #[test]
    fn missing_on_a_fresh_install() {
        assert_eq!(denied(None, "0.9.2", false), CaptureAccess::Missing);
    }

    #[test]
    fn stale_after_any_version_change() {
        assert_eq!(
            denied(Some(granted_by("0.9.2")), "0.9.3", true),
            CaptureAccess::Stale
        );
        assert_eq!(
            denied(Some(granted_by("0.9.3")), "0.9.2", true),
            CaptureAccess::Stale
        );
    }

    #[test]
    fn stale_when_updating_from_a_version_that_kept_no_record() {
        assert_eq!(denied(None, "0.9.2", true), CaptureAccess::Stale);
    }

    #[test]
    fn missing_when_the_user_turned_it_off_in_the_same_version() {
        assert_eq!(
            denied(Some(granted_by("0.9.2")), "0.9.2", true),
            CaptureAccess::Missing
        );
    }

    #[test]
    fn missing_not_stale_once_the_old_grant_was_reset() {
        let reset = GrantRecord {
            granted_version: None,
        };
        assert_eq!(denied(Some(reset), "0.9.2", true), CaptureAccess::Missing);
    }

    #[test]
    fn unknown_when_there_is_nothing_to_check_against() {
        for before in [true, false] {
            assert_eq!(
                decide_access(false, TitleCheck::NoWindows, || true, before),
                CaptureAccess::Unknown
            );
        }
    }

    #[test]
    fn displays_alone_never_count_as_permission() {
        for (access, code) in [
            (CaptureAccess::Stale, "macosPermissionStale"),
            (CaptureAccess::Missing, "macosPermissionRequired"),
            (CaptureAccess::Unknown, "macosPermissionUnknown"),
        ] {
            for displays in [0, 2] {
                let status = compute_capture_status(displays, access);
                assert!(!status.screen_capture_granted);
                assert_eq!(status.message_code, code);
                assert_eq!(status.displays_found, displays);
            }
        }
    }

    #[test]
    fn granted_status_reports_the_displays() {
        let status = compute_capture_status(3, CaptureAccess::Granted);
        assert!(status.screen_capture_granted);
        assert_eq!(status.message_code, "displaysDetected");
        assert_eq!(status.message_params.unwrap()["count"], 3);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn granted_without_displays_cannot_capture_yet() {
        let status = compute_capture_status(0, CaptureAccess::Granted);
        assert!(!status.screen_capture_granted);
        assert_eq!(status.message_code, "macosPermissionGrantedNoDisplays");
    }

    #[test]
    fn grant_record_survives_a_restart_and_a_reset_clears_it() {
        let dir = std::env::temp_dir().join(format!("bs-grant-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(GRANT_RECORD_FILE);

        assert_eq!(read_grant_record(&path), None);
        write_grant_record(&path, Some("0.9.2"));
        assert_eq!(read_grant_record(&path), Some(granted_by("0.9.2")));
        write_grant_record(&path, None);
        assert_eq!(
            read_grant_record(&path),
            Some(GrantRecord {
                granted_version: None
            })
        );
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(read_grant_record(&path), None);

        std::fs::remove_dir_all(dir).unwrap();
    }
}
