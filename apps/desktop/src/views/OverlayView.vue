<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  clearPendingRegionTool,
  closeRegionSelector,
  completeAreaCapture,
  completeRegionTool,
  pendingRegionTool,
  requestOverlayPreview,
} from "../lib/tauri";
import type { Region } from "@better-screenshoot/shared-types";
import { translateAppError } from "../i18n/resolveError";
import type { AppErrorPayload } from "../i18n/resolveError";

interface OverlayPreview {
  preview_path: string;
  width: number;
  height: number;
  source_width: number;
  source_height: number;
  display_id: number;
  scale_factor: number;
}

type RegionTool = "" | "scroll" | "gif";

const { t } = useI18n();
const preview = ref<OverlayPreview | null>(null);
const loading = ref(true);
const error = ref<string | null>(null);
const viewport = ref({ width: window.innerWidth, height: window.innerHeight });
const start = ref<{ x: number; y: number } | null>(null);
const current = ref<{ x: number; y: number } | null>(null);
const dragging = ref(false);
const tool = ref<RegionTool>("");

const selection = computed(() => {
  if (!start.value || !current.value) return null;
  const x = Math.min(start.value.x, current.value.x);
  const y = Math.min(start.value.y, current.value.y);
  const width = Math.abs(current.value.x - start.value.x);
  const height = Math.abs(current.value.y - start.value.y);
  return { x, y, width, height };
});

const dimPanels = computed(() => {
  if (!selection.value) return null;
  const { x, y, width, height } = selection.value;
  const vw = viewport.value.width;
  const vh = viewport.value.height;
  return {
    top: { top: 0, left: 0, width: vw, height: y },
    bottom: { top: y + height, left: 0, width: vw, height: vh - y - height },
    left: { top: y, left: 0, width: x, height },
    right: { top: y, left: x + width, width: vw - x - width, height },
  };
});

const selectionStyle = computed(() => {
  if (!selection.value) return {};
  const { x, y, width, height } = selection.value;
  return {
    left: `${x}px`,
    top: `${y}px`,
    width: `${width}px`,
    height: `${height}px`,
  };
});

const sizeLabel = computed(() => {
  if (!selection.value || !preview.value || selection.value.width < 2) return "";
  const scaleX = preview.value.source_width / viewport.value.width;
  const scaleY = preview.value.source_height / viewport.value.height;
  const w = Math.round(selection.value.width * scaleX);
  const h = Math.round(selection.value.height * scaleY);
  return `${w} × ${h}`;
});

const hint = computed(() => {
  if (tool.value === "scroll") return t("overlay.hintScroll");
  if (tool.value === "gif") return t("overlay.hintGif");
  return t("overlay.hint");
});

function panelStyle(panel: { top: number; left: number; width: number; height: number }) {
  return {
    top: `${panel.top}px`,
    left: `${panel.left}px`,
    width: `${Math.max(panel.width, 0)}px`,
    height: `${Math.max(panel.height, 0)}px`,
  };
}

function toImageRegion(sel: { x: number; y: number; width: number; height: number }): Region {
  if (!preview.value) {
    return { x: 0, y: 0, width: 0, height: 0 };
  }
  const scaleX = preview.value.source_width / viewport.value.width;
  const scaleY = preview.value.source_height / viewport.value.height;
  return {
    x: Math.round(sel.x * scaleX),
    y: Math.round(sel.y * scaleY),
    width: Math.round(sel.width * scaleX),
    height: Math.round(sel.height * scaleY),
  };
}

function onPreviewImageLoad() {
  loading.value = false;
}

function onPreviewImageError() {
  error.value = t("errors.loadPreviewFailed");
  loading.value = false;
}

function onPointerDown(event: PointerEvent) {
  if (!preview.value || loading.value) return;
  dragging.value = true;
  start.value = { x: event.clientX, y: event.clientY };
  current.value = { x: event.clientX, y: event.clientY };
}

function onPointerMove(event: PointerEvent) {
  if (!dragging.value) return;
  current.value = { x: event.clientX, y: event.clientY };
}

async function onPointerUp() {
  if (!dragging.value || !selection.value || !preview.value) {
    dragging.value = false;
    return;
  }

  dragging.value = false;
  const { width, height } = selection.value;
  if (width < 6 || height < 6) {
    await closeOverlay();
    return;
  }

  const region = toImageRegion(selection.value);
  const displayId = preview.value.display_id;

  try {
    if (tool.value === "scroll" || tool.value === "gif") {
      // The tool runs after the overlay leaves the screen, so it can capture clean frames.
      await closeOverlay({ keepTool: true });
      await completeRegionTool(displayId, region);
      return;
    }
    await completeAreaCapture(displayId, region);
  } catch (err) {
    error.value =
      err instanceof Error
        ? translateAppError(t, err.message)
        : t("errors.completeCaptureFailed");
  } finally {
    if (!error.value) {
      await closeOverlay();
    }
  }
}

