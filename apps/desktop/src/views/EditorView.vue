<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { emit } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useRoute, useRouter } from "vue-router";
import EditorCanvas from "../components/editor/EditorCanvas.vue";
import EditorStyleBar from "../components/editor/EditorStyleBar.vue";
import EditorToolbar from "../components/editor/EditorToolbar.vue";
import EditorToolRail from "../components/editor/EditorToolRail.vue";
import TextAnnotationEditor from "../components/editor/TextAnnotationEditor.vue";
import { useEditorHistory } from "../composables/useEditorHistory";
import { useEditorLayout } from "../composables/useEditorLayout";
import { useEditorEvents } from "../composables/useEditorEvents";
import { useEditorLifecycle } from "../composables/useEditorLifecycle";
import { useEditorShortcuts } from "../composables/useEditorShortcuts";
import { createObscuredRegionDataUrl } from "../lib/editor/blur";
import { isCaptureSessionReady } from "../lib/editor/capture-session";
import type { KonvaNode } from "../lib/editor/konva";
import type {
  BlurMode,
  DraftAnnotation,
  EditorStyle,
  TextEditorState,
  Tool,
} from "../lib/editor/types";
import { DEFAULT_EDITOR_STYLE, STEP_BADGE_SIZE } from "../lib/editor/types";
import {
  appendTextAnnotation,
  createTextEditorState,
  updateTextEditorState,
} from "../lib/editor/text-editor";
import {
  applyAnnotationDragEnd,
  clampRectToImage,
  createAnnotation,
  isAnnotationTooSmall,
  isCropLargeEnough,
  nextStepNumber,
  normalizeRect,
  offsetPoints,
  renumberSteps,
  scaleArrowPoints,
  type PointerPosition,
} from "../lib/editor/utils";
import { useCaptureStore } from "../stores/capture";
import { commitPendingText, compositeCaptureExport } from "../lib/editor-export";
import type { SavedCapture } from "../lib/tauri";
import {
  exitCaptureEditor,
  isCaptureSurfaceLabel,
} from "../lib/editor-window";
import {
  clearPendingCapture,
  copyImageToClipboard,
  copyTextToClipboard,
  discardCapture,
  encodePngToJpeg,
  estimateImageSizes,
  extractText,
  ocrSupported,
  pinCaptureData,
  saveImageToDisk,
  takePendingCapture,
} from "../lib/tauri";

const { t } = useI18n();
const captureStore = useCaptureStore();
const route = useRoute();
const router = useRouter();
const canvasHost = ref<HTMLElement | null>(null);
const canvasRef = ref<InstanceType<typeof EditorCanvas> | null>(null);

const activeTool = ref<Tool>("arrow");
const editorStyle = ref<EditorStyle>({ ...DEFAULT_EDITOR_STYLE });
const selectedId = ref<string | null>(null);
const drawing = ref(false);
const draft = ref<DraftAnnotation | null>(null);
const textEditor = ref<TextEditorState | null>(null);
const actionBusy = ref(false);
const actionError = ref<string | null>(null);
const textBusy = ref(false);
const ocrAvailable = ref(true);
const editorNotice = ref<string | null>(null);
let noticeTimer: ReturnType<typeof setTimeout> | null = null;
const compressExport = ref(false);
const exportPngBytes = ref<number | null>(null);
const exportJpegBytes = ref<number | null>(null);
const sizesBusy = ref(false);
let sizesEstimateTimer: ReturnType<typeof setTimeout> | null = null;
let sizesEstimateToken = 0;

const FULLSCREEN_LAYOUT_DELAY_MS = 150;

function isEphemeralCapturePath(filePath: string): boolean {
  return /[/\\]captures[/\\]capture-/.test(filePath);
}

// ── Composables (ORDER MATTERS) ───────────────────────────────────────────────
const {
  annotations,
  crop,
  history,
  canUndo,
  canRedo,
  pushHistory,
  undo,
  redo,
  resetHistory,
  initHistory,
} = useEditorHistory();

