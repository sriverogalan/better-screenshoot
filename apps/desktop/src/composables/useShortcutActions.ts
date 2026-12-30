import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorShortcuts, HotkeyConfig } from "@better-screenshoot/shared-types";
import { resolveEditorShortcuts } from "../lib/editor/shortcuts";
import { findHotkeyConflict } from "../lib/hotkey-rules";
import { useSettingsStore } from "../stores/settings";

export type ShortcutAction = keyof HotkeyConfig | keyof EditorShortcuts;

/**
 * Every shortcut of the app with its name. A global one also fires in the editor, so the
 * two sets share one list when looking for a combination already in use.
 */
export function useShortcutActions() {
  const { t } = useI18n();
  const store = useSettingsStore();

  const labels = computed<Record<ShortcutAction, string>>(() => ({
    capture_area: t("settings.hotkeys.captureArea"),
    capture_repeat: t("settings.hotkeys.captureRepeat"),
    capture_screen: t("settings.hotkeys.captureScreen"),
    capture_window: t("settings.hotkeys.captureWindow"),
    capture_scroll: t("settings.hotkeys.captureScroll"),
    capture_gif: t("settings.hotkeys.captureGif"),
    capture_text: t("settings.hotkeys.captureText"),
    open_history: t("settings.hotkeys.openHistory"),
    tool_select: t("editor.tools.select"),
    tool_arrow: t("editor.tools.arrow"),
    tool_rect: t("editor.tools.rect"),
    tool_step: t("editor.tools.step"),
    tool_text: t("editor.tools.text"),
    tool_highlight: t("editor.tools.highlight"),
    tool_pen: t("editor.tools.pen"),
    tool_blur: t("editor.tools.blur"),
    tool_crop: t("editor.tools.crop"),
    undo: t("editor.undo"),
    redo: t("editor.redo"),
    delete_selected: t("settings.editorShortcuts.deleteSelected"),
    copy: t("editor.copy"),
    save: t("editor.save"),
    save_as: t("editor.saveAs"),
    copy_text: t("editor.selectText"),
    pin: t("editor.pin"),
    delete_capture: t("history.deleteCapture"),
    zoom_in: t("editor.zoomIn"),
    zoom_out: t("editor.zoomOut"),
    zoom_reset: t("editor.zoomFit"),
  }));

  const all = computed<Record<ShortcutAction, string>>(() => ({
    ...store.settings.hotkeys,
    ...resolveEditorShortcuts(store.settings.editor_shortcuts),
  }));

  function conflictOf(action: ShortcutAction, shortcut = all.value[action]) {
    return findHotkeyConflict(all.value, action, shortcut);
  }

  return { labels, conflictOf };
}
