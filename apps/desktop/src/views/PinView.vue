<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IconMinus, IconPlus, IconX } from "@tabler/icons-vue";
import {
  dragFactor,
  opposite,
  PIN_HANDLES,
  stepScale,
  type Handle,
  type Size,
} from "../lib/pin-size";
import { closePinWindow, resizePin, takeKeyboard } from "../lib/tauri";

type Hold = readonly [number, number];

/** The buttons are there, and stay under the pointer while the pin changes. */
const TOP_RIGHT: Hold = [1, 0];
const CENTER: Hold = [0.5, 0.5];
/** Narrower pins only have room for the close button, and then for − and + without the size. */
const MIN_WIDTH_FOR_BUTTONS = 106;
const MIN_WIDTH_FOR_PERCENT = 160;

/** Safari's pinch events, which TypeScript does not know. */
type PinchEvent = Event & { scale: number };

const { t } = useI18n();
const route = useRoute();
const pinWindow = getCurrentWindow();

function queryValue(name: string) {
  const raw = route.query[name];
  const value = Array.isArray(raw) ? raw[0] : raw;
  return typeof value === "string" && value ? value : null;
}

const source = computed(() => queryValue("src"));
const imageSrc = computed(() => (source.value ? convertFileSrc(source.value) : ""));

/** The size it was pinned at, which is its 100 %. */
const original: Size = {
  width: Number(queryValue("width")) || window.innerWidth,
  height: Number(queryValue("height")) || window.innerHeight,
};
const scale = ref(1);
const windowWidth = ref(window.innerWidth);

const pointerOver = ref(false);
const hasKeyboard = ref(document.hasFocus());
const showsSize = computed(
  () => (pointerOver.value || hasKeyboard.value) && windowWidth.value >= MIN_WIDTH_FOR_BUTTONS,
);

async function close() {
  await closePinWindow(pinWindow.label);
}

async function resizeTo(value: number, hold: Hold, keepOnScreen = true) {
  scale.value = await resizePin(original.width, original.height, value, hold, keepOnScreen);
}

function step(direction: 1 | -1, hold = TOP_RIGHT) {
  void resizeTo(stepScale(scale.value, direction), hold);
}

// Pointers and pinches move more often than the screen is drawn.
let next: Parameters<typeof resizeTo> | null = null;
let frame: number | null = null;

function resizeSoon(...size: Parameters<typeof resizeTo>) {
  next = size;
  frame ??= requestAnimationFrame(() => {
    frame = null;
    if (next) void resizeTo(...next);
    next = null;
  });
}

let drag: { handle: Handle; scale: number; x: number; y: number } | null = null;

function startResize(event: PointerEvent, handle: Handle) {
  if (event.button !== 0) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  drag = {
    handle,
    scale: scale.value,
    // On the screen, because the window moves under the pointer.
    x: event.screenX,
    y: event.screenY,
  };
}

function moveResize(event: PointerEvent) {
  if (!drag) return;
  const start = { width: original.width * drag.scale, height: original.height * drag.scale };
  const factor = dragFactor(start, drag.handle, event.screenX - drag.x, event.screenY - drag.y);
  // The side that is held must not move, even with the pin partly off the screen.
  resizeSoon(drag.scale * factor, opposite(drag.handle), false);
}

function endResize() {
  drag = null;
}

let pinchStart = 1;

function onPinchStart(event: Event) {
  event.preventDefault();
  pinchStart = scale.value;
}

function onPinch(event: Event) {
  event.preventDefault();
  resizeSoon(pinchStart * (event as PinchEvent).scale, CENTER);
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    void close();
    return;
  }
  if (event.ctrlKey || event.altKey) return;
  if (event.key === "+" || event.key === "=") step(1, CENTER);
  else if (event.key === "-") step(-1, CENTER);
  else if (event.key === "0") void resizeTo(1, CENTER);
  else return;
  event.preventDefault();
}

function onResize() {
  windowWidth.value = window.innerWidth;
}

function onFocus() {
  hasKeyboard.value = true;
}

function onBlur() {
  hasKeyboard.value = false;
}

let stopWatchingPointer: Promise<() => void> | null = null;

onMounted(() => {
  document.documentElement.classList.add("pin-mode");
  window.addEventListener("keydown", onKeyDown);
  // Captured: Tauri stops the event on drag regions before it gets back here.
  window.addEventListener("mousedown", takeKeyboard, true);
  window.addEventListener("resize", onResize);
  window.addEventListener("focus", onFocus);
  window.addEventListener("blur", onBlur);
  window.addEventListener("gesturestart", onPinchStart);
  window.addEventListener("gesturechange", onPinch);
  // Not `:hover`, which only works while the pin has the keyboard.
  stopWatchingPointer = pinWindow.listen<boolean>("pin-pointer", ({ payload }) => {
    pointerOver.value = payload;
  });
});