// 1. Lifecycle first — produces imageNatural (scheduleMeasureHost is captured by closure; safe
//    because onLoaded fires asynchronously, after measureHost is assigned below)
const lifecycle = useEditorLifecycle({ onLoaded: () => scheduleMeasureHost() });
const { konvaImage, imagePreviewSrc, imageNatural, imageLoadError } = lifecycle;

// 2. Layout second — consumes imageNatural and the current crop
const { displayLayout, sourceRect, measureHost } = useEditorLayout(
  canvasHost,
  imageNatural,
  computed(() => captureStore.current?.width),
  computed(() => captureStore.current?.height),
  crop,
);

function scheduleMeasureHost() {
  measureHost();
  requestAnimationFrame(() => {
    measureHost();
    requestAnimationFrame(measureHost);
  });
  window.setTimeout(measureHost, FULLSCREEN_LAYOUT_DELAY_MS);
}

// 3. Events third — consumes measureHost from layout
const events = useEditorEvents({
  canvasHost,
  measureHost,
  onCaptureComplete: (capture) => void applyIncomingCapture(capture),
  onEditorPresented: () => scheduleMeasureHost(),
});

const editingAnnotation = computed(() =>
  textEditor.value
    ? annotations.value.find((item) => item.id === textEditor.value?.annotationId)
    : undefined,
);

const selectedAnnotationTool = computed(() => {
  if (!selectedId.value) return null;
  return annotations.value.find((item) => item.id === selectedId.value)?.tool ?? null;
});

watch(
  () => captureStore.current,
  (capture) => {
    void lifecycle.loadCapture(capture);
  },
  { immediate: true },
);

function findAnnotation(id: string) {
  return annotations.value.find((item) => item.id === id);
}

function applyStyleToSelection() {
  if (!selectedId.value) return;
  const annotation = findAnnotation(selectedId.value);
  if (!annotation) return;

  annotation.stroke = editorStyle.value.stroke;
  annotation.strokeWidth = editorStyle.value.strokeWidth;
  if (annotation.tool === "text") {
    annotation.fontSize = editorStyle.value.fontSize;
  }
  if (annotation.tool === "highlight") {
    annotation.fill = editorStyle.value.stroke;
  }
  if (annotation.tool === "step") {
    annotation.fill = editorStyle.value.stroke;
  }
  pushHistory();
}

function onStyleStroke(value: string) {
  editorStyle.value.stroke = value;
  applyStyleToSelection();
}

function onStyleStrokeWidth(value: number) {
  editorStyle.value.strokeWidth = value;
  applyStyleToSelection();
}

function onStyleFontSize(value: number) {
  editorStyle.value.fontSize = value;
  applyStyleToSelection();
}

function onStyleBlurMode(value: BlurMode) {
  editorStyle.value.blurMode = value;
}

function setTool(tool: Tool) {
  activeTool.value = tool;
  if (tool !== "select") {
    selectedId.value = null;
  }
}

async function openTextEditor(annotationId: string) {
  const annotation = findAnnotation(annotationId);
  if (!annotation || annotation.tool !== "text") return;

  textEditor.value = createTextEditorState(annotationId, annotation.text);
}

async function placeTextAt(pos: PointerPosition) {
  const { annotations: nextAnnotations, annotation } = appendTextAnnotation(
    annotations.value,
    pos,
    editorStyle.value,
  );
  annotations.value = nextAnnotations;
  await nextTick();
  await openTextEditor(annotation.id);
}

function onTextEditorUpdate(value: string) {
  textEditor.value = updateTextEditorState(textEditor.value, value);
}

async function onImagePointerDown(pos: PointerPosition) {
  if (textEditor.value) return;
  if (activeTool.value !== "text") return;
  await placeTextAt(pos);
}

function cancelTextEdit() {
  const editor = textEditor.value;
  if (!editor) return;

  const annotation = findAnnotation(editor.annotationId);
  if (annotation && annotation.text.trim() === "") {
    annotations.value = annotations.value.filter(
      (item) => item.id !== editor.annotationId,
    );
  }

  textEditor.value = null;
}

