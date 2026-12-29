//! `betterscreenshoot://` links, from Raycast, the CLI and other apps.

use tauri::AppHandle;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_notification::NotificationExt;

use crate::shortcuts::{handle_hotkey_action, setting, show_main_window};

/// Runs the links that reach the app while it is running.
pub fn handle_deep_link(app: &AppHandle, urls: Vec<String>) {
    if !external_control_allowed(app) {
        return;
    }
    for url in urls {
        if let Some(action) = parse_action(&url) {
            dispatch_action(app, action);
        }
    }
}

/// The action of the link that opened the app, if it may run.
///
/// macOS hands that link over before `setup`, when nothing listens yet, and never sends it
/// again. The plugin keeps it.
pub fn launch_action(app: &AppHandle) -> Option<String> {
    let urls = app.deep_link().get_current().ok().flatten()?;
    let setup_finished = setting(app, |settings| settings.onboarding_completed);
    let action = action_at_start(urls.iter().map(|url| url.as_str()), setup_finished)?;
    external_control_allowed(app).then_some(action)
}

/// One action at most: two captures cannot run at once. Before the setup is finished the
/// user needs the setup, not a capture without permission.
fn action_at_start<'a>(
    urls: impl IntoIterator<Item = &'a str>,
    setup_finished: bool,
) -> Option<String> {
    urls.into_iter()
        .filter_map(parse_action)
        .find(|action| is_capture(action) || matches!(*action, "open-history" | "open-settings"))
        .filter(|_| setup_finished)
        .map(str::to_string)
}

/// Captures leave the library closed; the other actions open it.
pub fn is_capture(action: &str) -> bool {
    action.starts_with("capture-")
}

/// Tells the user how to turn it on when it is off.
fn external_control_allowed(app: &AppHandle) -> bool {
    let (allowed, locale) = setting(app, |settings| {
        (settings.allow_external_control, settings.locale.clone())
    });
    if !allowed {
        notify_external_blocked(app, &locale);
    }
    allowed
}

fn parse_action(url: &str) -> Option<&str> {
    Some(url.strip_prefix("betterscreenshoot://")?.trim_matches('/'))
}

pub fn dispatch_action(app: &AppHandle, action: &str) {
    match action {
        "capture-area" | "capture-screen" | "capture-window" | "capture-scroll"
        | "capture-repeat"
        | "capture-text"
        | "open-history" => {
            handle_hotkey_action(app, action);
        }
        "capture-gif" => {
            handle_hotkey_action(app, "capture-gif");
        }
        "open-settings" => show_main_window(app, "/settings"),
        _ => {}
    }
}

fn notify_external_blocked(app: &AppHandle, locale: &str) {
    let body = match locale {
        "es" => "Activa Permitir control externo en Ajustes.",
        "fr" => "Activez Autoriser le contrôle externe dans Réglages.",
        "de" => "Aktivieren Sie Externe Steuerung in den Einstellungen.",
        "pt" => "Ative Permitir controle externo em Ajustes.",
        "it" => "Attiva Consenti controllo esterno in Impostazioni.",
        _ => "Turn on Allow external control in Settings.",
    };
    let _ = app
        .notification()
        .builder()
        .title("Better Screenshoot")
        .body(body)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_that_opened_the_app_runs_once_the_setup_is_finished() {
        let link = ["betterscreenshoot://capture-area"];
        assert_eq!(action_at_start(link, true).as_deref(), Some("capture-area"));
        assert_eq!(action_at_start(link, false), None);
        assert_eq!(action_at_start([], true), None);
    }

    #[test]
    fn only_one_known_action_runs_at_start() {
        let links = [
            "https://example.com",
            "betterscreenshoot://noop",
            "betterscreenshoot://open-settings/",
            "betterscreenshoot://capture-gif",
        ];
        assert_eq!(action_at_start(links, true).as_deref(), Some("open-settings"));
        assert_eq!(action_at_start(["betterscreenshoot://noop"], true), None);
    }

    #[test]
    fn only_captures_leave_the_library_closed() {
        assert!(is_capture("capture-scroll"));
        assert!(!is_capture("open-history"));
        assert!(!is_capture("open-settings"));
    }
}
