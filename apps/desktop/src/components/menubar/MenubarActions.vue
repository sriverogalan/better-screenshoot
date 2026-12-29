<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  IconAppWindow,
  IconCrop,
  IconDeviceDesktop,
  IconLayoutBottombar,
  IconRepeat,
  IconTextScan2,
  IconVideo,
} from "@tabler/icons-vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { useSettingsStore } from "../../stores/settings";
import { formatHotkey } from "../../lib/format-hotkey";

const { t } = useI18n();
const settingsStore = useSettingsStore();

type CaptureAction =
  | "capture-area"
  | "capture-repeat"
  | "capture-screen"
  | "capture-window"
  | "capture-scroll"
  | "capture-gif"
  | "capture-text";

const actions = computed(() => [
  {
    action: "capture-area" as const,
    label: t("history.captureRegion"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_area),
    icon: IconCrop,
  },
  {
    action: "capture-repeat" as const,
    label: t("history.captureRepeat"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_repeat),
    icon: IconRepeat,
  },
  {
    action: "capture-screen" as const,
    label: t("history.captureScreen"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_screen),
    icon: IconDeviceDesktop,
  },
  {
    action: "capture-window" as const,
    label: t("history.captureWindow"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_window),
    icon: IconAppWindow,
  },
  {
    action: "capture-scroll" as const,
    label: t("history.captureScroll"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_scroll),
    icon: IconLayoutBottombar,
  },
  {
    action: "capture-gif" as const,
    label: t("history.captureGif"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_gif),
    icon: IconVideo,
  },
  {
    action: "capture-text" as const,
    label: t("history.captureText"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_text),
    icon: IconTextScan2,
  },
]);

async function triggerCapture(action: CaptureAction) {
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
      :class="index === 0 ? 'bg-[#F7F6F2] text-ink shadow-control' : 'bg-group text-fg hover:bg-hover'"
      @click="triggerCapture(item.action)"
    >
      <component :is="item.icon" class="size-4 shrink-0" stroke-width="1.75" />
      <span class="min-w-0 flex-1 truncate text-body font-semibold">{{ item.label }}</span>
      <kbd
        v-if="item.hotkey"
        class="shrink-0 text-caption tabular-nums tracking-wide opacity-80"
      >{{ item.hotkey }}</kbd>
    </button>
  </div>
</template>