function commitTextEdit() {
  const editor = textEditor.value;
  if (!editor) return;

  const result = commitPendingText(editor, annotations.value);
  annotations.value = result.lines;
  if (result.historyChanged) {
    pushHistory();
  }

  textEditor.value = null;
}

function deleteSelected() {
  if (textEditor.value) return;
  if (!selectedId.value) return;

  annotations.value = renumberSteps(
    annotations.value.filter((item) => item.id !== selectedId.value),
  );
  selectedId.value = null;
  pushHistory();
}

function createDraftAt(pos: { x: number; y: number }): DraftAnnotation {
  const base = {
    points: [] as number[],
    x: pos.x,
    y: pos.y,
    width: 0,
    height: 0,
    stroke: editorStyle.value.stroke,
    strokeWidth: editorStyle.value.strokeWidth,
    fontSize: editorStyle.value.fontSize,
    fill: editorStyle.value.stroke,
  };

  if (activeTool.value === "arrow") {
    return {
      ...base,
      tool: "arrow",
      points: [pos.x, pos.y, pos.x, pos.y],
    };
  }

  if (activeTool.value === "pen") {
    return {
      ...base,
      tool: "pen",
      points: [pos.x, pos.y],
    };
  }

  return {
    ...base,
    tool: activeTool.value as DraftAnnotation["tool"],
  };
}

/** Drops a numbered badge, centred on the click. Steps are placed, not dragged out. */
function placeStep(pos: PointerPosition) {
  const size = STEP_BADGE_SIZE;
  annotations.value.push(
    createAnnotation(
      {
        tool: "step",
        x: pos.x,
        y: pos.y,
        width: size,
        height: size,
        step: nextStepNumber(annotations.value),
      },
      editorStyle.value,
    ),
  );
  pushHistory();
}

function onStageMouseDown(event: { target: KonvaNode }) {
  if (textEditor.value) return;

  if (activeTool.value === "text" && event.target.getClassName() === "Text") {
    const annotationId = event.target.name();
    if (annotationId) {
      void openTextEditor(annotationId);
      return;
    }
  }

  if (activeTool.value === "select") {
    const className = event.target.getClassName();
    const isShape = !["Stage", "Layer", "Group", "Image"].includes(className);
    if (!isShape) {
      selectedId.value = null;
    }
    return;
  }

  if (activeTool.value === "text") return;

  const pos = usePointerFromEvent(event.target);
  if (!pos) return;

  if (activeTool.value === "step") {
    placeStep(pos);
    return;
  }

  drawing.value = true;
  draft.value = createDraftAt(pos);
}

function usePointerFromEvent(target: KonvaNode) {
  const stage = target.getStage();
  const pointer = stage.getPointerPosition();
  if (!pointer) return null;
  const layout = displayLayout.value;
  const x = (pointer.x - layout.offsetX) / layout.scale;
  const y = (pointer.y - layout.offsetY) / layout.scale;
  if (x < 0 || y < 0 || x > layout.imageWidth || y > layout.imageHeight) {
    return null;
  }
  // Annotations are stored in full-image space; a crop only changes what is visible.
  return { x: x + layout.sourceX, y: y + layout.sourceY };
}

function onStageMouseMove(event: { target: KonvaNode }) {
  if (!drawing.value || !draft.value) return;
  const pos = usePointerFromEvent(event.target);
  if (!pos) return;

  if (draft.value.tool === "arrow") {
    draft.value.points = [
      draft.value.points[0],
      draft.value.points[1],
      pos.x,
      pos.y,
    ];
  } else if (draft.value.tool === "pen") {
    draft.value.points = [...draft.value.points, pos.x, pos.y];
  } else if (
    draft.value.tool === "rect" ||
    draft.value.tool === "highlight" ||
    draft.value.tool === "blur" ||
    draft.value.tool === "crop"
  ) {
    draft.value.width = pos.x - draft.value.x;
    draft.value.height = pos.y - draft.value.y;
  }
}

