<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { convertFileSrc } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  IconAppWindow,
  IconCopy,
  IconCrop,
  IconDeviceDesktop,
  IconEdit,
  IconFolderOpen,
  IconLayoutBottombar,
  IconLoader2,
  IconPin,
  IconTrash,
  IconVideo,
} from "@tabler/icons-vue";
import type { CaptureRecord } from "@better-screenshoot/shared-types";
import type { SavedCapture } from "../lib/tauri";
import {
  copyImageToClipboard,
  deleteHistoryItem,
  getHistory,
  openCaptureInEditor,
  pinCapture,
  readCaptureDataUrl,
} from "../lib/tauri";
import { useCapturePermissions } from "../composables/useCapturePermissions";
import { useSettingsStore } from "../stores/settings";
import { formatHotkey } from "../lib/format-hotkey";
import { translateAppError } from "../i18n/resolveError";
import type { AppErrorPayload } from "../i18n/resolveError";
import PendingCaptureBanner from "../components/PendingCaptureBanner.vue";
import AlertBanner from "../components/ui/AlertBanner.vue";
import AppButton from "../components/ui/AppButton.vue";
import AppKbd from "../components/ui/AppKbd.vue";
import AppContextMenu, { type ContextMenuItem } from "../components/ui/AppContextMenu.vue";
import PageScaffold from "../components/ui/PageScaffold.vue";

const { t, locale } = useI18n();
const items = ref<CaptureRecord[]>([]);
const loading = ref(true);
const openingId = ref<string | null>(null);
const error = ref<string | null>(null);
const contextMenu = ref<{ x: number; y: number; item: CaptureRecord } | null>(null);

const settingsStore = useSettingsStore();
const { permissionMessage, devBinaryPath, checkPermissions, requestPermission } =
  useCapturePermissions();

const captureActions = computed(() => [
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
]);

const subtitle = computed(() =>
  loading.value ? undefined : t("history.count", { count: items.value.length }, items.value.length),
);

const contextMenuItems = computed<ContextMenuItem[]>(() => {
  const item = contextMenu.value?.item;
  const isGif = item ? item.file_path.toLowerCase().endsWith(".gif") : false;
  // Recordings are not editable in the PNG editor, so they only offer file actions.
  return [
    ...(isGif ? [] : [{ id: "open", label: t("history.openInEditor"), icon: IconEdit }]),
    ...(isGif ? [] : [{ id: "copy", label: t("menubar.copy"), icon: IconCopy }]),
    { id: "pin", label: t("history.pin"), icon: IconPin },
    { id: "reveal", label: t("menubar.revealInFinder"), icon: IconFolderOpen },
    { id: "delete", label: t("history.deleteCapture"), icon: IconTrash, danger: true, separatorBefore: true },
  ];
});

const dayFormatter = computed(
  () => new Intl.DateTimeFormat(locale.value, { dateStyle: "full" }),
);
const timeFormatter = computed(
  () => new Intl.DateTimeFormat(locale.value, { timeStyle: "short" }),
);

function formatDay(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "" : dayFormatter.value.format(date);
}

function formatTime(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "" : timeFormatter.value.format(date);
}

const groups = computed(() => {
  const ordered: Array<{ key: string; label: string; items: CaptureRecord[] }> = [];
  const index = new Map<string, number>();
  for (const item of items.value) {
    const date = new Date(item.created_at);
    const key = Number.isNaN(date.getTime()) ? "unknown" : date.toDateString();
    const existing = index.get(key);
    if (existing === undefined) {
      index.set(key, ordered.length);
      ordered.push({ key, label: formatDay(item.created_at), items: [item] });
    } else {
      ordered[existing].items.push(item);
    }
  }
  return ordered;
});

async function load() {
  loading.value = true;
  error.value = null;
  try {
    items.value = await getHistory();
  } catch (err) {
    error.value =
      err instanceof Error
        ? translateAppError(t, err.message)
        : t("errors.loadHistoryFailed");
  } finally {
    loading.value = false;
  }
}

async function remove(id: string) {
  await deleteHistoryItem(id);
  items.value = items.value.filter((item) => item.id !== id);
}

function previewSrc(path: string) {
  return convertFileSrc(path);
}

function isRecording(filePath: string) {
  return filePath.toLowerCase().endsWith(".gif");
}

async function openInEditor(id: string) {
  const record = items.value.find((item) => item.id === id);
  if (record && isRecording(record.file_path)) {
    await revealItemInDir(record.file_path);
    return;
  }

  openingId.value = id;
  try {
    await openCaptureInEditor(id);
  } catch (err) {
    error.value =
      err instanceof Error
        ? translateAppError(t, err.message)
        : t("errors.openEditorFailed");
  } finally {
    openingId.value = null;
  }
}

function openContextMenu(event: MouseEvent, item: CaptureRecord) {
  contextMenu.value = { x: event.clientX, y: event.clientY, item };
}

async function onContextMenuSelect(id: string) {
  const item = contextMenu.value?.item;
  contextMenu.value = null;
  if (!item) return;

  if (id === "open") {
    await openInEditor(item.id);
  } else if (id === "copy") {
    const dataUrl = await readCaptureDataUrl(item.file_path);
    await copyImageToClipboard(dataUrl.replace(/^data:image\/png;base64,/, ""));
  } else if (id === "pin") {
    await pinCapture(item.file_path);
  } else if (id === "reveal") {
    await revealItemInDir(item.file_path);
  } else if (id === "delete") {
    await remove(item.id);
  }
}

