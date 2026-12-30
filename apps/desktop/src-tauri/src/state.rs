use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Manager};

use capture_core::CaptureProvider;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SystemCaptureMode {
    #[default]
    Independent,
    ReplaceSystem,
}

/// Where a capture goes once it is taken.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AfterCapture {
    Editor,
    #[default]
    Thumbnail,
    /// Only copied and saved, as the settings say.
    Nothing,
}

/// Who lets the user pick the region of a still capture.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RegionSelector {
    #[default]
    System,
    /// The app's own, which knows where the region was and can repeat it.
    App,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub capture_area: String,
    /// Empty until the user sets one: no menu shows this action, only the shortcut settings.
    #[serde(default)]
    pub capture_repeat: String,
    pub capture_screen: String,
    #[serde(default = "default_window_hotkey")]
    pub capture_window: String,
    #[serde(default = "default_scroll_hotkey")]
    pub capture_scroll: String,
    #[serde(default = "default_gif_hotkey")]
    pub capture_gif: String,
    #[serde(default = "default_text_hotkey")]
    pub capture_text: String,
    pub open_history: String,
}

fn default_window_hotkey() -> String {
    "CommandOrControl+Shift+Option+W".into()
}

fn default_scroll_hotkey() -> String {
    "CommandOrControl+Shift+Option+L".into()
}

fn default_gif_hotkey() -> String {
    "CommandOrControl+Shift+Option+G".into()
}

fn default_text_hotkey() -> String {
    "CommandOrControl+Shift+Option+T".into()
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            capture_area: "CommandOrControl+Shift+X".into(),
            capture_repeat: String::new(),
            capture_screen: "CommandOrControl+Shift+Option+S".into(),
            capture_window: default_window_hotkey(),
            capture_scroll: default_scroll_hotkey(),
            capture_gif: default_gif_hotkey(),
            capture_text: default_text_hotkey(),
            open_history: "CommandOrControl+Shift+H".into(),
        }
    }
}

fn default_locale() -> String {
    "en".into()
}

fn default_appearance() -> String {
    "auto".into()
}

fn normalize_locale(locale: String) -> String {
    match locale.as_str() {
        "en" | "es" | "fr" | "de" | "pt" | "it" => locale,
        _ => "en".into(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSettings {
    pub save_directory: String,
    pub auto_copy: bool,
    pub auto_save: bool,
    pub allow_external_control: bool,
    pub system_capture_mode: SystemCaptureMode,
    pub hotkeys: HotkeyConfig,
    /// Editor shortcuts the user changed, by action. The editor knows the actions and their
    /// defaults; here they are only stored.
    pub editor_shortcuts: BTreeMap<String, String>,
    pub locale: String,
    pub onboarding_completed: bool,
    pub appearance: String,
    /// Seconds to wait before taking a capture, so menus and hover states can be set up.
    pub capture_delay_secs: u32,
    /// Hide desktop icons while capturing. Restarts Finder, so it is opt-in.
    pub hide_desktop_icons: bool,
    /// Look for a new version on GitHub at start and once a day. Never installs by itself.
    pub check_updates_automatically: bool,
    /// Open each capture in the editor, show it as a floating thumbnail, or neither.
    pub after_capture: AfterCapture,
    pub region_selector: RegionSelector,
}

/// Whoever already has captures in the folder of the old name keeps using it.
fn default_library(pictures: &Path) -> PathBuf {
    let old = pictures.join("BetterScreenshoot");
    if old.is_dir() {
        return old;
    }
    pictures.join("Zashot")
}

impl Default for AppSettings {
    fn default() -> Self {
        let save_directory = dirs::picture_dir()
            .map(|pictures| default_library(&pictures))
            .and_then(|p| p.to_str().map(String::from))
            .unwrap_or_else(|| ".".into());

        Self {
            save_directory,
            auto_copy: true,
            auto_save: true,
            allow_external_control: true,
            system_capture_mode: SystemCaptureMode::Independent,
            hotkeys: HotkeyConfig::default(),
            editor_shortcuts: BTreeMap::new(),
            locale: default_locale(),
            onboarding_completed: false,
            appearance: default_appearance(),
            capture_delay_secs: 0,
            hide_desktop_icons: false,
            check_updates_automatically: true,
            after_capture: AfterCapture::default(),
            region_selector: RegionSelector::default(),
        }
    }
}

impl<'de> Deserialize<'de> for AppSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct AppSettingsRaw {
            save_directory: String,
            #[serde(default = "default_true")]
            auto_copy: bool,
            #[serde(default = "default_true")]
            auto_save: bool,
            #[serde(default = "default_true")]
            allow_external_control: bool,
            #[serde(default)]
            system_capture_mode: Option<SystemCaptureMode>,
            #[serde(default)]
            replace_system_screenshots: bool,
            #[serde(default)]
            hotkeys: HotkeyConfig,
            #[serde(default)]
            editor_shortcuts: BTreeMap<String, String>,
            #[serde(default = "default_locale")]
            locale: String,
            #[serde(default)]
            onboarding_completed: bool,
            #[serde(default = "default_appearance")]
            appearance: String,
            #[serde(default)]
            capture_delay_secs: u32,
            #[serde(default)]
            hide_desktop_icons: bool,
            #[serde(default = "default_true")]
            check_updates_automatically: bool,
            #[serde(default)]
            after_capture: AfterCapture,
            #[serde(default)]
            region_selector: RegionSelector,
        }

        fn default_true() -> bool {
            true
        }

        let raw = AppSettingsRaw::deserialize(deserializer)?;
        let system_capture_mode =
            raw.system_capture_mode
                .unwrap_or(if raw.replace_system_screenshots {
                    SystemCaptureMode::ReplaceSystem
                } else {
                    SystemCaptureMode::Independent
                });

        Ok(Self {
            save_directory: raw.save_directory,
            auto_copy: raw.auto_copy,
            auto_save: raw.auto_save,
            allow_external_control: raw.allow_external_control,
            system_capture_mode,
            hotkeys: raw.hotkeys,
            editor_shortcuts: raw.editor_shortcuts,
            locale: normalize_locale(raw.locale),
            onboarding_completed: raw.onboarding_completed,
            appearance: raw.appearance,
            capture_delay_secs: raw.capture_delay_secs.min(crate::countdown::MAX_DELAY_SECS),
            hide_desktop_icons: raw.hide_desktop_icons,
            check_updates_automatically: raw.check_updates_automatically,
            after_capture: raw.after_capture,
            region_selector: raw.region_selector,
        })
    }
}

pub struct AppState {
    pub provider: Box<dyn CaptureProvider>,
    pub settings: Mutex<AppSettings>,
    /// What the editor should open, for when it was not ready to receive the event.
    pub pending_capture: Mutex<Option<crate::commands::capture::SavedCapture>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            provider: capture_core::create_provider(),
            settings: Mutex::new(AppSettings::default()),
            pending_capture: Mutex::new(None),
        }
    }
}

