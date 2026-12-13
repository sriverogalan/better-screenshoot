<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { IconCrop, IconDeviceDesktop } from "@tabler/icons-vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { useSettingsStore } from "../../stores/settings";
import { formatHotkey } from "../../lib/format-hotkey";

const { t } = useI18n();
const settingsStore = useSettingsStore();

const actions = computed(() => [
  {
    action: "capture-area" as const,
    label: t("history.captureRegion"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_area),
    icon: IconCrop,
  },
  {
    action: "capture-screen" as const,
    label: t("history.captureScreen"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_screen),
    icon: IconDeviceDesktop,
  },
]);

async function triggerCapture(action: "capture-area" | "capture-screen") {
  await getCurrentWindow().hide();
  await invoke("handle_capture_action", { action });
}
</script>

<template>
  <div class="flex flex-col gap-1.5 p-2.5">
    <button
      v-for="(item, index) in actions"
      :key="item.action"
      type="button"
      class="flex items-center gap-2 rounded-lg px-2.5 py-2 text-left outline-none"
      :class="index === 0 ? 'bg-[#F7F6F2] text-ink' : 'bg-group text-fg hover:bg-hover'"
      @click="triggerCapture(item.action)"
    >
      <component :is="item.icon" class="size-4 shrink-0" stroke-width="1.75" />
      <span class="min-w-0 flex-1 truncate text-body font-semibold">{{ item.label }}</span>
      <kbd class="shrink-0 text-caption tabular-nums tracking-wide opacity-80">{{ item.hotkey }}</kbd>
    </button>
  </div>
</template>