let unlisteners: UnlistenFn[] = [];

onMounted(async () => {
  await Promise.all([load(), checkPermissions(), settingsStore.load()]);
  unlisteners = await Promise.all([
    listen("history-changed", () => {
      void load();
    }),
    listen<SavedCapture>("capture-complete", () => {
      void load();
    }),
    listen<string | AppErrorPayload>("capture-error", (event) => {
      error.value = translateAppError(t, event.payload);
    }),
  ]);
});

onUnmounted(() => {
  unlisteners.forEach((unlisten) => unlisten());
});
</script>

<template>
  <PageScaffold :title="t('history.title')" :subtitle="subtitle">
    <div class="flex min-h-full flex-col px-6 pb-10 pt-2">
      <PendingCaptureBanner />

      <AlertBanner v-if="permissionMessage" tone="warning" class="mb-4">
        <p>{{ permissionMessage }}</p>
        <p v-if="devBinaryPath" class="select-text font-mono text-caption text-fg-muted">
          {{ t("history.devBinary", { path: devBinaryPath }) }}
        </p>
        <template #actions>
          <AppButton size="sm" variant="primary" @click="requestPermission">
            {{ t("history.openMacosPermissions") }}
          </AppButton>
        </template>
      </AlertBanner>

      <AlertBanner v-if="error && !loading" tone="danger" class="mb-4">
        {{ error }}
      </AlertBanner>

      <div v-if="loading" class="flex flex-1 items-center justify-center gap-2 text-fg-muted">
        <IconLoader2 class="size-4 animate-spin" aria-hidden="true" />
        <span>{{ t("history.loadingCaptures") }}</span>
      </div>

      <div
        v-else-if="items.length === 0"
        class="flex flex-1 flex-col items-start justify-center pb-10"
      >
        <h2 class="text-title1 font-semibold text-fg">{{ t("history.empty") }}</h2>
        <ul
          class="mt-4 flex w-full max-w-sm flex-col gap-2 text-left"
          :aria-label="t('history.captureShortcuts')"
        >
          <li
            v-for="capture in captureActions"
            :key="capture.action"
            class="flex h-8 items-center justify-between gap-4"
          >
            <span class="flex items-center gap-2 text-fg">
              <component :is="capture.icon" class="size-4 text-fg-muted" stroke-width="1.75" />
              {{ capture.label }}
            </span>
            <AppKbd v-if="capture.hotkey">{{ capture.hotkey }}</AppKbd>
          </li>
        </ul>
        <p class="mt-3 max-w-sm text-body text-fg-muted">{{ t("history.emptyHint") }}</p>
        <RouterLink
          to="/settings/shortcuts"
          class="mt-3 text-subhead text-accent underline decoration-sep underline-offset-4"
        >
          {{ t("history.customizeShortcuts") }}
        </RouterLink>
      </div>

      <div v-else class="flex flex-col gap-10">
        <section v-for="group in groups" :key="group.key">
          <h2 class="mb-4 text-title1 font-semibold text-balance text-fg">
            {{ group.label }}
          </h2>
          <ul class="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-x-8 gap-y-8">
            <li v-for="item in group.items" :key="item.id" class="group min-w-0">
              <div class="carbon-sheet">
                <span class="carbon-sheet__copy" aria-hidden="true" />
                <button
                  type="button"
                  class="carbon-sheet__top aspect-[16/10] disabled:opacity-60"
                  :class="
                    contextMenu?.item.id === item.id
                      ? 'outline outline-2 outline-offset-2 outline-sidebar'
                      : undefined
                  "
                  :disabled="openingId === item.id"
                  :aria-label="
                    t('history.openCaptureInEditor', {
                      width: item.width,
                      height: item.height,
                    })
                  "
                  @click="openInEditor(item.id)"
                  @contextmenu.prevent="openContextMenu($event, item)"
                >
                  <img
                    :src="previewSrc(item.file_path)"
                    :alt="t('history.captureAlt', { id: item.id })"
                    class="size-full object-cover"
                    draggable="false"
                    loading="lazy"
                  />
                  <span
                    v-if="openingId === item.id"
                    class="absolute inset-0 flex items-center justify-center bg-ink/45"
                  >
                    <IconLoader2 class="size-6 animate-spin text-white" aria-hidden="true" />
                  </span>
                </button>
                <button
                  type="button"
                  class="absolute right-2 top-2 z-[2] flex size-7 items-center justify-center rounded-full bg-group text-fg opacity-0 shadow-control hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
                  :aria-label="t('history.deleteCapture')"
                  :title="t('history.deleteCapture')"
                  @click.stop="remove(item.id)"
                >
                  <IconTrash class="size-3.5" stroke-width="2" />
                </button>
              </div>
              <p class="mt-3 flex max-w-full items-baseline justify-between gap-3 rounded-md bg-group px-2.5 py-1.5 text-caption tabular-nums text-fg">
                <span class="truncate">{{ formatTime(item.created_at) }}</span>
                <span class="shrink-0 text-fg-muted">{{ item.width }} × {{ item.height }}</span>
              </p>
            </li>
          </ul>
        </section>
      </div>
    </div>

    <AppContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :items="contextMenuItems"
      @select="onContextMenuSelect"
      @close="contextMenu = null"
    />
  </PageScaffold>
</template>