async function finalizeActiveDraft(): Promise<boolean> {
  if (!draft.value) return false;

  const currentDraft = draft.value;
  drawing.value = false;
  draft.value = null;

  if (isAnnotationTooSmall(currentDraft)) return false;

  if (currentDraft.tool === "crop") {
    return applyCrop(currentDraft);
  }

  if (currentDraft.tool === "blur" && konvaImage.value) {
    const dataUrl = await createObscuredRegionDataUrl(
      konvaImage.value,
      currentDraft.x,
      currentDraft.y,
      currentDraft.width,
      currentDraft.height,
      editorStyle.value.blurMode,
    );
    if (!dataUrl) return false;

    const rect = normalizeRect(
      currentDraft.x,
      currentDraft.y,
      currentDraft.width,
      currentDraft.height,
    );
    annotations.value.push(
      createAnnotation(
        {
          tool: "blur",
          x: rect.x,
          y: rect.y,
          width: rect.width,
          height: rect.height,
          blurImageDataUrl: dataUrl,
          blurMode: editorStyle.value.blurMode,
        },
        editorStyle.value,
      ),
    );
    pushHistory();
    return true;
  }

  if (
    currentDraft.tool === "rect" ||
    currentDraft.tool === "highlight"
  ) {
    const rect = normalizeRect(
      currentDraft.x,
      currentDraft.y,
      currentDraft.width,
      currentDraft.height,
    );
    annotations.value.push(
      createAnnotation(
        {
          ...currentDraft,
          x: rect.x,
          y: rect.y,
          width: rect.width,
          height: rect.height,
        },
        editorStyle.value,
      ),
    );
  } else {
    annotations.value.push(
      createAnnotation(currentDraft, editorStyle.value),
    );
  }
  pushHistory();
  return true;
}

async function onStageMouseUp() {
  if (!drawing.value || !draft.value) return;
  await finalizeActiveDraft();
}

/**
 * Applies a crop over whatever is currently visible.
 *
 * The draft rectangle is in full-image coordinates, so a crop on top of an earlier crop
 * compounds correctly instead of resetting to the original frame.
 */
function applyCrop(draftRect: {
  x: number;
  y: number;
  width: number;
  height: number;
}): boolean {
  const rect = normalizeRect(draftRect.x, draftRect.y, draftRect.width, draftRect.height);
  const clamped = clampRectToImage(rect, imageNatural.value.width || rect.x + rect.width, imageNatural.value.height || rect.y + rect.height);
  if (!isCropLargeEnough(clamped)) return false;

  crop.value = {
    x: Math.round(clamped.x),
    y: Math.round(clamped.y),
    width: Math.round(clamped.width),
    height: Math.round(clamped.height),
  };
  // Leave crop mode so the next click draws instead of cropping again.
  activeTool.value = "select";
  selectedId.value = null;
  pushHistory();
  scheduleMeasureHost();
  return true;
}

function resetCrop() {
  if (!crop.value) return;
  crop.value = null;
  pushHistory();
  scheduleMeasureHost();
}

async function prepareForExport() {
  if (textEditor.value) {
    const result = commitPendingText(textEditor.value, annotations.value);
    annotations.value = result.lines;
    if (result.historyChanged) {
      pushHistory();
    }
    textEditor.value = null;
  }

  if (draft.value) {
    await finalizeActiveDraft();
  }

  await nextTick();
}

function onDragEnd(id: string, node: KonvaNode) {
  const annotation = findAnnotation(id);
  if (!annotation) return;

  const { changed } = applyAnnotationDragEnd(
    annotation,
    node.x(),
    node.y(),
  );
  if (!changed) return;

  node.x(0);
  node.y(0);
  pushHistory();
}

