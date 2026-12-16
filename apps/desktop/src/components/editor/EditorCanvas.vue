<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { IconPhoto } from "@tabler/icons-vue";
import type {
  KonvaNode,
  KonvaStageRef,
  KonvaTransformerRef,
} from "../../lib/editor/konva";
import type {
  Annotation,
  DisplayLayout,
  DraftAnnotation,
  TextEditorState,
  Tool,
} from "../../lib/editor/types";
import {
  getHighlightOpacity,
  getSourcePointer,
  normalizeRect,
} from "../../lib/editor/utils";
import type { PointerPosition } from "../../lib/editor/utils";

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
  hasCapture: boolean;
  imageLoadError: string | null;
}>();

const emit = defineEmits<{
  stageMouseDown: [event: { target: KonvaNode }];
  stageMouseMove: [event: { target: KonvaNode }];
  stageMouseUp: [];
  imagePointerDown: [pos: PointerPosition];
  selectAnnotation: [id: string | null];
  dragEnd: [id: string, node: KonvaNode];
  transformEnd: [id: string, node: KonvaNode];
  openTextEditor: [id: string];
}>();

const stageRef = ref<KonvaStageRef | null>(null);
const annotationLayerRef = ref<{ getNode: () => AnnotationLayerNode | null } | null>(
  null,
);
const transformerRef = ref<KonvaTransformerRef | null>(null);

type AnnotationLayerNode = {
  toDataURL: (config: {
    pixelRatio: number;
    x: number;
    y: number;
    width: number;
    height: number;
  }) => string;
  batchDraw: () => void;
};

const blurImages = ref<Map<string, HTMLImageElement>>(new Map());
/** Bumps when a blur mosaic finishes loading so Konva re-renders the image node. */
const blurImageVersion = ref(0);

const stageCursor = computed(() => {
  switch (props.activeTool) {
    case "select":
      return "default";
    case "text":
      return "text";
    case "crop":
      return "crosshair";
    default:
      return "crosshair";
  }
});

/**
 * Annotations live in full-image coordinates. After a crop, the group shifts so the kept
 * area sits where the visible image is, which keeps geometry stable across re-crops.
 */
const groupOrigin = computed(() => ({
  x: props.layout.offsetX - props.layout.sourceX * props.layout.scale,
  y: props.layout.offsetY - props.layout.sourceY * props.layout.scale,
}));

/**
 * The preview `<img>` shows the whole capture, scaled and shifted inside the cropped frame.
 * Scaling it to the frame size instead would squash the image whenever a crop is active.
 */
const previewImageStyle = computed(() => {
  const natural = props.konvaImage;
  const fullWidth = (natural?.naturalWidth || props.layout.sourceX + props.layout.imageWidth) *
    props.layout.scale;
  const fullHeight = (natural?.naturalHeight || props.layout.sourceY + props.layout.imageHeight) *
    props.layout.scale;
  return {
    width: `${fullWidth}px`,
    height: `${fullHeight}px`,
    transform: `translate(${-props.layout.sourceX * props.layout.scale}px, ${-props.layout.sourceY * props.layout.scale}px)`,
    transformOrigin: "top left",
  };
});

const arrows = computed(() =>
  props.annotations.filter((item) => item.tool === "arrow"),
);
const rects = computed(() =>
  props.annotations.filter((item) => item.tool === "rect"),
);
const highlights = computed(() =>
  props.annotations.filter((item) => item.tool === "highlight"),
);
const pens = computed(() =>
  props.annotations.filter((item) => item.tool === "pen"),
);
const texts = computed(() =>
  props.annotations.filter((item) => item.tool === "text"),
);
const blurs = computed(() =>
  props.annotations.filter((item) => item.tool === "blur"),
);
const steps = computed(() =>
  props.annotations.filter((item) => item.tool === "step"),
);

function isDraggable(id: string) {
  return props.activeTool === "select" && props.textEditor?.annotationId !== id;
}

function shapeListening() {
  return true;
}

const imageHitListening = computed(() => props.activeTool !== "select");

function onImageHitMouseDown(event: { target: KonvaNode }) {
  const stage = event.target.getStage();
  const pointer = stage.getPointerPosition();
  if (!pointer) return;

  // Full-image coordinates: text placed after a crop must land where the click was.
  const pos = getSourcePointer(pointer.x, pointer.y, props.layout);
  if (!pos) return;

  emit("imagePointerDown", pos);
}

