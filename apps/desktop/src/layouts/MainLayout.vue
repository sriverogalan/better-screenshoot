<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import {
  IconAppWindow,
  IconCrop,
  IconDeviceDesktop,
  IconLayoutBottombar,
  IconVideo,
} from "@tabler/icons-vue";
import appIcon from "../assets/app-icon.png";
import { LIBRARY_NAV, SETTINGS_NAV, type NavItem } from "../lib/navigation";
import { useAppUpdater } from "../composables/useAppUpdater";
import AppUpdatePrompt from "../components/AppUpdatePrompt.vue";
import { useSettingsStore } from "../stores/settings";
import { formatHotkey } from "../lib/format-hotkey";

const { t } = useI18n();
const route = useRoute();
const settingsStore = useSettingsStore();
const { currentVersion, loadCurrentVersion, showPrompt } = useAppUpdater();

const sections: Array<{ labelKey?: string; items: NavItem[] }> = [
  { items: LIBRARY_NAV },
  { labelKey: "nav.settings", items: SETTINGS_NAV },
];

const captureActions = computed(() => [
  {
    action: "capture-area" as const,
    label: t("history.captureRegion"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_area),
    icon: IconCrop,
    primary: true,
  },
  {
    action: "capture-screen" as const,
    label: t("history.captureScreen"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_screen),
    icon: IconDeviceDesktop,
    primary: false,
  },
  {
    action: "capture-window" as const,
    label: t("history.captureWindow"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_window),
    icon: IconAppWindow,
    primary: false,
  },
  {
    action: "capture-scroll" as const,
    label: t("history.captureScroll"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_scroll),
    icon: IconLayoutBottombar,
    primary: false,
  },
  {
    action: "capture-gif" as const,
    label: t("history.captureGif"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_gif),
    icon: IconVideo,
    primary: false,
  },
]);

function isActive(item: NavItem) {
  return route.path === item.path;
}

async function triggerCapture(
  action:
    | "capture-area"
    | "capture-screen"
    | "capture-window"
    | "capture-scroll"
    | "capture-gif",
) {
  await invoke("handle_capture_action", { action });
}

onMounted(() => {
  void loadCurrentVersion();
  void settingsStore.load();
});
</script>

<template>
  <div class="flex h-full">
    <aside class="flex w-[240px] shrink-0 flex-col bg-sidebar text-rail-fg">
      <div class="flex items-center gap-2.5 px-4 pb-3 pt-4">
        <img :src="appIcon" alt="" class="size-8 shrink-0" draggable="false" />
        <div class="min-w-0">
          <p class="truncate text-body font-semibold text-rail-fg">{{ t("common.appName") }}</p>
          <p class="text-caption tabular-nums text-rail-muted">
            {{ currentVersion ? `v${currentVersion}` : "" }}
          </p>
        </div>
      </div>

      <div class="flex flex-col gap-2 px-3 pb-4">
        <button
          v-for="capture in captureActions"
          :key="capture.action"
          type="button"
          class="flex items-center gap-2 rounded-lg px-2.5 py-2 text-left outline-none"
          :class="
            capture.primary
              ? 'bg-[#F7F6F2] text-ink shadow-control'
              : 'text-rail-fg hover:bg-white/10'
          "
          @click="triggerCapture(capture.action)"
        >
          <component :is="capture.icon" class="size-4 shrink-0" stroke-width="1.75" />
          <span class="min-w-0 flex-1 truncate text-body font-semibold">{{ capture.label }}</span>
          <kbd v-if="capture.hotkey" class="shrink-0 text-caption tabular-nums tracking-wide opacity-80">{{ capture.hotkey }}</kbd>
        </button>
      </div>

      <nav
        class="min-h-0 flex-1 overflow-y-auto px-2.5 pb-4"
        :aria-label="t('nav.mainNavigation')"
      >
        <template v-for="(section, index) in sections" :key="index">
          <p
            v-if="section.labelKey"
            class="px-2 pb-1 pt-5 text-caption font-semibold text-rail-muted"
          >
            {{ t(section.labelKey) }}
          </p>
          <ul class="space-y-0.5">
            <li v-for="item in section.items" :key="item.path">
              <RouterLink
                :to="item.path"
                class="flex h-8 items-center gap-2 rounded-lg px-2 text-body outline-none"
                :class="
                  isActive(item)
                    ? 'bg-white/15 font-semibold text-rail-fg'
                    : 'text-rail-fg hover:bg-white/10'
                "
                :aria-current="isActive(item) ? 'page' : undefined"
                draggable="false"
              >
                <component :is="item.icon" class="size-4 shrink-0" stroke-width="1.75" />
                <span class="truncate">{{ t(item.labelKey) }}</span>
              </RouterLink>
            </li>
          </ul>
        </template>
      </nav>
    </aside>

    <main class="relative min-w-0 flex-1 bg-content">
      <RouterView />
      <AppUpdatePrompt v-if="showPrompt && route.path !== '/settings/updates'" />
    </main>
  </div>
</template>
