use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::shortcuts::{handle_hotkey_action, show_main_window};
use crate::state::AppState;

pub fn handle_deep_link(app: &AppHandle, urls: Vec<String>) {
    let (allow_external, locale) = {
        let state = app.state::<AppState>();
        state
            .settings
            .lock()
            .map(|s| (s.allow_external_control, s.locale.clone()))
            .unwrap_or((true, "en".to_string()))
    };

    if !allow_external {
        notify_external_blocked(app, &locale);
        return;
    }

    for url in urls {
        if let Some(action) = parse_action(&url) {
            dispatch_action(app, &action);
        }
    }
}

fn parse_action(url: &str) -> Option<String> {
    let parsed = url.strip_prefix("betterscreenshoot://")?;
    Some(parsed.trim_matches('/').to_string())
}

fn dispatch_action(app: &AppHandle, action: &str) {
    match action {
        "capture-area" | "capture-screen" | "capture-window" | "capture-scroll"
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
