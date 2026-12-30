<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import {
  IconAppWindow,
  IconChevronLeft,
  IconCrop,
  IconDeviceDesktop,
  IconLayoutBottombar,
  IconRepeat,
  IconSettings,
  IconTextScan2,
  IconVideo,
} from "@tabler/icons-vue";
import appIcon from "../assets/app-icon.png";
import { LIBRARY_NAV, SETTINGS_NAV, type NavItem } from "../lib/navigation";
import { useAppUpdater } from "../composables/useAppUpdater";
import AppUpdatePrompt from "../components/AppUpdatePrompt.vue";
import WhatsNewDialog from "../components/WhatsNewDialog.vue";
import { useSettingsStore } from "../stores/settings";
import { formatHotkey } from "../lib/format-hotkey";

const { t } = useI18n();
const route = useRoute();
const settingsStore = useSettingsStore();
const { currentVersion, loadCurrentVersion, showPrompt } = useAppUpdater();

/** The rail holds either the work (captures and library) or the settings, never both. */
const inSettings = computed(() => route.path.startsWith("/settings"));
const navItems = computed(() => (inSettings.value ? SETTINGS_NAV : LIBRARY_NAV));

const railRef = ref<HTMLElement | null>(null);

// Swapping rails removes the link that had the focus: hand it to the current page.
watch(inSettings, async () => {
  if (!railRef.value?.contains(document.activeElement)) return;
  await nextTick();
  railRef.value?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();
});

const railRowClass =
  "flex h-8 items-center gap-2 rounded-lg px-2 text-body text-rail-fg outline-none hover:bg-white/10";

const captureActions = computed(() => [
  {
    action: "capture-area" as const,
    label: t("history.captureRegion"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_area),
    icon: IconCrop,
    primary: true,
  },
  {
    action: "capture-repeat" as const,
    label: t("history.captureRepeat"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_repeat),
    icon: IconRepeat,
    primary: false,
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
  {
    action: "capture-text" as const,
    label: t("history.captureText"),
    hotkey: formatHotkey(settingsStore.settings.hotkeys.capture_text),
    icon: IconTextScan2,
    primary: false,
  },
]);

function isActive(item: NavItem) {
  return route.path === item.path;
}

async function triggerCapture(
  action:
    | "capture-area"
    | "capture-repeat"
    | "capture-screen"
    | "capture-window"
    | "capture-scroll"
    | "capture-gif"
    | "capture-text",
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
    <aside ref="railRef" class="flex w-[240px] shrink-0 flex-col bg-sidebar text-rail-fg">
      <div class="flex items-center gap-2.5 px-4 pb-3 pt-4">
        <img :src="appIcon" alt="" class="size-8 shrink-0" draggable="false" />
        <div class="min-w-0">
          <p class="truncate text-body font-semibold text-rail-fg">{{ t("common.appName") }}</p>
          <p class="text-caption tabular-nums text-rail-muted">
            {{ currentVersion ? `v${currentVersion}` : "" }}
          </p>
        </div>
      </div>

      <div v-if="!inSettings" class="flex flex-col gap-2 px-2.5 pb-3">
        <button
          v-for="capture in captureActions"
          :key="capture.action"
          type="button"
          class="flex items-center gap-2 rounded-lg px-2 py-2 text-left outline-none"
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

      <div v-else class="px-2.5 pb-3">
        <RouterLink to="/history" :class="railRowClass" draggable="false">
          <IconChevronLeft class="size-4 shrink-0" stroke-width="1.75" />
          <span class="truncate">{{ t("nav.back") }}</span>
        </RouterLink>
      </div>

      <div class="mx-4 h-px shrink-0 bg-white/15" role="separator" />

      <nav
        class="min-h-0 flex-1 overflow-y-auto px-2.5 py-3"
        :aria-label="inSettings ? t('nav.settings') : t('nav.mainNavigation')"
      >
        <p v-if="inSettings" class="px-2 pb-1.5 text-caption font-semibold text-rail-muted">
          {{ t("nav.settings") }}
        </p>
        <ul class="space-y-0.5">
          <li v-for="item in navItems" :key="item.path">
            <RouterLink
              :to="item.path"
              :class="[railRowClass, isActive(item) && 'bg-white/15 font-semibold']"
              :aria-current="isActive(item) ? 'page' : undefined"
              draggable="false"
            >
              <component :is="item.icon" class="size-4 shrink-0" stroke-width="1.75" />
              <span class="truncate">{{ t(item.labelKey) }}</span>
            </RouterLink>
          </li>
        </ul>
      </nav>

      <div v-if="!inSettings" class="px-2.5 pb-3">
        <RouterLink to="/settings/general" :class="railRowClass" draggable="false">
          <IconSettings class="size-4 shrink-0" stroke-width="1.75" />
          <span class="min-w-0 flex-1 truncate">{{ t("nav.settings") }}</span>
          <kbd class="shrink-0 text-caption tabular-nums tracking-wide text-rail-muted">⌘,</kbd>
        </RouterLink>
      </div>
    </aside>

    <main class="relative min-w-0 flex-1 bg-content">
      <RouterView />
      <AppUpdatePrompt v-if="showPrompt && route.path !== '/settings/updates'" />
      <WhatsNewDialog />
    </main>
  </div>
</template>