function onTransformEnd(id: string, node: KonvaNode) {
  const annotation = findAnnotation(id);
  if (!annotation) return;

  const scaleX = node.scaleX();
  const scaleY = node.scaleY();
  const nodeX = node.x();
  const nodeY = node.y();

  if (annotation.tool === "arrow") {
    annotation.points = scaleArrowPoints(annotation.points, scaleX, scaleY);
    if (nodeX !== 0 || nodeY !== 0) {
      annotation.points = offsetPoints(annotation.points, nodeX, nodeY);
    }
  } else if (
    annotation.tool === "rect" ||
    annotation.tool === "highlight" ||
    annotation.tool === "blur"
  ) {
    annotation.x = nodeX;
    annotation.y = nodeY;
    annotation.width = node.width() * scaleX;
    annotation.height = node.height() * scaleY;
  }

  node.scaleX(1);
  node.scaleY(1);
  node.x(0);
  node.y(0);
  if (
    annotation.tool === "rect" ||
    annotation.tool === "highlight"
  ) {
    const rect = normalizeRect(
      annotation.x,
      annotation.y,
      annotation.width,
      annotation.height,
    );
    annotation.x = rect.x;
    annotation.y = rect.y;
    annotation.width = rect.width;
    annotation.height = rect.height;
  }

  pushHistory();
}

function onSelectAnnotation(id: string | null) {
  selectedId.value = id;
  if (!id) return;

  const annotation = findAnnotation(id);
  if (!annotation) return;

  editorStyle.value = {
    stroke: annotation.stroke,
    strokeWidth: annotation.strokeWidth,
    fontSize: annotation.fontSize,
    blurMode: annotation.blurMode ?? editorStyle.value.blurMode,
  };
}

async function exportPngBase64(): Promise<string> {
  const baseImage = konvaImage.value;
  const annotationLayer = canvasRef.value?.getAnnotationLayer() ?? null;
  if (!baseImage || !annotationLayer) {
    throw new Error(t("errors.imageNotReady"));
  }

  // `layout.imageWidth` is the visible (possibly cropped) size in image pixels, which is
  // exactly the native size the export should have.
  return compositeCaptureExport(
    baseImage,
    annotationLayer,
    displayLayout.value,
    displayLayout.value.imageWidth,
    displayLayout.value.imageHeight,
    sourceRect.value,
  );
}

async function refreshExportSizeEstimates() {
  if (!konvaImage.value || !canvasRef.value?.getAnnotationLayer()) {
    exportPngBytes.value = null;
    exportJpegBytes.value = null;
    return;
  }

  const token = ++sizesEstimateToken;
  sizesBusy.value = true;
  try {
    await prepareForExport();
    const png = await exportPngBase64();
    if (token !== sizesEstimateToken) return;
    const estimate = await estimateImageSizes(png);
    if (token !== sizesEstimateToken) return;
    exportPngBytes.value = estimate.pngBytes;
    exportJpegBytes.value = estimate.jpegBytes;
  } catch {
    if (token !== sizesEstimateToken) return;
    exportPngBytes.value = null;
    exportJpegBytes.value = null;
  } finally {
    if (token === sizesEstimateToken) {
      sizesBusy.value = false;
    }
  }
}

function scheduleExportSizeEstimates() {
  if (sizesEstimateTimer !== null) {
    clearTimeout(sizesEstimateTimer);
  }
  sizesEstimateTimer = setTimeout(() => {
    sizesEstimateTimer = null;
    void refreshExportSizeEstimates();
  }, 450);
}

function resetInteractionState() {
  textEditor.value = null;
  selectedId.value = null;
  drawing.value = false;
  draft.value = null;
  actionError.value = null;
}

async function applyIncomingCapture(capture: SavedCapture) {
  const sessionReady = isCaptureSessionReady({
    currentCaptureId: captureStore.current?.id ?? null,
    incomingCaptureId: capture.id,
    imagePreviewReady: !!imagePreviewSrc.value,
    historyEntries: history.value.length,
  });

  if (sessionReady) {
    await clearPendingCapture();
    scheduleMeasureHost();
    return;
  }

  resetInteractionState();
  resetHistory();
  captureStore.setCapture(capture);
  // Load the image explicitly instead of relying on the watcher:
  // this ensures incoming captures always render.
  await lifecycle.loadCapture(capture);
  initHistory();
  await clearPendingCapture();
  await nextTick();
  scheduleMeasureHost();
}

async function hydratePendingCapture() {
  const pending = await takePendingCapture();
  if (pending) {
    await applyIncomingCapture(pending);
  }
}

