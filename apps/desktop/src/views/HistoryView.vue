<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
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
  IconPhotoOff,
  IconPin,
  IconSearch,
  IconStar,
  IconStarFilled,
  IconTag,
  IconTrash,
  IconVideo,
  IconX,
} from "@tabler/icons-vue";
import {
  captureFileSrc,
  copyCaptureFile,
  deleteHistoryItem,
  getHistory,
  isGifPath,
  listTags,
  openCaptureInEditor,
  openScreenRecordingSettings,
  pinCapture,
  setCaptureFavorite,
  setCaptureTags,
  type HistoryItem,
} from "../lib/tauri";
import { useCapturePermissions } from "../composables/useCapturePermissions";
import { useSettingsStore } from "../stores/settings";
import { formatHotkey } from "../lib/format-hotkey";
import { describeError } from "../i18n/resolveError";
import AlertBanner from "../components/ui/AlertBanner.vue";
import AppButton from "../components/ui/AppButton.vue";
import AppContextMenu, { type ContextMenuItem } from "../components/ui/AppContextMenu.vue";
import AppDialog from "../components/ui/AppDialog.vue";
import AppTextField from "../components/ui/AppTextField.vue";
import PageScaffold from "../components/ui/PageScaffold.vue";

const { t, locale } = useI18n();
const items = ref<HistoryItem[]>([]);
const loading = ref(true);
const openingId = ref<string | null>(null);
const error = ref<string | null>(null);
const contextMenu = ref<{ x: number; y: number; item: HistoryItem } | null>(null);
const searchTerm = ref("");
const favoritesOnly = ref(false);
const knownTags = ref<string[]>([]);
const tagEditor = ref<{ item: HistoryItem; draft: string[]; value: string } | null>(null);

/** Tags the user already uses that this capture does not have yet. */
const availableTags = computed(() => {
  const editor = tagEditor.value;
  if (!editor) return [];
  return knownTags.value.filter((tag) => !editor.draft.includes(tag));
});

const settingsStore = useSettingsStore();
const {
  permissionMessage,
  devBinaryPath,
  permissionPresentation,
  checkPermissions,
  requestPermission,
  repairState,
  repairPermission,
  restartApp,
} = useCapturePermissions();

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

const isSearching = computed(
  () => searchTerm.value.trim().length > 0 || favoritesOnly.value,
);

const subtitle = computed(() => {
  if (loading.value) return undefined;
  return t("history.count", { count: items.value.length }, items.value.length);
});

