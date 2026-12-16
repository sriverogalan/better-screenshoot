<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { HotkeyConfig } from "@better-screenshoot/shared-types";
import { useSettingsStore } from "../../stores/settings";
import SettingsGroup from "../ui/SettingsGroup.vue";
import SettingsRow from "../ui/SettingsRow.vue";
import AppHotkeyRecorder from "../ui/AppHotkeyRecorder.vue";

const { t } = useI18n();
const settingsStore = useSettingsStore();

const props = defineProps<{
  isReplaceMode: boolean;
}>();

const settings = computed(() => settingsStore.settings);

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
  { key: "open_history" as const, label: t("settings.hotkeys.openHistory") },
]);

const captureHotkeyKeys: Array<keyof HotkeyConfig> = ["capture_area", "capture_screen"];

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

async function updateHotkey(key: keyof HotkeyConfig, value: string) {
  await settingsStore.save({
    ...settings.value,
    hotkeys: { ...settings.value.hotkeys, [key]: value },
  });
}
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
    </SettingsRow>
  </SettingsGroup>
</template>
