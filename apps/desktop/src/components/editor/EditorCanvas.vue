<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef, watch } from "vue";
import { useI18n } from "vue-i18n";
import type {
  KonvaLayer,
  KonvaNode,
  KonvaStage,
  KonvaTransformer,
} from "../../lib/editor/konva";
import type {
  Annotation,
  DisplayLayout,
  DraftAnnotation,
  TextEditorState,
  Tool,
} from "../../lib/editor/types";
import {
  HIGHLIGHT_OPACITY,
  TEXT_FONT_FAMILY,
  TEXT_FONT_WEIGHT,
  TEXT_HALO_RATIO,
  TEXT_LINE_HEIGHT,
} from "../../lib/editor/types";
import { createObscuredRegion } from "../../lib/editor/blur";
import {
  isLightColor,
  normalizeRect,
  textHaloColor,
  type PointerPosition,
} from "../../lib/editor/utils";
import type { CanvasMouseEvent } from "../../composables/useAnnotationEditing";

const { t } = useI18n();

const props = defineProps<{
  imagePreviewSrc: string | null;
  konvaImage: HTMLImageElement | null;
  layout: DisplayLayout;
  annotations: Annotation[];
  draft: DraftAnnotation | null;
  activeTool: Tool;
  selectedId: string | null;
  textEditor: TextEditorState | null;
  imageLoadError: string | null;
}>();

const emit = defineEmits<{
  press: [event: CanvasMouseEvent];
  click: [event: CanvasMouseEvent];
  select: [id: string];
  dragEnd: [id: string, node: KonvaNode];
  transformEnd: [id: string, node: KonvaNode];
  openTextEditor: [id: string];
  moveArrowEnd: [id: string, end: 0 | 1, at: PointerPosition, done: boolean];
}>();

/** Extra area around thin shapes that still counts as clicking on them, in points. */
const HIT_MARGIN = 14;

const stageRef = ref<{ getStage: () => KonvaStage } | null>(null);
const layerRef = ref<{ getNode: () => KonvaLayer } | null>(null);
const transformerRef = ref<{ getNode: () => KonvaTransformer } | null>(null);
const hoveringShape = ref(false);
const hoveringArrowEnd = ref(false);
// A shape that goes away under the pointer never says that the pointer left.
watch(
  () => [props.activeTool, props.annotations.length, props.selectedId],
  () => (hoveringArrowEnd.value = false),
);
watch(
  () => props.annotations.length,
  () => (hoveringShape.value = false),
);

const cursor = computed(() => {
  if (props.activeTool === "text") return "text";
  if (props.activeTool !== "select") return "crosshair";
  if (hoveringArrowEnd.value) return "grab";
  return hoveringShape.value ? "move" : "default";
});

/** Annotations live in full-image pixels; this group puts them over the visible area. */
const groupConfig = computed(() => ({
  x: props.layout.offsetX - props.layout.sourceX * props.layout.scale,
  y: props.layout.offsetY - props.layout.sourceY * props.layout.scale,
  scaleX: props.layout.scale,
  scaleY: props.layout.scale,
}));

/** What falls outside a crop is not part of the image any more. */
const clipConfig = computed(() => ({
  clipX: props.layout.sourceX,
  clipY: props.layout.sourceY,
  clipWidth: props.layout.imageWidth,
  clipHeight: props.layout.imageHeight,
}));

/** The whole capture, shifted inside the frame so only the cropped area shows. */
const imageStyle = computed(() => {
  const { scale, sourceX, sourceY } = props.layout;
  return {
    width: `${(props.konvaImage?.naturalWidth ?? 0) * scale}px`,
    height: `${(props.konvaImage?.naturalHeight ?? 0) * scale}px`,
    transform: `translate(${-sourceX * scale}px, ${-sourceY * scale}px)`,
  };
});

/** Hidden areas go under everything else, in the order they were drawn. */
const ordered = computed(() => [
  ...props.annotations.filter((item) => item.tool === "blur"),
  ...props.annotations.filter((item) => item.tool !== "blur"),
]);

