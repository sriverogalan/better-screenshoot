<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { IconPhotoOff, IconCopy, IconFolderOpen, IconTrash } from "@tabler/icons-vue";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { startDrag } from "@crabnebula/tauri-plugin-drag";
import {
  captureFileSrc,
  copyCaptureFile,
  deleteHistoryItem,
  getHistory,
  isGifPath,
  openCaptureInEditor,
  type HistoryItem,
} from "../../lib/tauri";

const { t } = useI18n();
const recents = ref<HistoryItem[]>([]);
const contextMenu = ref<{ x: number; y: number; item: HistoryItem } | null>(null);
const unlisteners: UnlistenFn[] = [];

async function loadRecents() {
  try {
    // Those whose file is gone would be blank tiles.
    const all = await getHistory(18);
    recents.value = all.filter((item) => item.version > 0).slice(0, 6);
  } catch {
    recents.value = [];
  }
}

function onGlobalKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && contextMenu.value) {
    e.stopPropagation();
    closeContextMenu();
  }
}

onMounted(async () => {
  await loadRecents();
  unlisteners.push(
    await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) {
        void loadRecents();
      }
    }),
  );
  unlisteners.push(await listen("history-changed", () => void loadRecents()));
  window.addEventListener("keydown", onGlobalKeydown, true);
});

onUnmounted(() => {
  unlisteners.forEach((unlisten) => unlisten());
  window.removeEventListener("keydown", onGlobalKeydown, true);
});

async function openInEditor(item: HistoryItem) {
  await getCurrentWindow().hide();
  await openCaptureInEditor(item.id);
}

function openContextMenu(event: MouseEvent, item: HistoryItem) {
  const menuWidth = 200;
  const menuHeight = 96;
  contextMenu.value = {
    x: Math.min(event.clientX, window.innerWidth - menuWidth - 8),
    y: Math.min(event.clientY, window.innerHeight - menuHeight - 8),
    item,
  };
}

function closeContextMenu() {
  contextMenu.value = null;
}

async function copyToClipboard(item: HistoryItem) {
  closeContextMenu();
  await copyCaptureFile(item.file_path);
}

async function revealInFinder(item: HistoryItem) {
  closeContextMenu();
  await revealItemInDir(item.file_path);
}

async function deleteCapture(item: HistoryItem) {
  closeContextMenu();
  await deleteHistoryItem(item.id);
  await loadRecents();
}

function onThumbnailDragStart(item: HistoryItem) {
  void startDrag({ item: [item.file_path], icon: item.file_path });
}
</script>

<template>
  <div class="px-2.5 pb-2">
    <p class="px-1 pb-1.5 text-caption font-semibold text-fg-muted">
      {{ t("menubar.recentCaptures") }}
    </p>

    <div
      v-if="recents.length === 0"
      class="flex flex-col items-center gap-1.5 border border-sep bg-group py-5"
    >
      <IconPhotoOff class="size-5 text-fg-tertiary" stroke-width="1.5" />
      <p class="text-subhead text-fg-muted">{{ t("history.empty") }}</p>
    </div>

    <div v-else class="grid grid-cols-3 gap-2.5 px-1 pb-1">
      <div v-for="item in recents" :key="item.id" class="carbon-sheet carbon-sheet--compact">
        <span class="carbon-sheet__copy" aria-hidden="true" />
        <button
          type="button"
          draggable="true"
          class="carbon-sheet__top aspect-[16/10] outline-none"
          :title="t('history.openCaptureInEditor', { width: item.width, height: item.height })"
          @click="openInEditor(item)"
          @contextmenu.prevent="openContextMenu($event, item)"
          @dragstart.prevent="onThumbnailDragStart(item)"
        >
          <img
            :src="captureFileSrc(item.file_path, item.version)"
            decoding="async"
            :alt="t('history.captureAlt', { id: item.id })"
            draggable="false"
            class="h-full w-full object-cover"
          />
          <span
            v-if="isGifPath(item.file_path)"
            class="absolute bottom-1 left-1 rounded bg-ink/80 px-1 text-caption font-semibold text-white"
          >
            GIF
          </span>
        </button>
      </div>
    </div>

    <div v-if="contextMenu" class="fixed inset-0 z-40" @click="closeContextMenu" @contextmenu.prevent="closeContextMenu" />

    <div
      v-if="contextMenu"
      class="fixed z-50 w-[200px] rounded-xl bg-elev p-[5px] text-body shadow-popover"
      :style="{ top: `${contextMenu.y}px`, left: `${contextMenu.x}px` }"
      role="menu"
    >
      <button
        type="button"
        role="menuitem"
        class="flex h-6 w-full items-center gap-2 rounded-md px-2 text-fg hover:bg-sidebar hover:text-rail-fg"
        @click="copyToClipboard(contextMenu.item)"
      >
        <IconCopy class="size-4 shrink-0" stroke-width="1.75" />
        {{ t("menubar.copy") }}
      </button>

      <button
        type="button"
        role="menuitem"
        class="flex h-6 w-full items-center gap-2 rounded-md px-2 text-fg hover:bg-sidebar hover:text-rail-fg"
        @click="revealInFinder(contextMenu.item)"
      >
        <IconFolderOpen class="size-4 shrink-0" stroke-width="1.75" />
        {{ t("menubar.revealInFinder") }}
      </button>

      <div class="mx-2 my-[5px] h-px bg-sep" role="separator" />

      <button
        type="button"
        role="menuitem"
        class="flex h-6 w-full items-center gap-2 rounded-md px-2 text-danger hover:bg-sidebar hover:text-rail-fg"
        @click="deleteCapture(contextMenu.item)"
      >
        <IconTrash class="size-4 shrink-0" stroke-width="1.75" />
        {{ t("history.deleteCapture") }}
      </button>
    </div>
  </div>
</template>