function cacheBlurImage(id: string, dataUrl: string): HTMLImageElement {
  const existing = blurImages.value.get(id);
  if (existing?.dataset.dataUrl === dataUrl) return existing;

  const img = new Image();
  img.dataset.dataUrl = dataUrl;
  img.onload = () => {
    blurImageVersion.value += 1;
  };
  img.src = dataUrl;
  blurImages.value.set(id, img);
  if (img.complete) {
    blurImageVersion.value += 1;
  }
  return img;
}

function getBlurImage(annotation: Annotation): HTMLImageElement | null {
  // Depend on version so template re-evaluates after async decode.
  void blurImageVersion.value;
  if (!annotation.blurImageDataUrl) return null;
  return cacheBlurImage(annotation.id, annotation.blurImageDataUrl);
}

watch(
  () => props.annotations.filter((a) => a.tool === "blur"),
  (blurAnnotations) => {
    const ids = new Set(blurAnnotations.map((a) => a.id));
    for (const id of blurImages.value.keys()) {
      if (!ids.has(id)) blurImages.value.delete(id);
    }
    for (const annotation of blurAnnotations) {
      if (annotation.blurImageDataUrl) {
        cacheBlurImage(annotation.id, annotation.blurImageDataUrl);
      }
    }
  },
  { deep: true },
);

function updateTransformer() {
  const transformer = transformerRef.value?.getNode() as {
    nodes: (nodes: KonvaNode[]) => void;
    resizeEnabled: (value: boolean) => void;
    rotateEnabled: (value: boolean) => void;
    enabledAnchors: (anchors: string[]) => void;
    getLayer: () => { batchDraw: () => void } | null;
  } | undefined;
  const stage = stageRef.value?.getStage();
  if (!transformer || !stage) return;

  if (!props.selectedId) {
    transformer.nodes([]);
    transformer.getLayer()?.batchDraw();
    return;
  }

  const selected = props.annotations.find((a) => a.id === props.selectedId);
  const nonResizable = selected?.tool === "pen" || selected?.tool === "step";
  if (!selected || nonResizable) {
    transformer.nodes([]);
    transformer.getLayer()?.batchDraw();
    return;
  }

  const node = stage.findOne(`#${props.selectedId}`);
  if (!node) {
    transformer.nodes([]);
    transformer.getLayer()?.batchDraw();
    return;
  }

  const resizeEnabled = selected.tool !== "text" && selected.tool !== "step";
  transformer.resizeEnabled(resizeEnabled);
  transformer.rotateEnabled(false);
  transformer.enabledAnchors(
    resizeEnabled
      ? [
          "top-left",
          "top-right",
          "bottom-left",
          "bottom-right",
          "middle-left",
          "middle-right",
          "top-center",
          "bottom-center",
        ]
      : [],
  );

  transformer.nodes([node]);
  transformer.getLayer()?.batchDraw();
}

watch(
  () => [props.selectedId, props.annotations, props.activeTool],
  () => {
    requestAnimationFrame(updateTransformer);
  },
  { deep: true },
);

watch(
  () => props.imagePreviewSrc,
  (src) => {
    if (!src) return;
    requestAnimationFrame(() => {
      const layer = annotationLayerRef.value?.getNode();
      layer?.batchDraw();
    });
  },
);

function onShapeClick(id: string, event: { cancelBubble: boolean }) {
  if (props.activeTool !== "select") return;
  event.cancelBubble = true;
  emit("selectAnnotation", id);
}

function getStage() {
  return stageRef.value?.getStage() ?? null;
}

function getAnnotationLayer() {
  return annotationLayerRef.value?.getNode() ?? null;
}

defineExpose({
  getStage,
  getAnnotationLayer,
  stageRef,
});
</script>