const selected = computed(() =>
  props.annotations.find((item) => item.id === props.selectedId),
);

const cropDraftStyle = computed(() => {
  if (props.draft?.tool !== "crop") return null;
  const { x, y, width, height } = props.draft;
  const rect = normalizeRect(x, y, width, height);
  const { scale } = props.layout;
  return {
    left: `${groupConfig.value.x + rect.x * scale}px`,
    top: `${groupConfig.value.y + rect.y * scale}px`,
    width: `${rect.width * scale}px`,
    height: `${rect.height * scale}px`,
  };
});

// ── Shapes ─────────────────────────────────────────────────────────────────────

function common(item: Annotation) {
  return {
    id: item.id,
    name: item.id,
    draggable: props.activeTool === "select" && props.textEditor?.annotationId !== item.id,
    hitStrokeWidth: Math.max(item.strokeWidth, HIT_MARGIN / props.layout.scale),
  };
}

function box(item: Annotation | DraftAnnotation) {
  return normalizeRect(item.x, item.y, item.width, item.height);
}

function rectConfig(item: Annotation | DraftAnnotation) {
  return {
    ...box(item),
    stroke: item.stroke,
    strokeWidth: item.strokeWidth,
    cornerRadius: item.strokeWidth,
  };
}

function highlightConfig(item: Annotation | DraftAnnotation) {
  return { ...box(item), fill: item.fill ?? item.stroke, opacity: HIGHLIGHT_OPACITY };
}

function penConfig(item: Annotation | DraftAnnotation) {
  return {
    points: item.points,
    stroke: item.stroke,
    strokeWidth: item.strokeWidth,
    tension: 0.4,
    lineCap: "round",
    lineJoin: "round",
  };
}

function arrowConfig(item: Annotation | DraftAnnotation) {
  const [x1, y1, x2, y2] = item.points;
  // A thick arrow that is short would be all head, and longer than it was drawn.
  const head = Math.min(item.strokeWidth * 4, Math.hypot(x2 - x1, y2 - y1) * 0.7);
  return {
    points: item.points,
    stroke: item.stroke,
    fill: item.stroke,
    strokeWidth: item.strokeWidth,
    pointerLength: head,
    pointerWidth: head * 0.9,
    lineCap: "round",
    lineJoin: "round",
  };
}

function textConfig(item: Annotation) {
  return {
    x: item.x,
    y: item.y,
    text: item.text,
    fontSize: item.fontSize,
    fontFamily: TEXT_FONT_FAMILY,
    fontStyle: TEXT_FONT_WEIGHT,
    lineHeight: TEXT_LINE_HEIGHT,
    fill: item.stroke,
    stroke: textHaloColor(item.stroke),
    strokeWidth: item.fontSize * TEXT_HALO_RATIO,
    fillAfterStrokeEnabled: true,
    lineJoin: "round",
    // The text box is on top of it while it is being edited.
    visible: props.textEditor?.annotationId !== item.id,
  };
}

const obscured = new Map<string, { key: string; canvas: HTMLCanvasElement | null }>();

/** The hidden version of the area a blur covers now, remade whenever it moves. */
function blurConfig(item: Annotation) {
  const rect = box(item);
  const key = JSON.stringify([rect, item.blurMode, item.blurCell, props.imagePreviewSrc]);
  let entry = obscured.get(item.id);
  if (entry?.key !== key && props.konvaImage) {
    const { x, y, width, height } = rect;
    entry = {
      key,
      canvas: createObscuredRegion(
        props.konvaImage,
        x,
        y,
        width,
        height,
        item.blurMode,
        item.blurCell,
      ),
    };
    obscured.set(item.id, entry);
  }
  return { ...rect, image: entry?.canvas ?? undefined };
}

watch(
  () => props.imagePreviewSrc,
  () => obscured.clear(),
);

// ── Selection handles ──────────────────────────────────────────────────────────

const resizable = computed(
  () => !!selected.value && ["rect", "highlight", "blur"].includes(selected.value.tool),
);