pub fn settings_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("settings.json"))
}

pub fn load_settings(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let path = settings_path(app)?;
    if path.exists() {
        let data = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let settings: AppSettings = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        *state.settings.lock().map_err(|e| e.to_string())? = settings;
    }
    Ok(())
}

pub fn save_settings(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let path = settings_path(app)?;
    let settings = state.settings.lock().map_err(|e| e.to_string())?;
    let data = serde_json::to_string_pretty(&*settings).map_err(|e| e.to_string())?;
    std::fs::write(path, data).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_from_before_the_rename_stays_where_it_is() {
        let pictures = std::env::temp_dir().join(format!("zashot-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&pictures).unwrap();
        assert_eq!(default_library(&pictures), pictures.join("Zashot"));

        let old = pictures.join("BetterScreenshoot");
        std::fs::create_dir(&old).unwrap();
        assert_eq!(default_library(&pictures), old);
        std::fs::remove_dir_all(&pictures).unwrap();
    }

    // --- 8.3: onboarding_completed deserializes to false when absent ---

    #[test]
    fn appearance_defaults_to_auto_when_key_absent() {
        let json = r#"{
            "save_directory": "/tmp",
            "auto_copy": true,
            "auto_save": true,
            "allow_external_control": true,
            "hotkeys": {
                "capture_area": "CommandOrControl+Shift+X",
                "capture_screen": "CommandOrControl+Shift+Option+S",
                "capture_window": "CommandOrControl+Shift+Option+W",
                "open_history": "CommandOrControl+Shift+H"
            },
            "tier": "community"
        }"#;

        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.appearance, "auto");
    }

    #[test]
    fn appearance_reads_persisted_value() {
        let json = r#"{
            "save_directory": "/tmp",
            "auto_copy": true,
            "auto_save": true,
            "allow_external_control": true,
            "appearance": "dark",
            "hotkeys": {
                "capture_area": "CommandOrControl+Shift+X",
                "capture_screen": "CommandOrControl+Shift+Option+S",
                "capture_window": "CommandOrControl+Shift+Option+W",
                "open_history": "CommandOrControl+Shift+H"
            },
            "tier": "community"
        }"#;

        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.appearance, "dark");
    }

    #[test]
    fn onboarding_completed_defaults_to_false_when_key_absent() {
        let json = r#"{
            "save_directory": "/tmp",
            "auto_copy": true,
            "auto_save": true,
            "allow_external_control": true,
            "hotkeys": {
                "capture_area": "CommandOrControl+Shift+X",
                "capture_screen": "CommandOrControl+Shift+Option+S",
                "capture_window": "CommandOrControl+Shift+Option+W",
                "open_history": "CommandOrControl+Shift+H"
            },
            "tier": "community"
        }"#;

        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert!(!settings.onboarding_completed);
    }

    #[test]
    fn update_checks_stay_on_for_settings_saved_before_the_option() {
        let json = r#"{ "save_directory": "/tmp" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert!(settings.check_updates_automatically);

        let json = r#"{ "save_directory": "/tmp", "check_updates_automatically": false }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert!(!settings.check_updates_automatically);
    }

    #[test]
    fn editor_shortcuts_survive_a_save_and_are_empty_in_older_settings() {
        let json = r#"{ "save_directory": "/tmp" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert!(settings.editor_shortcuts.is_empty());

        let json = r#"{ "save_directory": "/tmp", "editor_shortcuts": { "tool_pen": "D", "pin": "" } }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        let saved = serde_json::to_string(&settings).expect("write settings");
        let settings: AppSettings = serde_json::from_str(&saved).expect("parse settings");
        assert_eq!(settings.editor_shortcuts["tool_pen"], "D");
        assert_eq!(settings.editor_shortcuts["pin"], "");
    }

    #[test]
    fn captures_show_the_thumbnail_unless_the_user_chose_the_editor() {
        let json = r#"{ "save_directory": "/tmp" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.after_capture, AfterCapture::Thumbnail);
        assert_eq!(
            AppSettings::default().after_capture,
            AfterCapture::Thumbnail
        );

        let json = r#"{ "save_directory": "/tmp", "after_capture": "editor" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.after_capture, AfterCapture::Editor);

        let json = r#"{ "save_directory": "/tmp", "after_capture": "nothing" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.after_capture, AfterCapture::Nothing);
    }

    #[test]
    fn older_settings_keep_the_macos_selector_and_no_shortcut_to_repeat() {
        let json = r#"{
            "save_directory": "/tmp",
            "hotkeys": {
                "capture_area": "F5",
                "capture_screen": "",
                "open_history": ""
            }
        }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.region_selector, RegionSelector::System);
        assert_eq!(settings.hotkeys.capture_repeat, "");
        assert_eq!(HotkeyConfig::default().capture_repeat, "");

        let json = r#"{
            "save_directory": "/tmp",
            "hotkeys": {
                "capture_area": "F5",
                "capture_repeat": "F6",
                "capture_screen": "",
                "open_history": ""
            }
        }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(settings.hotkeys.capture_repeat, "F6", "a shortcut the user set stays");

        let json = r#"{ "save_directory": "/tmp", "region_selector": "app" }"#;
        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        let saved = serde_json::to_string(&settings).expect("write settings");
        let settings: AppSettings = serde_json::from_str(&saved).expect("parse settings");
        assert_eq!(settings.region_selector, RegionSelector::App);
    }

    #[test]
    fn onboarding_completed_reads_true_when_set() {
        let json = r#"{
            "save_directory": "/tmp",
            "auto_copy": true,
            "auto_save": true,
            "allow_external_control": true,
            "onboarding_completed": true,
            "hotkeys": {
                "capture_area": "CommandOrControl+Shift+X",
                "capture_screen": "CommandOrControl+Shift+Option+S",
                "capture_window": "CommandOrControl+Shift+Option+W",
                "open_history": "CommandOrControl+Shift+H"
            },
            "tier": "community"
        }"#;

        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert!(settings.onboarding_completed);
    }

    #[test]
    fn migrates_legacy_replace_system_screenshots_flag() {
        let json = r#"{
            "save_directory": "/tmp",
            "auto_copy": true,
            "auto_save": true,
            "allow_external_control": true,
            "replace_system_screenshots": true,
            "hotkeys": {
                "capture_area": "CommandOrControl+Shift+X",
                "capture_screen": "CommandOrControl+Shift+Option+S",
                "capture_window": "CommandOrControl+Shift+Option+W",
                "open_history": "CommandOrControl+Shift+H"
            },
            "tier": "community"
        }"#;

        let settings: AppSettings = serde_json::from_str(json).expect("parse settings");
        assert_eq!(
            settings.system_capture_mode,
            SystemCaptureMode::ReplaceSystem
        );
    }
}
