<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useRouter } from "vue-router";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useI18n } from "vue-i18n";
import { IconExclamationCircleFilled } from "@tabler/icons-vue";
import { useSettingsStore } from "./stores/settings";
import { useAppearance } from "./composables/useAppearance";
import {
  initLocaleFromSettings,
  normalizeLocale,
  setupLocaleListener,
} from "./i18n";
import { describeError, translateAppError, translateMessageCode } from "./i18n/resolveError";
import { listenForSettingsChanges } from "./lib/settings-sync";
import { takeStartRoute } from "./lib/tauri";
import { useAppUpdater } from "./composables/useAppUpdater";
import { useWindowPointer } from "./composables/useWindowPointer";
import { useUpdateAnnouncer } from "./composables/useUpdateAnnouncement";
import type { AppErrorPayload } from "./i18n/resolveError";

const router = useRouter();
const settingsStore = useSettingsStore();
const { t } = useI18n();
useAppearance();
useWindowPointer();
/** Notices go where there is room to read them, not in floating windows. */
const showsNotices = ["main", "editor"].includes(getCurrentWindow().label);
const notice = ref<string | null>(null);
let unlisteners: UnlistenFn[] = [];
let noticeTimeout: number | null = null;
const NOTICE_MS = 6000;
/** The library window checks for updates and tells the menu bar panel what it found. */
const checksForUpdates = getCurrentWindow().label === "main";
const updater = useAppUpdater();
if (checksForUpdates) useUpdateAnnouncer();

/** The library explains a missing permission and offers the fix; a passing notice cannot. */
function showsPermissionBanner(payload: string | AppErrorPayload) {
  return (
    typeof payload !== "string" &&
    payload.code === "macosPermissionRequired" &&
    getCurrentWindow().label === "main" &&
    router.currentRoute.value.path !== "/onboarding"
  );
}

function showNotice(payload: string | AppErrorPayload) {
  if (noticeTimeout !== null) {
    window.clearTimeout(noticeTimeout);
  }
  notice.value = translateAppError(t, payload);
  noticeTimeout = window.setTimeout(() => {
    notice.value = null;
    noticeTimeout = null;
  }, NOTICE_MS);
}

/** Goes to a page another part of the app asked for. The first setup is not left halfway. */
function goTo(target: string | null) {
  if (!target) return;
  const current = router.currentRoute.value.path;
  if (current === "/onboarding" || current === target || current.startsWith(`${target}/`)) return;
  void router.push(target);
}

/** ⌘, opens the settings, as in any Mac app. The menu bar panel handles its own. */
function onKeydown(event: KeyboardEvent) {
  if (event.key !== "," || !event.metaKey || event.shiftKey || event.altKey || event.ctrlKey) return;
  if (getCurrentWindow().label !== "main") return;
  const current = router.currentRoute.value.path;
  if (current === "/onboarding" || current.startsWith("/settings")) return;
  event.preventDefault();
  void router.push("/settings");
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  try {
    const win = getCurrentWindow();
    await settingsStore.load();
    initLocaleFromSettings(normalizeLocale(settingsStore.settings.locale));

    if (!settingsStore.settings.onboarding_completed && win.label === "main") {
      await router.replace("/onboarding");
    }
  } catch (error) {
    notice.value = describeError(t, error, "errors.appStartFailed");
  }

  if (checksForUpdates) {
    updater.scheduleStartupCheck(
      undefined,
      () => settingsStore.settings.check_updates_automatically,
    );
  }

  const listeners: Promise<UnlistenFn>[] = [
    listen<string | AppErrorPayload>("capture-error", (event) => {
      if (showsPermissionBanner(event.payload)) void router.push("/history");
      else showNotice(event.payload);
    }),
    listen<string | AppErrorPayload>("capture-warning", (event) => {
      showNotice(event.payload);
    }),
    listen<string>("system-capture-drift", (event) => {
      if (event.payload) {
        notice.value = translateMessageCode(t, event.payload);
      }
    }),
    setupLocaleListener(),
    listenForSettingsChanges(),
  ];

  if (checksForUpdates) {
    // No update prompt in the middle of a capture.
    listeners.push(
      listen("capture-session-active", () => updater.setCaptureSessionActive(true)),
      listen("capture-session-ended", () => updater.setCaptureSessionActive(false)),
    );
  }

  // Only the main window reacts to navigation requests; module-level
  // listeners receive targeted events too, so other windows (menubar,
  // overlay, editor) would otherwise navigate themselves.
  if (getCurrentWindow().label === "main") {
    listeners.push(listen<string>("navigate", (event) => goTo(event.payload)));
  }

  unlisteners = await Promise.all(listeners);

  // A link can open the app and ask for a page before anything here was listening.
  if (getCurrentWindow().label === "main") {
    goTo(await takeStartRoute().catch(() => null));
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  unlisteners.forEach((unlisten) => unlisten());
});
</script>

<template>
  <div class="h-full text-fg">
    <Transition
      enter-active-class="transition duration-200 ease-out"
      enter-from-class="-translate-y-2 opacity-0"
      leave-active-class="transition duration-150 ease-in"
      leave-to-class="opacity-0"
    >
      <div
        v-if="notice && showsNotices"
        class="fixed left-1/2 top-3 z-50 flex max-w-[min(480px,calc(100vw-32px))] -translate-x-1/2 items-start gap-2.5 rounded-xl border border-sep bg-elev px-3.5 py-2.5 text-body text-fg shadow-popover"
        role="alert"
      >
        <IconExclamationCircleFilled class="mt-px size-4 shrink-0 text-danger" aria-hidden="true" />
        <span>{{ notice }}</span>
      </div>
    </Transition>
    <router-view class="h-full min-h-0" />
  </div>
</template>
