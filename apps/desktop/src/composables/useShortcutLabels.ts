import { computed } from "vue";
import { formatHotkey } from "../lib/format-hotkey";
import { resolveEditorShortcuts, type EditorAction } from "../lib/editor/shortcuts";
import { useSettingsStore } from "../stores/settings";

/** The editor shortcuts as the user set them, ready to show next to each control. */
export function useShortcutLabels() {
  const store = useSettingsStore();
  const shortcuts = computed(() => resolveEditorShortcuts(store.settings.editor_shortcuts));

  function shortcutOf(action: EditorAction): string {
    return formatHotkey(shortcuts.value[action]);
  }

  function withShortcut(label: string, action: EditorAction): string {
    const shortcut = shortcutOf(action);
    return shortcut ? `${label} (${shortcut})` : label;
  }

  return { shortcutOf, withShortcut };
}