const contextMenuItems = computed<ContextMenuItem[]>(() => {
  const item = contextMenu.value?.item;
  if (!item) return [];
  const hasFile = item.version > 0;
  const isGif = isGifPath(item.file_path);
  return [
    ...(hasFile
      ? [
          {
            id: "open",
            label: isGif ? t("history.open") : t("history.openInEditor"),
            icon: IconEdit,
          },
          { id: "copy", label: t("menubar.copy"), icon: IconCopy },
          { id: "pin", label: t("history.pin"), icon: IconPin },
        ]
      : []),
    {
      id: "favorite",
      label: item.favorite ? t("history.unfavorite") : t("history.favorite"),
      icon: item.favorite ? IconStarFilled : IconStar,
    },
    { id: "tags", label: t("history.editTags"), icon: IconTag },
    ...(hasFile
      ? [{ id: "reveal", label: t("menubar.revealInFinder"), icon: IconFolderOpen }]
      : []),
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
  const ordered: Array<{ key: string; label: string; items: HistoryItem[] }> = [];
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

let searchTimer: ReturnType<typeof setTimeout> | null = null;

/** Refreshes the list in place: the spinner is only for the first time. */
async function load() {
  try {
    items.value = await getHistory(500, {
      query: searchTerm.value,
      favoritesOnly: favoritesOnly.value,
    });
  } catch (err) {
    error.value = describeError(t, err, "errors.loadHistoryFailed");
  } finally {
    loading.value = false;
  }
}

/** Reloads once typing pauses, so every keystroke does not hit the database. */
function scheduleSearch() {
  if (searchTimer !== null) clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    searchTimer = null;
    void load();
  }, 180);
}

async function refreshTags() {
  try {
    knownTags.value = await listTags();
  } catch {
    knownTags.value = [];
  }
}

async function remove(id: string) {
  await deleteHistoryItem(id);
  items.value = items.value.filter((item) => item.id !== id);
}

async function openInEditor(id: string) {
  openingId.value = id;
  error.value = null;
  try {
    await openCaptureInEditor(id);
  } catch (err) {
    error.value = describeError(t, err, "errors.openEditorFailed");
  } finally {
    openingId.value = null;
  }
}

async function toggleFavorite(item: HistoryItem) {
  const next = !item.favorite;
  await setCaptureFavorite(item.id, next);
  item.favorite = next;
  if (favoritesOnly.value) {
    // The row no longer belongs to this filtered view, so the list has to be rebuilt.
    await load();
  }
}

function openContextMenu(event: MouseEvent, item: HistoryItem) {
  contextMenu.value = { x: event.clientX, y: event.clientY, item };
}

function openTagEditor(item: HistoryItem) {
  tagEditor.value = { item, draft: [...item.tags], value: "" };
}

function addTagFromInput() {
  const editor = tagEditor.value;
  if (!editor) return;
  const raw = editor.value.trim().toLowerCase();
  if (!raw) return;
  if (!editor.draft.includes(raw)) {
    editor.draft = [...editor.draft, raw];
  }
  editor.value = "";
}

function pickExistingTag(tag: string) {
  const editor = tagEditor.value;
  if (!editor) return;
  if (!editor.draft.includes(tag)) {
    editor.draft = [...editor.draft, tag];
  }
}

function removeDraftTag(tag: string) {
  const editor = tagEditor.value;
  if (!editor) return;
  editor.draft = editor.draft.filter((item) => item !== tag);
}

async function saveTags() {
  // A tag typed without pressing Enter counts too.
  addTagFromInput();
  const editor = tagEditor.value;
  if (!editor) return;
  await setCaptureTags(editor.item.id, editor.draft);
  editor.item.tags = [...editor.draft];
  tagEditor.value = null;
  await refreshTags();
}

async function runItemAction(action: string, item: HistoryItem) {
  if (action === "open") await openInEditor(item.id);
  else if (action === "copy") await copyCaptureFile(item.file_path);
  else if (action === "pin") await pinCapture(item.file_path);
  else if (action === "favorite") await toggleFavorite(item);
  else if (action === "tags") openTagEditor(item);
  else if (action === "reveal") await revealItemInDir(item.file_path);
  else if (action === "delete") await remove(item.id);
}

async function onContextMenuSelect(action: string) {
  const item = contextMenu.value?.item;
  contextMenu.value = null;
  if (!item) return;
  error.value = null;
  try {
    await runItemAction(action, item);
  } catch (err) {
    error.value = describeError(t, err, "errors.completeActionFailed");
  }
}

let unlisteners: UnlistenFn[] = [];

watch(searchTerm, scheduleSearch);
watch(favoritesOnly, () => void load());

onMounted(async () => {
  await Promise.all([load(), checkPermissions(), settingsStore.load(), refreshTags()]);
  unlisteners = await Promise.all([
    listen("history-changed", () => {
      void load();
    }),
  ]);
});

onUnmounted(() => {
  if (searchTimer !== null) clearTimeout(searchTimer);
  unlisteners.forEach((unlisten) => unlisten());
});
</script>

<template>
  <PageScaffold :title="t('history.title')" :subtitle="subtitle">
    <div class="flex min-h-full flex-col px-6 pb-10 pt-2">
      <AlertBanner v-if="repairState === 'waiting'" tone="info" class="mb-4">
        <p>{{ t("history.repairWaiting") }}</p>
        <template #actions>
          <AppButton size="sm" variant="primary" @click="openScreenRecordingSettings">
            {{ t("onboarding.stepPermission.openSettings") }}
          </AppButton>
          <AppButton size="sm" @click="restartApp">{{ t("history.restartApp") }}</AppButton>
        </template>
      </AlertBanner>
      <AlertBanner v-else-if="permissionMessage" tone="warning" class="mb-4">
        <p>{{ permissionMessage }}</p>
        <p v-if="devBinaryPath" class="select-text font-mono text-caption text-fg-muted">
          {{ t("history.devBinary", { path: devBinaryPath }) }}
        </p>
        <template #actions>
          <AppButton
            v-if="permissionPresentation?.status === 'stale'"
            size="sm"
            variant="primary"
            :disabled="repairState === 'working'"
            @click="repairPermission"
          >
            {{ t("history.repairPermission") }}
          </AppButton>
          <template v-else>
            <AppButton size="sm" variant="primary" @click="requestPermission">
              {{ t("history.openMacosPermissions") }}
            </AppButton>
            <AppButton
              v-if="permissionPresentation?.messageCode === 'macosPermissionUnknown'"
              size="sm"
              @click="restartApp"
            >
              {{ t("history.restartApp") }}
            </AppButton>
          </template>
        </template>
      </AlertBanner>

      <AlertBanner v-if="error && !loading" tone="danger" class="mb-4">
        {{ error }}
      </AlertBanner>

      <div class="mb-4 flex items-center gap-2">
        <div class="relative min-w-0 flex-1">
          <IconSearch
            class="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-fg-tertiary"
            stroke-width="2"
            aria-hidden="true"
          />
          <AppTextField
            v-model="searchTerm"
            type="search"
            :placeholder="t('history.searchPlaceholder')"
            :aria-label="t('history.searchPlaceholder')"
            class="pl-8"
          />
        </div>
        <button
          type="button"
          class="inline-flex h-7 shrink-0 items-center gap-1.5 rounded-[var(--radius-control)] px-2.5 text-subhead shadow-control transition-colors"
          :class="
            favoritesOnly
              ? 'bg-sidebar font-semibold text-rail-fg'
              : 'bg-control text-fg hover:bg-control-hover'
          "
          :aria-pressed="favoritesOnly"
          :aria-label="t('history.onlyFavorites')"
          @click="favoritesOnly = !favoritesOnly"
        >
          <IconStarFilled v-if="favoritesOnly" class="size-3.5" stroke-width="2" />
          <IconStar v-else class="size-3.5" stroke-width="2" />
          {{ t("history.favorites") }}
        </button>
      </div>

      <div v-if="loading" class="flex flex-1 items-center justify-center gap-2 text-fg-muted">
        <IconLoader2 class="size-4 animate-spin" aria-hidden="true" />
        <span>{{ t("history.loadingCaptures") }}</span>
      </div>

      <div
        v-else-if="items.length === 0 && isSearching"
        class="flex flex-1 flex-col items-center justify-center pb-10 text-center"
      >
        <IconSearch class="size-8 text-fg-tertiary" stroke-width="1.5" aria-hidden="true" />
        <p class="mt-2 text-title3 font-semibold text-fg">{{ t("history.noMatches") }}</p>
        <p class="mt-1 text-body text-fg-muted">{{ t("history.noMatchesHint") }}</p>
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
            <span class="shrink-0 text-caption tabular-nums tracking-wide text-fg-muted">
              {{ capture.hotkey }}
            </span>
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
                  :disabled="openingId === item.id || item.version === 0"
                  :aria-label="
                    t('history.openCaptureInEditor', {
                      width: item.width,
                      height: item.height,
                    })
                  "
                  @click="openInEditor(item.id)"
                  @contextmenu.prevent="openContextMenu($event, item)"
                >
                  <span
                    v-if="item.version === 0"
                    class="flex size-full flex-col items-center justify-center gap-1.5 text-fg-muted"
                  >
                    <IconPhotoOff class="size-6" stroke-width="1.5" aria-hidden="true" />
                    <span class="text-caption">{{ t("history.missingFile") }}</span>
                  </span>
                  <img
                    v-else
                    :src="captureFileSrc(item.file_path, item.version)"
            decoding="async"
                    :alt="t('history.captureAlt', { id: item.id })"
                    class="size-full object-cover"
                    draggable="false"
                    loading="lazy"
                  />
                  <span
                    v-if="isGifPath(item.file_path)"
                    class="absolute bottom-2 left-2 rounded bg-ink/80 px-1.5 py-0.5 text-caption font-semibold text-white"
                  >
                    GIF
                  </span>
                  <span
                    v-if="openingId === item.id"
                    class="absolute inset-0 flex items-center justify-center bg-ink/45"
                  >
                    <IconLoader2 class="size-6 animate-spin text-white" aria-hidden="true" />
                  </span>
                </button>
                <button
                  type="button"
                  class="absolute right-2 top-2 z-[2] flex size-7 items-center justify-center rounded-full bg-group shadow-control hover:text-canary focus-visible:opacity-100"
                  :class="
                    item.favorite
                      ? 'text-canary opacity-100'
                      : 'text-fg opacity-0 group-hover:opacity-100'
                  "
                  :aria-label="
                    item.favorite ? t('history.unfavorite') : t('history.favorite')
                  "
                  :aria-pressed="item.favorite"
                  @click.stop="toggleFavorite(item)"
                >
                  <IconStarFilled
                    v-if="item.favorite"
                    class="size-3.5"
                    stroke-width="2"
                  />
                  <IconStar v-else class="size-3.5" stroke-width="2" />
                </button>
                <button
                  type="button"
                  class="absolute right-11 top-2 z-[2] flex size-7 items-center justify-center rounded-full bg-group text-fg opacity-0 shadow-control hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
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
              <div v-if="item.tags.length > 0" class="mt-1.5 flex flex-wrap gap-1">
                <button
                  v-for="tag in item.tags"
                  :key="tag"
                  type="button"
                  class="rounded-full bg-group px-2 py-0.5 text-caption text-fg-muted hover:text-fg"
                  :aria-label="t('history.filterByTag', { tag })"
                  @click="searchTerm = tag"
                >
                  {{ tag }}
                </button>
              </div>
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

    <AppDialog
      :open="tagEditor !== null"
      :title="t('history.editTags')"
      :description="t('history.editTagsHint')"
      @close="tagEditor = null"
    >
      <div v-if="tagEditor" class="flex flex-col gap-3">
        <div class="flex flex-wrap gap-1.5">
          <span
            v-for="tag in tagEditor.draft"
            :key="tag"
            class="inline-flex items-center gap-1 rounded-full bg-group px-2 py-0.5 text-caption text-fg"
          >
            {{ tag }}
            <button
              type="button"
              class="text-fg-muted hover:text-danger"
              :aria-label="t('history.removeTag', { tag })"
              @click="removeDraftTag(tag)"
            >
              <IconX class="size-3" stroke-width="2.5" />
            </button>
          </span>
          <span v-if="tagEditor.draft.length === 0" class="text-caption text-fg-muted">
            {{ t("history.noTagsYet") }}
          </span>
        </div>

        <AppTextField
          v-model="tagEditor.value"
          :placeholder="t('history.addTag')"
          :aria-label="t('history.addTag')"
          @change="addTagFromInput"
          @keydown.enter.prevent="addTagFromInput"
        />

        <div v-if="availableTags.length > 0" class="flex flex-wrap gap-1.5">
          <button
            v-for="tag in availableTags"
            :key="tag"
            type="button"
            class="rounded-full bg-hover px-2 py-0.5 text-caption text-fg-muted hover:text-fg"
            @click="pickExistingTag(tag)"
          >
            {{ tag }}
          </button>
        </div>
      </div>

      <template #footer>
        <AppButton size="sm" @click="tagEditor = null">{{ t("common.cancel") }}</AppButton>
        <AppButton size="sm" variant="primary" @click="saveTags">
          {{ t("history.saveTags") }}
        </AppButton>
      </template>
    </AppDialog>
  </PageScaffold>
</template>