async function updateTransformer() {
  await nextTick();
  const transformer = transformerRef.value?.getNode();
  if (!transformer) return;
  const node =
    selected.value && selected.value.tool !== "arrow"
      ? stageRef.value?.getStage().findOne(`#${selected.value.id}`)
      : null;
  transformer.nodes(node ? [node] : []);
}

watch(() => [props.selectedId, props.annotations.length], updateTransformer);

/** Turns the stretch into a real size, so the stroke keeps its width while resizing. */
function onTransform(node: KonvaNode) {
  node.width(Math.max(node.width() * node.scaleX(), 1));
  node.height(Math.max(node.height() * node.scaleY(), 1));
  node.scaleX(1);
  node.scaleY(1);
}

function handlePosition(node: KonvaNode): PointerPosition {
  return { x: node.x(), y: node.y() };
}

function onShapePress(id: string, event: CanvasMouseEvent) {
  if (props.activeTool === "select" && event.evt.button === 0) emit("select", id);
}

const fontReady = shallowRef(false);
onMounted(async () => {
  // Canvas text does not redraw by itself when its font arrives.
  await document.fonts?.load(`${TEXT_FONT_WEIGHT} 20px ${TEXT_FONT_FAMILY}`).catch(() => []);
  fontReady.value = true;
  layerRef.value?.getNode().batchDraw();
});

defineExpose({
  getAnnotationLayer: () => layerRef.value?.getNode() ?? null,
});
</script>