function isCaptureSurfaceWindow(label: string): boolean {
  return (
    isCaptureSurfaceLabel(label) &&
    (label === "editor" || route.path === "/editor")
  );
}

async function closeEditor() {
  const win = getCurrentWindow();
  if (win.label === "main") {
    await router.push("/history");
  }
  await exitCaptureEditor(win);
  await emit("editor-closed");
  resetInteractionState();
  resetHistory();
  captureStore.clear();
  await clearPendingCapture();
}

async function runEditorAction(action: "discard" | "save") {
  if (actionBusy.value || !konvaImage.value) return;

  actionBusy.value = true;
  actionError.value = null;

  try {
    await prepareForExport();
    const png = await exportPngBase64();
    const payload = compressExport.value
      ? await encodePngToJpeg(png)
      : png;
    await copyImageToClipboard(payload);

    const pending = captureStore.current;

    if (action === "save") {
      await saveImageToDisk(payload);
      if (pending?.id && pending.file_path && isEphemeralCapturePath(pending.file_path)) {
        await discardCapture(pending.id, pending.file_path);
      }
    } else if (pending?.id && pending.file_path) {
      await discardCapture(pending.id, pending.file_path);
    }

    await closeEditor();
  } catch (err) {
    actionError.value =
      err instanceof Error ? err.message : t("errors.completeActionFailed");
  } finally {
    actionBusy.value = false;
  }
}

function handleCopyAndDiscard() {
  void runEditorAction("discard");
}

function handleCopyAndSave() {
  void runEditorAction("save");
}

function showEditorNotice(message: string) {
  if (noticeTimer !== null) {
    clearTimeout(noticeTimer);
  }
  editorNotice.value = message;
  noticeTimer = setTimeout(() => {
    editorNotice.value = null;
    noticeTimer = null;
  }, 4000);
}

async function handleCopyText() {
  if (textBusy.value || actionBusy.value || !konvaImage.value) return;

  textBusy.value = true;
  actionError.value = null;
  try {
    await prepareForExport();
    const png = await exportPngBase64();
    const result = await extractText(png);

    if (!result.supported) {
      showEditorNotice(t("editor.ocrUnsupported"));
      return;
    }
    if (!result.text.trim()) {
      showEditorNotice(t("editor.ocrEmpty"));
      return;
    }

    await copyTextToClipboard(result.text);
    showEditorNotice(t("editor.ocrCopied"));
  } catch (err) {
    actionError.value =
      err instanceof Error ? err.message : t("errors.textRecognitionFailed");
  } finally {
    textBusy.value = false;
  }
}

async function handlePin() {
  if (actionBusy.value || !konvaImage.value) return;

  actionBusy.value = true;
  actionError.value = null;
  try {
    await prepareForExport();
    const png = await exportPngBase64();
    await pinCaptureData(png);
    // The pinned image is its own always-on-top window, so the editor can step aside.
    await closeEditor();
  } catch (err) {
    actionError.value =
      err instanceof Error ? err.message : t("errors.pinFailed");
  } finally {
    actionBusy.value = false;
  }
}

function handleUndo() {
  if (undo()) {
    textEditor.value = null;
    selectedId.value = null;
    // Undo can restore or remove a crop, which changes the visible area.
    scheduleMeasureHost();
  }
}

function handleRedo() {
  if (redo()) {
    textEditor.value = null;
    selectedId.value = null;
    scheduleMeasureHost();
  }
}

useEditorShortcuts({
  undo: handleUndo,
  redo: handleRedo,
  deleteSelected,
  deselect: () => {
    selectedId.value = null;
    if (textEditor.value) cancelTextEdit();
  },
  setTool,
  isTextEditing: () => textEditor.value !== null,
});

watch(
  [
    () => annotations.value.length,
    imagePreviewSrc,
    () => history.value.length,
    () => crop.value,
  ],
  () => {
    if (imagePreviewSrc.value) {
      scheduleExportSizeEstimates();
    }
  },
);