async function closeOverlay(options: { keepTool?: boolean } = {}) {
  if (!options.keepTool && tool.value) {
    await clearPendingRegionTool();
    tool.value = "";
  }
  await closeRegionSelector();
  preview.value = null;
  start.value = null;
  current.value = null;
  loading.value = true;
  error.value = null;
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    void closeOverlay();
  }
}

function updateViewport() {
  viewport.value = { width: window.innerWidth, height: window.innerHeight };
}

let unlisteners: UnlistenFn[] = [];
let previewInFlight = false;

async function loadPreview() {
  if (previewInFlight) return;
  previewInFlight = true;
  try {
    await requestOverlayPreview();
  } catch (err) {
    error.value =
      err instanceof Error
        ? translateAppError(t, err.message)
        : t("errors.loadPreviewFailed");
    loading.value = false;
  } finally {
    previewInFlight = false;
  }
}

onMounted(async () => {
  document.documentElement.classList.add("overlay-mode");
  updateViewport();
  window.addEventListener("resize", updateViewport);

  unlisteners = await Promise.all([
    listen("overlay-show", () => {
      loading.value = true;
      error.value = null;
      preview.value = null;
      start.value = null;
      current.value = null;
      dragging.value = false;
      void loadPreview();
    }),
    listen<OverlayPreview>("overlay-preview", async (event) => {
      preview.value = event.payload;
      loading.value = true;
      tool.value = ((await pendingRegionTool()) || "") as RegionTool;
    }),
    listen<string | AppErrorPayload>("overlay-error", (event) => {
      error.value = translateAppError(t, event.payload);
      loading.value = false;
    }),
  ]);

  await getCurrentWindow().setFocus();
  // Covers a cold webview: `overlay-show` fires before this component ever mounts.
  void loadPreview();
});

onUnmounted(() => {
  document.documentElement.classList.remove("overlay-mode");
  window.removeEventListener("resize", updateViewport);
  unlisteners.forEach((unlisten) => unlisten());
});
</script>

<template>
  <div
    class="fixed inset-0 cursor-crosshair select-none overflow-hidden bg-transparent"
    role="application"
    :aria-label="t('overlay.regionSelector')"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @keydown="onKeyDown"
    tabindex="0"
  >
    <img
      v-if="preview"
      :src="convertFileSrc(preview.preview_path)"
      alt=""
      class="pointer-events-none absolute inset-0 h-full w-full object-fill"
      draggable="false"
      @load="onPreviewImageLoad"
      @error="onPreviewImageError"
    />

    <template v-if="selection && dimPanels">
      <div
        v-for="(panel, key) in dimPanels"
        :key="key"
        class="pointer-events-none absolute bg-black/45"
        :style="panelStyle(panel)"
      />
    </template>

    <div
      v-if="selection && selection.width > 0 && selection.height > 0"
      class="pointer-events-none absolute outline outline-2 outline-[#E8B931]"
      :style="selectionStyle"
    >
      <span
        class="absolute -top-8 left-1/2 -translate-x-1/2 whitespace-nowrap rounded-md bg-[#E8B931] px-2 py-1 text-caption font-semibold tabular-nums text-[#14181C]"
      >
        {{ sizeLabel }}
      </span>
      <span class="absolute -left-[4px] -top-[4px] size-2 bg-[#E8B931]" />
      <span class="absolute -right-[4px] -top-[4px] size-2 bg-[#E8B931]" />
      <span class="absolute -bottom-[4px] -left-[4px] size-2 bg-[#E8B931]" />
      <span class="absolute -bottom-[4px] -right-[4px] size-2 bg-[#E8B931]" />
    </div>

    <div
      v-if="loading"
      class="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/30"
    >
      <p class="flex items-center gap-2 rounded-lg bg-[#1F4E79] px-4 py-2 text-body text-[#F7F6F2]">
        <span class="size-3.5 animate-spin rounded-full border-2 border-white/25 border-t-white" aria-hidden="true" />
        {{ t("overlay.preparing") }}
      </p>
    </div>

    <p
      v-if="error"
      class="pointer-events-none absolute inset-x-0 top-8 mx-auto max-w-md rounded-xl bg-[#D23B2F] px-4 py-3 text-center text-body text-white"
    >
      {{ error }}
    </p>

    <p
      v-if="!loading && preview && !error"
      class="pointer-events-none fixed bottom-8 left-1/2 -translate-x-1/2 rounded-lg bg-[#1F4E79] px-4 py-2 text-body font-medium text-[#F7F6F2]"
    >
      {{ hint }}
    </p>
  </div>
</template>
