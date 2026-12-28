<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { DEFAULT_EDITOR_SHORTCUTS } from "@better-screenshoot/shared-types";
import { useSettingsStore } from "../../stores/settings";
import { useShortcutActions } from "../../composables/useShortcutActions";
import {
  isReservedShortcut,
  resolveEditorShortcuts,
  type EditorAction,
} from "../../lib/editor/shortcuts";
import { normalizeHotkey } from "../../lib/hotkey-rules";
import SettingsGroup from "../ui/SettingsGroup.vue";
import SettingsRow from "../ui/SettingsRow.vue";
import AppButton from "../ui/AppButton.vue";
import AppHotkeyRecorder from "../ui/AppHotkeyRecorder.vue";

const { t } = useI18n();
const settingsStore = useSettingsStore();
const { labels, conflictOf } = useShortcutActions();

const shortcuts = computed(() => resolveEditorShortcuts(settingsStore.settings.editor_shortcuts));

const groups = computed<Array<{ label: string; actions: EditorAction[] }>>(() => [
  {
    label: t("settings.editorShortcuts.tools"),
    actions: [
      "tool_select",
      "tool_arrow",
      "tool_rect",
      "tool_step",
      "tool_text",
      "tool_highlight",
      "tool_pen",
      "tool_blur",
      "tool_crop",
    ],
  },
  { label: t("settings.editorShortcuts.editing"), actions: ["undo", "redo", "delete_selected"] },
  {
    label: t("settings.editorShortcuts.capture"),
    actions: ["copy", "save", "save_as", "copy_text", "pin", "delete_capture"],
  },
  { label: t("settings.editorShortcuts.zoom"), actions: ["zoom_in", "zoom_out", "zoom_reset"] },
]);

/** Why the combination the user just tried was not saved. */
const refused = ref<{ action: EditorAction; reason: string } | null>(null);

function alreadyUsed(other: NonNullable<ReturnType<typeof conflictOf>>) {
  return t("settings.hotkeys.alreadyUsed", { action: labels.value[other] });
}

function problemOf(action: EditorAction): string | null {
  if (refused.value?.action === action) return refused.value.reason;
  // A global shortcut changed elsewhere can take the keys of one saved here.
  const other = conflictOf(action);
  return other ? alreadyUsed(other) : null;
}

async function update(action: EditorAction, shortcut: string) {
  const other = conflictOf(action, shortcut);
  if (other || isReservedShortcut(shortcut)) {
    refused.value = {
      action,
      reason: other ? alreadyUsed(other) : t("settings.hotkeys.reserved"),
    };
    return;
  }
  refused.value = null;
  const next = { ...settingsStore.settings.editor_shortcuts, [action]: shortcut };
  if (normalizeHotkey(shortcut) === normalizeHotkey(DEFAULT_EDITOR_SHORTCUTS[action])) {
    delete next[action];
  }
  await settingsStore.save({ ...settingsStore.settings, editor_shortcuts: next });
}

const canRestore = computed(
  () => Object.keys(settingsStore.settings.editor_shortcuts ?? {}).length > 0,
);

async function restoreDefaults() {
  refused.value = null;
  await settingsStore.save({ ...settingsStore.settings, editor_shortcuts: {} });
}
</script>

<template>
  <div>
    <p class="mt-4 px-1 text-subhead text-fg-muted">{{ t("settings.editorShortcuts.footer") }}</p>
    <SettingsGroup v-for="group in groups" :key="group.label" :label="group.label">
      <SettingsRow v-for="action in group.actions" :key="action" :label="labels[action]">
        <div class="flex shrink-0 flex-col items-end gap-1">
          <AppHotkeyRecorder
            editor
            :records-backspace="action === 'delete_selected'"
            :model-value="shortcuts[action]"
            :aria-label="labels[action]"
            @update:model-value="update(action, $event)"
          />
          <p
            v-if="problemOf(action)"
            class="max-w-[240px] text-right text-caption text-danger"
            role="status"
          >
            {{ problemOf(action) }}
          </p>
        </div>
      </SettingsRow>
    </SettingsGroup>
    <div class="mt-4 flex justify-end">
      <AppButton size="sm" :disabled="!canRestore" @click="restoreDefaults">
        {{ t("settings.hotkeys.restoreDefaults") }}
      </AppButton>
    </div>
  </div>
</template>