<template>
  <div class="relative h-full min-h-0 overflow-hidden bg-content" :style="{ cursor }">
    <div
      v-if="imagePreviewSrc"
      class="canvas-frame pointer-events-none absolute overflow-hidden"
      :style="{
        left: `${layout.offsetX}px`,
        top: `${layout.offsetY}px`,
        width: `${layout.displayW}px`,
        height: `${layout.displayH}px`,
      }"
    >
      <img
        class="max-w-none origin-top-left select-none"
        :style="imageStyle"
        :src="imagePreviewSrc"
        draggable="false"
        alt=""
      />
    </div>

    <v-stage
      v-if="imagePreviewSrc"
      ref="stageRef"
      class="absolute inset-0"
      :config="{ width: layout.stageWidth, height: layout.stageHeight }"
      @mousedown="emit('press', $event)"
      @click="emit('click', $event)"
    >
      <v-layer ref="layerRef">
        <v-group :config="{ ...groupConfig, ...clipConfig }">
          <template v-for="item in ordered" :key="item.id">
            <v-image
              v-if="item.tool === 'blur'"
              :config="{ ...common(item), ...blurConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
              @transform="onTransform($event.target)"
              @transformend="emit('transformEnd', item.id, $event.target)"
            />
            <v-rect
              v-else-if="item.tool === 'highlight'"
              :config="{ ...common(item), ...highlightConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
              @transform="onTransform($event.target)"
              @transformend="emit('transformEnd', item.id, $event.target)"
            />
            <v-rect
              v-else-if="item.tool === 'rect'"
              :config="{ ...common(item), ...rectConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
              @transform="onTransform($event.target)"
              @transformend="emit('transformEnd', item.id, $event.target)"
            />
            <v-line
              v-else-if="item.tool === 'pen'"
              :config="{ ...common(item), ...penConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
            />
            <v-arrow
              v-else-if="item.tool === 'arrow'"
              :config="{ ...common(item), ...arrowConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
            />
            <v-text
              v-else-if="item.tool === 'text'"
              :config="{ ...common(item), ...textConfig(item) }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dblclick="emit('openTextEditor', item.id)"
              @dragend="emit('dragEnd', item.id, $event.target)"
            />
            <v-group
              v-else-if="item.tool === 'step'"
              :config="{ ...common(item), x: item.x, y: item.y }"
              @mousedown="onShapePress(item.id, $event)"
              @mouseenter="hoveringShape = true"
              @mouseleave="hoveringShape = false"
              @dragend="emit('dragEnd', item.id, $event.target)"
            >
              <v-circle
                :config="{
                  radius: item.width / 2,
                  fill: item.fill ?? item.stroke,
                  stroke: textHaloColor(item.fill ?? item.stroke),
                  strokeWidth: item.width * 0.07,
                }"
              />
              <v-text
                :config="{
                  x: -item.width / 2,
                  y: -item.width / 2,
                  width: item.width,
                  height: item.width * 1.04,
                  text: String(item.step ?? 1),
                  fontFamily: TEXT_FONT_FAMILY,
                  fontSize: item.width * 0.54,
                  fontStyle: '700',
                  fill: isLightColor(item.fill ?? item.stroke) ? '#14181C' : '#FFFFFF',
                  align: 'center',
                  verticalAlign: 'middle',
                  listening: false,
                }"
              />
            </v-group>
          </template>

          <v-arrow v-if="draft?.tool === 'arrow'" :config="arrowConfig(draft)" />
          <v-line v-else-if="draft?.tool === 'pen'" :config="penConfig(draft)" />
          <v-rect v-else-if="draft?.tool === 'rect'" :config="rectConfig(draft)" />
          <v-rect v-else-if="draft?.tool === 'highlight'" :config="highlightConfig(draft)" />
          <v-rect
            v-else-if="draft?.tool === 'blur'"
            :config="{
              ...box(draft),
              fill: 'rgba(20, 24, 28, 0.35)',
              stroke: '#E8B931',
              strokeWidth: 1.5 / layout.scale,
              dash: [6 / layout.scale, 4 / layout.scale],
            }"
          />
        </v-group>
      </v-layer>

      <!-- Handles go in their own layer: the other one is exported as it is. -->
      <v-layer>
        <v-transformer
          ref="transformerRef"
          :config="{
            borderStroke: '#1F4E79',
            borderStrokeWidth: 1.5,
            anchorStroke: '#1F4E79',
            anchorFill: '#FFFFFF',
            anchorSize: 10,
            anchorCornerRadius: 5,
            resizeEnabled: resizable,
            rotateEnabled: false,
            keepRatio: false,
            flipEnabled: false,
            ignoreStroke: true,
            padding: 3,
          }"
        />
        <v-group v-if="selected?.tool === 'arrow'" :config="groupConfig">
          <v-circle
            v-for="end in [0, 1] as const"
            :key="end"
            :config="{
              x: selected.points[end * 2],
              y: selected.points[end * 2 + 1],
              radius: 6 / layout.scale,
              fill: '#FFFFFF',
              stroke: '#1F4E79',
              strokeWidth: 1.5 / layout.scale,
              hitStrokeWidth: HIT_MARGIN / layout.scale,
              name: 'arrow-end',
              draggable: true,
            }"
            @mouseenter="hoveringArrowEnd = true"
            @mouseleave="hoveringArrowEnd = false"
            @dragmove="
              emit('moveArrowEnd', selected.id, end, handlePosition($event.target), false)
            "
            @dragend="
              emit('moveArrowEnd', selected.id, end, handlePosition($event.target), true)
            "
          />
        </v-group>
      </v-layer>
    </v-stage>

    <div
      v-if="cropDraftStyle"
      class="pointer-events-none absolute outline outline-2 outline-[#E8B931]"
      style="box-shadow: 0 0 0 9999px rgb(20 24 28 / 0.55)"
      :style="cropDraftStyle"
    />

    <p
      v-if="imageLoadError"
      class="absolute inset-0 flex items-center justify-center px-6 text-center text-body text-danger"
      role="alert"
    >
      {{ imageLoadError }}
    </p>
    <div
      v-else-if="!imagePreviewSrc"
      class="absolute inset-0 flex flex-col items-center justify-center gap-2 text-fg-muted"
    >
      <span
        class="size-5 animate-spin rounded-full border-2 border-sep border-t-fg-muted"
        aria-hidden="true"
      />
      <p class="text-body">{{ t("editor.loadingImage") }}</p>
    </div>
  </div>
</template>

<style scoped>
.canvas-frame {
  box-shadow:
    0 0 0 0.5px var(--color-sep),
    0 10px 30px rgb(8 16 28 / 0.28);
}
</style>
