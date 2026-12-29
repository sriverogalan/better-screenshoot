<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  cancelRegionSelector,
  completeRegionSelection,
  regionSelectorState,
  type PickableWindow,
  type RegionSelectorState,
} from "../lib/tauri";
import { normalizeRect, type PointerPosition } from "../lib/editor/utils";

/** A smaller drag is a click that moved a little. */
const MIN_SIDE = 12;

const { t } = useI18n();
const state = ref<RegionSelectorState | null>(null);
const start = ref<PointerPosition | null>(null);
const end = ref<PointerPosition | null>(null);

/** The window under the pointer. A click picks it, a drag picks a region instead. */
const hovered = ref<PickableWindow | null>(null);

const dragged = computed(() => {
  if (!start.value || !end.value) return null;
  const { x, y } = start.value;
  return normalizeRect(x, y, end.value.x - x, end.value.y - y);
});

const isClick = computed(
  () => !dragged.value || dragged.value.width < MIN_SIDE || dragged.value.height < MIN_SIDE,
);

const selection = computed(() => {
  if (!isClick.value || !hovered.value) return dragged.value;
  const units = unitsPerPixel();
  const { x, y, width, height } = hovered.value;
  return { x: x / units, y: y / units, width: width / units, height: height / units };
});

function windowAt(point: PointerPosition): PickableWindow | null {
  const units = unitsPerPixel();
  const [x, y] = [point.x * units, point.y * units];
  const found = state.value?.windows.find(
    (area) => x >= area.x && x < area.x + area.width && y >= area.y && y < area.y + area.height,
  );
  return found ?? null;
}

/** Screen units per CSS pixel: 1 on macOS, the scale factor where screens use pixels. */
function unitsPerPixel(): number {
  return state.value ? state.value.display.width / window.innerWidth : 1;
}

/** Rows of the window above the top of the screen, there to catch a press on its very edge. */
function rowsAboveScreen(): number {
  if (!state.value) return 0;
  return Math.max(0, window.innerHeight - state.value.display.height / unitsPerPixel());
}

const sizeLabel = computed(() => {
  if (!selection.value || !state.value) return "";
  const ratio = window.devicePixelRatio || 1;
  const { width, height } = selection.value;
  return `${Math.round(width * ratio)} × ${Math.round(height * ratio)}`;
});

const hint = computed(() => {
  if (state.value?.tool === "scroll") return t("overlay.hintScroll");
  if (state.value?.tool === "gif") return t("overlay.hintGif");
  return t("overlay.hint");
});

/** Without a state nothing is painted, so an overlay on its way out dims nothing. */
function reset(next: RegionSelectorState | null) {
  state.value = next;
  start.value = null;
  end.value = null;
  hovered.value = null;
}

function at(event: PointerEvent): PointerPosition {
  const above = rowsAboveScreen();
  return {
    x: Math.min(Math.max(event.clientX, 0), window.innerWidth),
    y: Math.min(Math.max(event.clientY - above, 0), window.innerHeight - above),
  };
}

function onPointerDown(event: PointerEvent) {
  if (event.button !== 0) {
    cancel();
    return;
  }
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  start.value = at(event);
  end.value = start.value;
  hovered.value = windowAt(start.value);
}

function onPointerMove(event: PointerEvent) {
  if (start.value) end.value = at(event);
  else hovered.value = windowAt(at(event));
}

function onPointerUp(event: PointerEvent) {
  if (!start.value || !state.value) return;
  end.value = at(event);
  if (isClick.value && !hovered.value) {
    start.value = null;
    end.value = null;
    return;
  }
  const picked = isClick.value ? hovered.value : null;
  const { x, y, width, height } = selection.value!;

  const units = unitsPerPixel();
  const { tool, display } = state.value;
  reset(null);
  const region = {
    x: Math.round(x * units),
    y: Math.round(y * units),
    width: Math.round(width * units),
    height: Math.round(height * units),
  };
  void completeRegionSelection(tool, display.id, region, picked?.pid ?? null);
}

function cancel() {
  reset(null);
  void cancelRegionSelector();
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") cancel();
}

let unlisten: UnlistenFn | undefined;

onMounted(async () => {
  document.documentElement.classList.add("overlay-mode");
  window.addEventListener("keydown", onKeyDown);
  unlisten = await listen<RegionSelectorState>("overlay-show", (event) => {
    // It also comes when the mouse moves to another screen.
    reset(event.payload);
  });
  reset(await regionSelectorState());
});

onUnmounted(() => {
  document.documentElement.classList.remove("overlay-mode");
  window.removeEventListener("keydown", onKeyDown);
  unlisten?.();
});
</script>

<template>
  <div
    class="fixed inset-0 cursor-crosshair select-none overflow-hidden"
    :class="state && !selection ? 'bg-black/30' : undefined"
    role="application"
    :aria-label="t('overlay.regionSelector')"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @contextmenu.prevent
  >
    <div
      v-if="selection"
      class="pointer-events-none absolute outline outline-2 outline-[#E8B931]"
      :style="{
        left: `${selection.x}px`,
        top: `${selection.y + rowsAboveScreen()}px`,
        width: `${selection.width}px`,
        height: `${selection.height}px`,
        boxShadow: '0 0 0 9999px rgb(0 0 0 / 0.45)',
      }"
    >
      <span
        class="absolute left-1/2 -translate-x-1/2 whitespace-nowrap rounded-md bg-[#E8B931] px-2 py-1 text-caption font-semibold tabular-nums text-[#14181C]"
        :class="selection.y > 36 ? '-top-8' : 'top-2'"
      >
        {{ sizeLabel }}
      </span>
    </div>

    <p
      v-if="state && !start"
      class="pointer-events-none fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-xl bg-[#14181C]/90 px-5 py-3 text-title3 font-medium text-[#F7F6F2]"
    >
      {{ hint }}
    </p>
  </div>
</template>
