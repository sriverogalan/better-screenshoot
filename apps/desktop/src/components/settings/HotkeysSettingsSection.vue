<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { DEFAULT_HOTKEYS, type HotkeyConfig } from "@better-screenshoot/shared-types";
import { useSettingsStore } from "../../stores/settings";
import { getHotkeyFailures } from "../../lib/tauri";
import { useShortcutActions, type ShortcutAction } from "../../composables/useShortcutActions";
import { hotkeyHasModifier, restoredHotkeys } from "../../lib/hotkey-rules";
import SettingsGroup from "../ui/SettingsGroup.vue";
import SettingsRow from "../ui/SettingsRow.vue";
import AppButton from "../ui/AppButton.vue";
import AppHotkeyRecorder from "../ui/AppHotkeyRecorder.vue";

const { t } = useI18n();
const settingsStore = useSettingsStore();

const props = defineProps<{
  isReplaceMode: boolean;
}>();

const settings = computed(() => settingsStore.settings);
const { labels, conflictOf } = useShortcutActions();

const hotkeyFields = computed(() => [
  {
    key: "capture_area" as const,
    label: t("settings.hotkeys.captureArea"),
    hint: t("settings.hotkeys.captureAreaHint"),
  },
  { key: "capture_screen" as const, label: t("settings.hotkeys.captureScreen") },
  { key: "capture_window" as const, label: t("settings.hotkeys.captureWindow") },
  { key: "capture_scroll" as const, label: t("settings.hotkeys.captureScroll") },
  { key: "capture_gif" as const, label: t("settings.hotkeys.captureGif") },
  { key: "capture_text" as const, label: t("settings.hotkeys.captureText") },
  { key: "open_history" as const, label: t("settings.hotkeys.openHistory") },
  { key: "capture_repeat" as const, label: t("settings.hotkeys.captureRepeat") },
]);

const captureHotkeyKeys: Array<keyof HotkeyConfig> = ["capture_area", "capture_screen"];

/** Shortcuts macOS could not register, by settings key. */
const failedKeys = ref<string[]>([]);
/** A combination the user just tried that another action already uses. */
const conflict = ref<{ key: keyof HotkeyConfig; other: ShortcutAction } | null>(null);
let unlisten: UnlistenFn | null = null;

function isCaptureHotkeyLocked(key: keyof HotkeyConfig) {
  return props.isReplaceMode && captureHotkeyKeys.includes(key);
}

function managedShortcut(key: keyof HotkeyConfig) {
  if (key === "capture_screen") return "⌘⇧3";
  if (key === "capture_area") return "⌘⇧4";
  return "⌘⇧5";
}

function fieldDescription(field: { key: keyof HotkeyConfig; hint?: string }) {
  if (isCaptureHotkeyLocked(field.key)) {
    return t("settings.hotkeys.managedByReplace", {
      shortcut: managedShortcut(field.key),
    });
  }
  return field.hint;
}

/** What is wrong with a row, if anything. The saved shortcut is never changed for it. */
function fieldProblem(key: keyof HotkeyConfig): string | null {
  if (conflict.value?.key === key) {
    return t("settings.hotkeys.alreadyUsed", { action: labels.value[conflict.value.other] });
  }
  if (isCaptureHotkeyLocked(key)) return null;
  if (!hotkeyHasModifier(settings.value.hotkeys[key])) return t("settings.hotkeys.missingModifier");
  // Saved before duplicates were refused: only one of the two can work.
  const saved = conflictOf(key);
  if (saved) return t("settings.hotkeys.alreadyUsed", { action: labels.value[saved] });
  if (failedKeys.value.includes(key)) return t("settings.hotkeys.registrationFailed");
  return null;
}

const canRestore = computed(() =>
  hotkeyFields.value.some(
    ({ key }) => !isCaptureHotkeyLocked(key) && settings.value.hotkeys[key] !== DEFAULT_HOTKEYS[key],
  ),
);

async function refreshFailures() {
  try {
    failedKeys.value = await getHotkeyFailures();
  } catch (error) {
    console.error("[settings] Could not read which shortcuts failed:", error);
  }
}

async function saveHotkeys(hotkeys: HotkeyConfig) {
  await settingsStore.save({ ...settings.value, hotkeys });
  await refreshFailures();
}

async function updateHotkey(key: keyof HotkeyConfig, value: string) {
  const other = conflictOf(key, value);
  if (other) {
    conflict.value = { key, other };
    return;
  }
  conflict.value = null;
  await saveHotkeys({ ...settings.value.hotkeys, [key]: value });
}

async function restoreDefaults() {
  conflict.value = null;
  const locked = captureHotkeyKeys.filter(isCaptureHotkeyLocked);
  await saveHotkeys(restoredHotkeys(settings.value.hotkeys, DEFAULT_HOTKEYS, locked));
}

onMounted(async () => {
  unlisten = await listen<string[]>("hotkey-failures-changed", (event) => {
    failedKeys.value = event.payload;
  });
  await refreshFailures();
});

onBeforeUnmount(() => {
  unlisten?.();
});
</script>

<template>
  <SettingsGroup
    :label="t('settings.sections.globalShortcuts')"
    :footer="t('settings.hotkeys.footer')"
  >
    <SettingsRow
      v-for="field in hotkeyFields"
      :key="field.key"
      :label="field.label"
      :description="fieldDescription(field)"
    >
      <div class="flex shrink-0 flex-col items-end gap-1">
        <AppHotkeyRecorder
          :model-value="settings.hotkeys[field.key]"
          :disabled="isCaptureHotkeyLocked(field.key)"
          :aria-label="field.label"
          :locked-label="
            isCaptureHotkeyLocked(field.key)
              ? managedShortcut(field.key)
              : undefined
          "
          @update:model-value="updateHotkey(field.key, $event)"
        />
        <p
          v-if="fieldProblem(field.key)"
          class="max-w-[240px] text-right text-caption text-danger"
          role="status"
        >
          {{ fieldProblem(field.key) }}
        </p>
      </div>
    </SettingsRow>
    <SettingsRow>
      <div class="flex w-full justify-end">
        <AppButton size="sm" :disabled="!canRestore" @click="restoreDefaults">
          {{ t("settings.hotkeys.restoreDefaults") }}
        </AppButton>
      </div>
    </SettingsRow>
  </SettingsGroup>
</template>