<template>
  <div class="editor-canvas relative h-full min-h-0 overflow-hidden">
    <div
      v-if="imagePreviewSrc"
      class="pointer-events-none absolute overflow-hidden rounded-[3px] shadow-[0_0_0_.5px_var(--editor-frame),0_12px_40px_rgba(0,0,0,0.3),0_2px_6px_rgba(0,0,0,0.15)]"
      :style="{
        left: `${layout.offsetX}px`,
        top: `${layout.offsetY}px`,
        width: `${layout.displayW}px`,
        height: `${layout.displayH}px`,
      }"
    >
      <img
        class="select-none object-fill"
        :style="previewImageStyle"
        :src="imagePreviewSrc"
        draggable="false"
        alt=""
      />
    </div>

    <v-stage
      v-if="imagePreviewSrc && layout.stageWidth > 0"
      ref="stageRef"
      class="absolute inset-0"
      :style="{ cursor: stageCursor }"
      :config="{
        width: layout.stageWidth,
        height: layout.stageHeight,
      }"
      @mousedown="emit('stageMouseDown', $event)"
      @mousemove="emit('stageMouseMove', $event)"
      @mouseup="emit('stageMouseUp')"
    >
      <v-layer ref="annotationLayerRef">
        <v-group
          :config="{
            x: groupOrigin.x,
            y: groupOrigin.y,
            scaleX: layout.scale,
            scaleY: layout.scale,
          }"
        >
          <v-rect
            :config="{
              x: layout.sourceX,
              y: layout.sourceY,
              width: layout.imageWidth,
              height: layout.imageHeight,
              fill: 'transparent',
              listening: imageHitListening,
            }"
            @mousedown="onImageHitMouseDown"
          />

          <v-image
            v-for="item in blurs"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              image: getBlurImage(item),
              x: normalizeRect(item.x, item.y, item.width, item.height).x,
              y: normalizeRect(item.x, item.y, item.width, item.height).y,
              width: normalizeRect(item.x, item.y, item.width, item.height).width,
              height: normalizeRect(item.x, item.y, item.width, item.height).height,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
            @transformend="emit('transformEnd', item.id, $event.target)"
          />

          <v-rect
            v-for="item in highlights"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              x: normalizeRect(item.x, item.y, item.width, item.height).x,
              y: normalizeRect(item.x, item.y, item.width, item.height).y,
              width: normalizeRect(item.x, item.y, item.width, item.height).width,
              height: normalizeRect(item.x, item.y, item.width, item.height).height,
              fill: item.fill ?? item.stroke,
              opacity: getHighlightOpacity(),
              stroke: item.stroke,
              strokeWidth: 1,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
            @transformend="emit('transformEnd', item.id, $event.target)"
          />

          <v-line
            v-for="item in pens"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              points: item.points,
              stroke: item.stroke,
              strokeWidth: item.strokeWidth,
              tension: 0.5,
              lineCap: 'round',
              lineJoin: 'round',
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
          />

          <v-arrow
            v-for="item in arrows"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              points: item.points,
              stroke: item.stroke,
              strokeWidth: item.strokeWidth,
              pointerLength: 10,
              pointerWidth: 10,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
            @transformend="emit('transformEnd', item.id, $event.target)"
          />

          <v-rect
            v-for="item in rects"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              x: normalizeRect(item.x, item.y, item.width, item.height).x,
              y: normalizeRect(item.x, item.y, item.width, item.height).y,
              width: normalizeRect(item.x, item.y, item.width, item.height).width,
              height: normalizeRect(item.x, item.y, item.width, item.height).height,
              stroke: item.stroke,
              strokeWidth: item.strokeWidth,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
            @transformend="emit('transformEnd', item.id, $event.target)"
          />

          <v-group
            v-for="item in steps"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              x: item.x,
              y: item.y,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dragend="emit('dragEnd', item.id, $event.target)"
          >
            <v-circle
              :config="{
                x: 0,
                y: 0,
                radius: item.width / 2,
                fill: item.fill ?? item.stroke,
                stroke: '#FFFFFF',
                strokeWidth: Math.max(1.5, item.width * 0.06),
                shadowColor: '#000000',
                shadowBlur: 6,
                shadowOpacity: 0.35,
                shadowOffset: { x: 0, y: 1 },
              }"
            />
            <v-text
              :config="{
                x: -item.width / 2,
                y: -item.width / 2,
                width: item.width,
                height: item.width,
                text: String(item.step ?? 1),
                fontSize: item.width * 0.52,
                fontStyle: 'bold',
                fill: '#FFFFFF',
                align: 'center',
                verticalAlign: 'middle',
                listening: false,
              }"
            />
          </v-group>

          <v-text
            v-for="item in texts"
            :key="item.id"
            :config="{
              id: item.id,
              name: item.id,
              x: item.x,
              y: item.y,
              text: item.text || ' ',
              fontSize: item.fontSize,
              fill: item.stroke,
              visible: textEditor?.annotationId !== item.id,
              shadowColor: '#000000',
              shadowBlur: 6,
              shadowOffset: { x: 1, y: 1 },
              shadowOpacity: 0.85,
              draggable: isDraggable(item.id),
              listening: shapeListening(),
            }"
            @click="onShapeClick(item.id, $event)"
            @dblclick="emit('openTextEditor', item.id)"
            @dragend="emit('dragEnd', item.id, $event.target)"
          />

          <v-arrow
            v-if="draft?.tool === 'arrow'"
            :config="{
              points: draft.points,
              stroke: draft.stroke,
              strokeWidth: draft.strokeWidth,
              pointerLength: 10,
              pointerWidth: 10,
            }"
          />
          <v-rect
            v-if="
              draft &&
              (draft.tool === 'rect' ||
                draft.tool === 'highlight' ||
                draft.tool === 'blur' ||
                draft.tool === 'crop')
            "
            :config="{
              x: normalizeRect(draft.x, draft.y, draft.width, draft.height).x,
              y: normalizeRect(draft.x, draft.y, draft.width, draft.height).y,
              width: normalizeRect(draft.x, draft.y, draft.width, draft.height).width,
              height: normalizeRect(draft.x, draft.y, draft.width, draft.height).height,
              stroke: draft.stroke,
              strokeWidth: draft.strokeWidth,
              fill:
                draft.tool === 'highlight'
                  ? draft.fill ?? draft.stroke
                  : undefined,
              opacity: draft.tool === 'highlight' ? getHighlightOpacity() : 1,
              dash:
                draft.tool === 'blur' || draft.tool === 'crop'
                  ? [6, 4]
                  : undefined,
            }"
          />
          <v-line
            v-if="draft?.tool === 'pen'"
            :config="{
              points: draft.points,
              stroke: draft.stroke,
              strokeWidth: draft.strokeWidth,
              tension: 0.5,
              lineCap: 'round',
              lineJoin: 'round',
            }"
          />
        </v-group>

        <v-transformer
          ref="transformerRef"
          :config="{
            borderStroke: '#1F4E79',
            borderStrokeWidth: 1.5,
            anchorStroke: '#1F4E79',
            anchorFill: '#FFFFFF',
            anchorSize: 8,
            anchorCornerRadius: 2,
            rotateEnabled: false,
            padding: 2,
          }"
        />
      </v-layer>
    </v-stage>

    <p
      v-if="imageLoadError"
      class="absolute inset-0 flex items-center justify-center px-6 text-center text-body text-danger"
      role="alert"
    >
      {{ imageLoadError }}
    </p>
    <div
      v-else-if="!imagePreviewSrc && hasCapture"
      class="absolute inset-0 flex flex-col items-center justify-center gap-2 text-fg-muted"
    >
      <span
        class="size-5 animate-spin rounded-full border-2 border-sep border-t-fg-muted"
        aria-hidden="true"
      />
      <p class="text-body">{{ t("editor.loadingImage") }}</p>
    </div>
    <div
      v-else-if="!hasCapture"
      class="absolute inset-0 flex flex-col items-center justify-center gap-1 px-6 text-center"
    >
      <IconPhoto class="size-10 text-fg-tertiary" stroke-width="1.25" aria-hidden="true" />
      <p class="mt-2 text-title3 font-semibold text-fg">{{ t("editor.empty") }}</p>
    </div>
  </div>
</template>

<style scoped>
.editor-canvas {
  --editor-frame: rgb(20 24 28 / 0.28);
  background-color: var(--color-content);
}

:global(html.theme-light) .editor-canvas {
  --editor-frame: rgb(20 24 28 / 0.16);
}

@media (prefers-color-scheme: light) {
  :global(html.theme-auto) .editor-canvas {
    --editor-frame: rgb(20 24 28 / 0.16);
  }
}
</style>
