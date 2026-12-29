<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { DisplayLayout, ImageRect } from "../../lib/editor/types";
import type { PointerPosition } from "../../lib/editor/utils";
import {
  lineRange,
  mergeRanges,
  nearestWord,
  rangeBetween,
  wordAt,
  wordStrips,
  type PlacedWord,
  type WordRange,
} from "../../lib/editor/text-selection";

/** Marks the text found in the capture and lets the user pick some of it. */
const props = defineProps<{
  words: PlacedWord[];
  layout: DisplayLayout;
}>();

const picked = defineModel<WordRange[]>({ required: true });

const { t } = useI18n();

/** Screen points the pointer moves before a click is a drag. */
const DRAG_START = 3;

const root = ref<HTMLElement | null>(null);

const found = computed(() => wordStrips(props.words));
const marked = computed(() =>
  picked.value.flatMap(({ start, end }) => wordStrips(props.words.slice(start, end + 1))),
);

/** The image that was read is the visible one, already cropped. */
const frameStyle = computed(() => ({
  left: `${props.layout.offsetX}px`,
  top: `${props.layout.offsetY}px`,
  width: `${props.layout.displayW}px`,
  height: `${props.layout.displayH}px`,
}));

function stripStyle(strip: ImageRect) {
  const { imageWidth, imageHeight } = props.layout;
  return {
    left: `${(strip.x / imageWidth) * 100}%`,
    top: `${(strip.y / imageHeight) * 100}%`,
    width: `${(strip.width / imageWidth) * 100}%`,
    height: `${(strip.height / imageHeight) * 100}%`,
  };
}

function imagePoint(event: MouseEvent): PointerPosition {
  const box = root.value!.getBoundingClientRect();
  const { offsetX, offsetY, scale } = props.layout;
  return {
    x: (event.clientX - box.left - offsetX) / scale,
    y: (event.clientY - box.top - offsetY) / scale,
  };
}

interface Drag {
  anchor: number;
  /** What was picked before and stays. */
  kept: WordRange[];
  from: { x: number; y: number };
  moved: boolean;
}
let drag: Drag | null = null;

const overText = ref(false);

function onPress(event: MouseEvent) {
  if (event.button !== 0) return;
  endDrag();
  const at = imagePoint(event);
  const under = wordAt(props.words, at);
  const kept = event.metaKey ? picked.value : [];

  if (under >= 0 && event.detail >= 2) {
    const range = event.detail === 2 ? rangeBetween(under, under) : lineRange(props.words, under);
    picked.value = mergeRanges([...kept, range]);
    return;
  }

  picked.value =
    under >= 0 && event.metaKey ? mergeRanges([...kept, rangeBetween(under, under)]) : kept;
  drag = {
    anchor: nearestWord(props.words, at),
    kept,
    from: { x: event.clientX, y: event.clientY },
    moved: false,
  };
  // The drag goes on outside the layer, and the button may come up there.
  window.addEventListener("mousemove", onDrag);
  window.addEventListener("mouseup", endDrag);
}

function onHover(event: MouseEvent) {
  overText.value = wordAt(props.words, imagePoint(event)) >= 0;
}

function onDrag(event: MouseEvent) {
  if (!drag || drag.anchor < 0) return;
  drag.moved ||=
    Math.hypot(event.clientX - drag.from.x, event.clientY - drag.from.y) >= DRAG_START;
  if (!drag.moved) return;
  const range = rangeBetween(drag.anchor, nearestWord(props.words, imagePoint(event)));
  picked.value = mergeRanges([...drag.kept, range]);
}

function endDrag() {
  drag = null;
  window.removeEventListener("mousemove", onDrag);
  window.removeEventListener("mouseup", endDrag);
}

onUnmounted(endDrag);
</script>

<template>
  <div
    ref="root"
    class="absolute inset-0 overflow-hidden"
    :class="overText ? 'cursor-text' : 'cursor-default'"
    role="group"
    :aria-label="t('editor.textMode.hint')"
    @mousedown.prevent="onPress"
    @mousemove="onHover"
  >
    <div class="pointer-events-none absolute" :style="frameStyle" aria-hidden="true">
      <div
        v-for="(strip, index) in found"
        :key="index"
        class="found absolute rounded-[3px]"
        data-test="found-text"
        :style="stripStyle(strip)"
      />
      <div
        v-for="(strip, index) in marked"
        :key="index"
        class="marked absolute rounded-[3px]"
        data-test="picked-text"
        :style="stripStyle(strip)"
      />
    </div>
  </div>
</template>

<style scoped>
/* Over a capture, which can be light or dark whatever the appearance of the app. */
.found {
  background: rgb(242 200 75 / 0.26);
  box-shadow: 0 0 0 1px rgb(200 150 20 / 0.55);
}

.marked {
  background: rgb(40 120 230 / 0.42);
}
</style>