onMounted(async () => {
  const win = getCurrentWindow();
  if (isCaptureSurfaceWindow(win.label)) {
    await win.onCloseRequested(async (event) => {
      event.preventDefault();
      await closeEditor();
    });

    await hydratePendingCapture();

    await win.onFocusChanged(async ({ payload: focused }) => {
      if (!focused) return;
      await hydratePendingCapture();
      scheduleMeasureHost();
    });
  }

  measureHost();
  await events.setup();

  if (captureStore.current && history.value.length === 0) {
    initHistory();
  }

  if (imagePreviewSrc.value) {
    scheduleExportSizeEstimates();
  }

  try {
    ocrAvailable.value = await ocrSupported();
  } catch {
    ocrAvailable.value = false;
  }
});

onUnmounted(() => {
  if (sizesEstimateTimer !== null) {
    clearTimeout(sizesEstimateTimer);
    sizesEstimateTimer = null;
  }
  if (noticeTimer !== null) {
    clearTimeout(noticeTimer);
    noticeTimer = null;
  }
  sizesEstimateToken += 1;
  events.cleanup();
  lifecycle.cleanup();
});
</script>

<template>
  <div class="flex h-full min-h-0 w-full bg-content">
    <aside class="flex w-[188px] shrink-0 flex-col gap-4 overflow-y-auto bg-sidebar px-2 py-3 text-rail-fg">
      <EditorToolRail
        :active-tool="activeTool"
        :can-undo="canUndo"
        :can-redo="canRedo"
        @update:active-tool="setTool"
        @undo="handleUndo"
        @redo="handleRedo"
      />
      <EditorStyleBar
        :style="editorStyle"
        :active-tool="activeTool"
        :selected-tool="selectedAnnotationTool"
        @update:stroke="onStyleStroke"
        @update:stroke-width="onStyleStrokeWidth"
        @update:font-size="onStyleFontSize"
        @update:blur-mode="onStyleBlurMode"
      />
    </aside>

    <div class="flex min-w-0 flex-1 flex-col">
    <EditorToolbar
      :action-busy="actionBusy"
      :action-error="actionError"
      :can-export="!!imagePreviewSrc"
      :image-width="displayLayout.imageWidth"
      :image-height="displayLayout.imageHeight"
      :zoom-percent="displayLayout.zoomPercent"
      :has-capture="!!captureStore.current"
      :compress="compressExport"
      :png-bytes="exportPngBytes"
      :jpeg-bytes="exportJpegBytes"
      :sizes-busy="sizesBusy"
      :text-busy="textBusy"
      :ocr-supported="ocrAvailable"
      :notice="editorNotice"
      :is-cropped="crop !== null"
      @update:compress="compressExport = $event"
      @copy-and-discard="handleCopyAndDiscard"
      @copy-and-save="handleCopyAndSave"
      @copy-text="handleCopyText"
      @pin="handlePin"
      @reset-crop="resetCrop"
    />

    <div ref="canvasHost" class="relative min-h-0 h-full">
      <EditorCanvas
        ref="canvasRef"
        :image-preview-src="imagePreviewSrc"
        :konva-image="konvaImage"
        :layout="displayLayout"
        :annotations="annotations"
        :draft="draft"
        :active-tool="activeTool"
        :selected-id="selectedId"
        :text-editor="textEditor"
        :has-capture="!!captureStore.current"
        :image-load-error="imageLoadError"
        @stage-mouse-down="onStageMouseDown"
        @stage-mouse-move="onStageMouseMove"
        @stage-mouse-up="onStageMouseUp"
        @image-pointer-down="onImagePointerDown"
        @select-annotation="onSelectAnnotation"
        @drag-end="onDragEnd"
        @transform-end="onTransformEnd"
        @open-text-editor="openTextEditor"
      />

      <div
        v-if="textEditor && editingAnnotation && imagePreviewSrc"
        class="pointer-events-none absolute inset-0 z-30"
      >
        <TextAnnotationEditor
          :editor="textEditor"
          :annotation="editingAnnotation"
          :layout="displayLayout"
          @update="onTextEditorUpdate"
          @commit="commitTextEdit"
          @cancel="cancelTextEdit"
        />
      </div>
    </div>
    </div>
  </div>
</template>