onUnmounted(() => {
  document.documentElement.classList.remove("pin-mode");
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("mousedown", takeKeyboard, true);
  window.removeEventListener("resize", onResize);
  window.removeEventListener("focus", onFocus);
  window.removeEventListener("blur", onBlur);
  window.removeEventListener("gesturestart", onPinchStart);
  window.removeEventListener("gesturechange", onPinch);
  if (frame !== null) cancelAnimationFrame(frame);
  void stopWatchingPointer?.then((stop) => stop());
});
</script>

<template>
  <div class="pin-surface relative h-full w-full overflow-hidden">
    <img
      v-if="imageSrc"
      :src="imageSrc"
      alt=""
      data-tauri-drag-region
      class="h-full w-full object-contain"
      draggable="false"
    />
    <div
      v-for="handle in PIN_HANDLES"
      :key="`${handle.x},${handle.y}`"
      class="pin-handle"
      :data-x="handle.x"
      :data-y="handle.y"
      aria-hidden="true"
      @pointerdown="startResize($event, handle)"
      @pointermove="moveResize"
      @pointerup="endResize"
      @pointercancel="endResize"
    />
    <div class="absolute right-1.5 top-1.5 flex items-center gap-1.5">
      <div v-if="showsSize" class="pin-control flex h-7 items-center rounded-full" data-test="size">
        <button
          type="button"
          class="flex size-7 items-center justify-center rounded-full hover:bg-white/20"
          :aria-label="t('pin.smaller')"
          :title="t('pin.smaller')"
          data-test="smaller"
          @click="step(-1)"
        >
          <IconMinus class="size-4" stroke-width="2" aria-hidden="true" />
        </button>
        <button
          v-if="windowWidth >= MIN_WIDTH_FOR_PERCENT"
          type="button"
          class="h-7 min-w-11 rounded-full px-1 text-center text-subhead font-semibold tabular-nums hover:bg-white/20"
          :aria-label="t('pin.originalSize')"
          :title="t('pin.originalSize')"
          data-test="original"
          @click="resizeTo(1, TOP_RIGHT)"
        >
          {{ Math.round(scale * 100) }}%
        </button>
        <button
          type="button"
          class="flex size-7 items-center justify-center rounded-full hover:bg-white/20"
          :aria-label="t('pin.larger')"
          :title="t('pin.larger')"
          data-test="larger"
          @click="step(1)"
        >
          <IconPlus class="size-4" stroke-width="2" aria-hidden="true" />
        </button>
      </div>
      <button
        type="button"
        class="pin-control flex size-7 items-center justify-center rounded-full hover:bg-[#d23b2f]"
        :aria-label="t('pin.close')"
        :title="t('pin.close')"
        data-test="close"
        @click="close"
      >
        <IconX class="size-4" stroke-width="2.5" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.pin-surface {
  border-radius: 12px;
}

/* The edge of a light capture on a light page, drawn over the picture. */
.pin-surface::after {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 0 0 1px rgb(20 24 28 / 0.22);
  content: "";
  pointer-events: none;
}

.pin-surface img {
  -webkit-user-drag: none;
  user-select: none;
}

/* The same in both appearances: what is behind is a capture, not the app. The light ring
   separates it from a dark one. */
.pin-control {
  background-color: #14181c;
  box-shadow: 0 0 0 1.5px rgb(247 246 242 / 0.85);
  color: #f7f6f2;
  user-select: none;
}

.pin-control :focus-visible,
.pin-control:focus-visible {
  outline-color: #f7f6f2;
  outline-offset: -4px;
}

.pin-handle {
  position: absolute;
  touch-action: none;
}

.pin-handle[data-x="0"] {
  right: 0;
  left: 0;
  height: 8px;
  cursor: ns-resize;
}

.pin-handle[data-y="0"] {
  top: 0;
  bottom: 0;
  width: 8px;
  cursor: ew-resize;
}

.pin-handle:not([data-x="0"], [data-y="0"]) {
  width: 20px;
  height: 20px;
  cursor: nwse-resize;
}

.pin-handle[data-x="1"][data-y="-1"],
.pin-handle[data-x="-1"][data-y="1"] {
  cursor: nesw-resize;
}

.pin-handle[data-x="-1"] {
  left: 0;
}

.pin-handle[data-x="1"] {
  right: 0;
}

.pin-handle[data-y="-1"] {
  top: 0;
}

.pin-handle[data-y="1"] {
  bottom: 0;
}
</style>
