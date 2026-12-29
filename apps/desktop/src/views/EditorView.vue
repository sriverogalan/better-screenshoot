<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import EditorCanvas from "../components/editor/EditorCanvas.vue";
import EditorStyleBar from "../components/editor/EditorStyleBar.vue";
import EditorToolbar from "../components/editor/EditorToolbar.vue";
import EditorToolRail from "../components/editor/EditorToolRail.vue";
import TextAnnotationEditor from "../components/editor/TextAnnotationEditor.vue";
import TextSelectionLayer from "../components/editor/TextSelectionLayer.vue";
import AppButton from "../components/ui/AppButton.vue";
import AppDialog from "../components/ui/AppDialog.vue";
import { useAnnotationEditing } from "../composables/useAnnotationEditing";
import { useEditorHistory } from "../composables/useEditorHistory";
import { useEditorLayout } from "../composables/useEditorLayout";
import { useEditorLifecycle } from "../composables/useEditorLifecycle";
import { useEditorShortcuts } from "../composables/useEditorShortcuts";
import { describeError } from "../i18n/resolveError";
import { canvasToPng, composeCapture } from "../lib/editor-export";
import { placeWords, selectedText, type WordRange } from "../lib/editor/text-selection";
import { useSettingsStore } from "../stores/settings";
import {
  captureFileSrc,
  closeEditorWindow,
  copyCaptureFile,
  copyEditedImage,
  copyTextToClipboard,
  discardCapture,
  exportEditedImage,
  extractText,
  getSettings,
  isGifPath,
  pinCapture,
  pinCaptureData,
  saveAsNewCapture,
  saveEditedImage,
  takePendingCapture,
  type ExtractedText,
  type SavedCapture,
} from "../lib/tauri";

const ZOOM_STEP = 1.25;

const { t } = useI18n();
const settingsStore = useSettingsStore();

const capture = ref<SavedCapture | null>(null);
const canvasHost = ref<HTMLElement | null>(null);
const canvasRef = ref<InstanceType<typeof EditorCanvas> | null>(null);

const busy = ref(false);
const error = ref<string | null>(null);
const notice = ref<string | null>(null);
const copied = ref(false);
const dialog = ref<"close" | "delete" | null>(null);
const isMac = /Mac/i.test(navigator.userAgent);

const history = useEditorHistory();
const { annotations, crop, canUndo, canRedo } = history;
const lifecycle = useEditorLifecycle();
const { konvaImage, imagePreviewSrc, imageNatural, imageLoadError } = lifecycle;
const view = useEditorLayout(canvasHost, imageNatural, crop);
const { displayLayout, sourceRect } = view;
const editing = useAnnotationEditing({
  canvasHost,
  layout: displayLayout,
  imagePixelsPerPoint: view.imagePixelsPerPoint,
  history,
});
const { activeTool, editorStyle, selectedId, selectedTool, draft, textEditor, editedText } =
  editing;

const isGif = computed(() => !!capture.value && isGifPath(capture.value.file_path));
const gifSrc = computed(() =>
  capture.value && isGif.value ? captureFileSrc(capture.value.file_path) : "",
);
/** The file on disk is what the editor shows, so it can be used as it is. */
const showsFile = computed(() => isGif.value || history.matchesFile.value);
/** Saving only has to close: the file is in the library and is what is shown. */
const canSaveFromFile = computed(() => !!capture.value?.in_library && showsFile.value);
const isDirty = computed(
  () => !isGif.value && (history.hasUnsavedEdits.value || !!textEditor.value?.value.trim()),
);
/**
 * Saving it automatically was on but failed, so the capture is only a working file that
 * the app forgets. With saving turned off on purpose this stays false.
 */
const autoSaveFailed = ref(false);
/** Closing or replacing the capture now would lose something. */
const needsSaving = computed(() => isDirty.value || (autoSaveFailed.value && !isGif.value));

// ── Opening and closing ──────────────────────────────────────────────────────

/**
 * Captures that came in while the one on screen could not be put away. They open, in
 * order, once it is saved, deleted or closed.
 */
const waiting = ref<SavedCapture[]>([]);

async function loadPending() {
  const next = await takePendingCapture();
  if (!next) return;

  const current = capture.value;
  let keptAsNew = false;
  if (current && needsSaving.value) {
    // Opened again from the library while it was being edited: carry on.
    if (current.id === next.id) return;
    // Another capture takes the window. What was drawn on this one is kept first.
    const kept = waiting.value.length === 0 && (await keepBeforeLeaving(current));
    if (!kept) {
      waiting.value.push(next);
      return;
    }
    keptAsNew = !current.fresh;
  }

  // Captures already waiting go first.
  if (waiting.value.length > 0) {
    waiting.value.push(next);
    await show(waiting.value.shift()!);
  } else {
    await show(next);
  }
  if (keptAsNew) notify(t("editor.keptAsNewCapture"), 6000);
}

/**
 * Stores the edits of the capture on screen before another one replaces it. A capture
 * from the library only changes when the user says so, so its edits become a new
 * capture and its file stays as it was. `false`, with the error shown, if it failed.
 */
async function keepBeforeLeaving(current: SavedCapture): Promise<boolean> {
  try {
    const png = await renderPng();
    if (current.fresh) await saveEditedImage(current.id, png);
    else await saveAsNewCapture(png);
    return true;
  } catch (err) {
    const reason = describeError(t, err, "errors.completeActionFailed");
    error.value = `${reason} ${t("editor.nextCaptureWaiting")}`;
    return false;
  }
}

async function show(next: SavedCapture) {
  reset();
  capture.value = next;
  const unsaved = next.fresh && !next.in_library;
  // What this window knows now, corrected once the current setting is read.
  autoSaveFailed.value = unsaved && settingsStore.settings.auto_save;
  if (unsaved) void checkAutoSave(next);
  if (!isGifPath(next.file_path)) await lifecycle.loadCapture(next);
}

/** Read now, not at startup: the setting may have changed since this window opened. */
async function checkAutoSave(next: SavedCapture) {
  const autoSave = await getSettings()
    .then((settings) => settings.auto_save)
    .catch(() => settingsStore.settings.auto_save);
  if (capture.value?.id === next.id) autoSaveFailed.value = autoSave;
}

function reset() {
  leaveText();
  editing.resetInteraction();
  history.initHistory();
  view.resetView();
  error.value = null;
  notice.value = null;
  copied.value = false;
  dialog.value = null;
}

async function close() {
  const next = waiting.value.shift();
  if (next) {
    await show(next);
    return;
  }
  await closeEditorWindow();
  reset();
  capture.value = null;
  await lifecycle.loadCapture(null);
}

/** A close asked for in the middle of an action, honoured once it ends. */
let closeWhenIdle = false;

function requestClose() {
  if (busy.value) {
    closeWhenIdle = true;
    return;
  }
  if (needsSaving.value) {
    editing.commitTextEdit();
    dialog.value = "close";
    return;
  }
  void close();
}

// ── Actions ──────────────────────────────────────────────────────────────────

/**
 * Runs an action of the toolbar, one at a time. `needsImage` is false for those that can
 * work from the file alone, so they do not wait for the image to load.
 */
async function run(
  action: () => Promise<void>,
  fallbackKey = "errors.completeActionFailed",
  needsImage = true,
) {
  if (busy.value || !capture.value) return;
  if (needsImage && !isGif.value && !konvaImage.value) return;
  busy.value = true;
  error.value = null;
  try {
    await action();
  } catch (err) {
    notice.value = null;
    error.value = describeError(t, err, fallbackKey);
  } finally {
    busy.value = false;
    const shouldClose = closeWhenIdle && !error.value && capture.value !== null;
    closeWhenIdle = false;
    if (shouldClose) requestClose();
  }
}

/** The capture with everything drawn on it, at its own resolution. */
async function renderPng(): Promise<Uint8Array> {
  editing.commitTextEdit();
  editing.finishDraft();
  await nextTick();
  const layer = canvasRef.value?.getAnnotationLayer();
  if (!konvaImage.value || !layer) throw new Error(t("errors.imageNotReady"));
  return canvasToPng(
    composeCapture(konvaImage.value, layer, displayLayout.value, sourceRect.value),
  );
}

function flashCopied() {
  copied.value = true;
  window.setTimeout(() => (copied.value = false), 1800);
}

/**
 * A capture just taken is kept as it was copied or pinned. One from the library only
 * changes when the user says so.
 */
async function keepEdits(png: Uint8Array) {
  const current = capture.value!;
  if (current.fresh && current.in_library && !history.matchesFile.value) {
    await saveEditedImage(current.id, png);
    history.markWritten();
  }
}

function copy() {
  return run(async () => {
    const current = capture.value!;
    editing.commitTextEdit();
    if (showsFile.value) {
      await copyCaptureFile(current.file_path);
    } else {
      const png = await renderPng();
      await copyEditedImage(png);
      await keepEdits(png);
      history.markClean();
    }
    flashCopied();
  }, "errors.clipboardCopyFailed", !showsFile.value);
}

function save() {
  dialog.value = null;
  return run(async () => {
    const current = capture.value!;
    editing.commitTextEdit();
    const changed = !showsFile.value;
    if (changed || !current.in_library) {
      const png = await renderPng();
      await saveEditedImage(current.id, png);
      // The clipboard may still hold an earlier version, copied before an undo.
      if (current.fresh && changed && settingsStore.settings.auto_copy) {
        await copyEditedImage(png);
      }
    }
    await close();
  }, undefined, !canSaveFromFile.value);
}

function saveAs() {
  return run(async () => {
    if (await exportEditedImage(await renderPng())) {
      history.markClean();
      notify(t("editor.exported"));
    }
  });
}

function remove() {
  if (capture.value?.fresh || dialog.value === "delete") {
    dialog.value = null;
    void discard();
  } else {
    dialog.value = "delete";
  }
}

async function discard() {
  // Not through `run`: an image that failed to load can still be deleted.
  const current = capture.value;
  if (!current) return;
  try {
    await discardCapture(current.id, current.file_path);
    await close();
  } catch (err) {
    error.value = describeError(t, err, "errors.completeActionFailed");
  }
}

// ── Picking text ─────────────────────────────────────────────────────────────

/** The text found in the capture, while the user picks some of it. */
const foundText = ref<ExtractedText | null>(null);
const pickedText = ref<WordRange[]>([]);
const readingText = ref(false);
/** Nothing can be edited: the text found belongs to the image as it was read. */
const locked = computed(() => readingText.value || foundText.value !== null);
const placedText = computed(() =>
  placeWords(
    foundText.value?.lines ?? [],
    displayLayout.value.imageWidth,
    displayLayout.value.imageHeight,
  ),
);
/** Changes when the reading in progress is not wanted any more. */
let textReading = 0;

function selectText() {
  if (locked.value) {
    leaveText();
    return;
  }
  return run(async () => {
    const reading = ++textReading;
    const png = await renderPng();
    editing.resetInteraction();
    readingText.value = true;
    // A long scrolling capture takes a few seconds.
    notify(t("editor.ocrReading"), null);
    try {
      const result = await extractText(png);
      if (reading !== textReading) return;
      if (result.text.trim()) {
        foundText.value = result;
        notice.value = null;
      } else {
        notify(t("editor.ocrEmpty"));
      }
    } catch (err) {
      if (reading === textReading) throw err;
    } finally {
      if (reading === textReading) readingText.value = false;
    }
  }, "errors.textRecognitionFailed");
}

function leaveText() {
  textReading += 1;
  if (readingText.value) notice.value = null;
  if (foundText.value) copied.value = false;
  readingText.value = false;
  foundText.value = null;
  pickedText.value = [];
}

/** Copies what is picked, or all of it when nothing is. */
function copyText() {
  return run(async () => {
    const found = foundText.value;
    if (!found) return;
    await copyTextToClipboard(selectedText(placedText.value, pickedText.value) || found.text);
    flashCopied();
  }, "errors.clipboardCopyFailed");
}

function pin() {
  return run(async () => {
    editing.commitTextEdit();
    if (!showsFile.value) {
      const png = await renderPng();
      await pinCaptureData(png);
      await keepEdits(png);
    } else {
      await pinCapture(capture.value!.file_path);
    }
    // The pinned image is what the user wants to see now.
    if (!needsSaving.value) await close();
  }, "errors.pinFailed");
}

function reveal() {
  if (capture.value) void revealItemInDir(capture.value.file_path);
}

/** `inert` alone does nothing on the first versions of macOS 12. */
const lockedClass = computed(() =>
  locked.value ? "pointer-events-none opacity-40" : undefined,
);

let noticeTimer: number | undefined;
function notify(message: string, duration: number | null = 4000) {
  window.clearTimeout(noticeTimer);
  notice.value = message;
  if (duration !== null) {
    noticeTimer = window.setTimeout(() => (notice.value = null), duration);
  }
}

function undo() {
  if (locked.value) return;
  editing.resetInteraction();
  history.undo();
}

function redo() {
  if (locked.value) return;
  editing.resetInteraction();
  history.redo();
}

function escape() {
  if (locked.value) leaveText();
  else if (draft.value) editing.stopDraft();
  else if (selectedId.value) editing.select(null);
  else requestClose();
}

useEditorShortcuts({
  undo,
  redo,
  escape,
  copy: () => void (foundText.value ? copyText() : copy()),
  save: () => void (locked.value || (isGif.value ? close() : save())),
  saveAs: () => void (locked.value || isGif.value || saveAs()),
  copyText: () => void (isGif.value || selectText()),
  pin: () => void (locked.value || isGif.value || pin()),
  deleteCapture: () => void (locked.value || busy.value || remove()),
  deleteSelected: () => void (locked.value || editing.deleteSelected()),
  setTool: (tool) => void (locked.value || editing.setTool(tool)),
  zoomIn: () => view.zoomBy(ZOOM_STEP),
  zoomOut: () => view.zoomBy(1 / ZOOM_STEP),
  zoomReset: view.resetView,
  isBlocked: () => dialog.value !== null || !capture.value,
}, () => settingsStore.settings.editor_shortcuts);

// ── Zoom and scroll ──────────────────────────────────────────────────────────

function hostPoint(event: { clientX: number; clientY: number }) {
  const box = canvasHost.value!.getBoundingClientRect();
  return { x: event.clientX - box.left, y: event.clientY - box.top };
}

function onWheel(event: WheelEvent) {
  if (event.ctrlKey || event.metaKey) {
    view.zoomBy(Math.exp(-event.deltaY * 0.01), hostPoint(event));
  } else {
    view.panBy(-event.deltaX, -event.deltaY);
  }
}

/** Pinching on the trackpad. WebKit reports it with its own events. */
let pinchStart = 1;
type GestureEvent = UIEvent & { scale: number; clientX: number; clientY: number };
function onGestureStart(event: Event) {
  pinchStart = displayLayout.value.scale;
  event.preventDefault();
}
function onGestureChange(event: Event) {
  const gesture = event as GestureEvent;
  view.zoomTo(pinchStart * gesture.scale, hostPoint(gesture));
  event.preventDefault();
}

let unlisteners: UnlistenFn[] = [];

onMounted(async () => {
  unlisteners = await Promise.all([
    listen("editor-load", () => void loadPending()),
    listen("editor-close-requested", requestClose),
  ]);
  // The event may have come before anyone was listening.
  await loadPending();
});

onUnmounted(() => {
  window.clearTimeout(noticeTimer);
  unlisteners.forEach((unlisten) => unlisten());
  lifecycle.cleanup();
});
</script>

<template>
  <div class="flex h-full min-h-0 w-full bg-content">
    <aside
      v-if="!isGif"
      data-tauri-drag-region
      class="flex w-[188px] shrink-0 flex-col gap-4 overflow-y-auto bg-sidebar px-2 pb-3 text-rail-fg"
      :class="isMac ? 'pt-[52px]' : 'pt-3'"
    >
      <EditorToolRail
        :active-tool="activeTool"
        :can-undo="canUndo"
        :can-redo="canRedo"
        :inert="locked"
        :class="lockedClass"
        @update:active-tool="editing.setTool"
        @undo="undo"
        @redo="redo"
      />
      <EditorStyleBar
        :style="editorStyle"
        :active-tool="activeTool"
        :selected-tool="selectedTool"
        :inert="locked"
        :class="lockedClass"
        @update:stroke="editing.setStyle({ stroke: $event })"
        @update:size="(name, value) => editing.setStyle({ [name]: value })"
        @update:blur-mode="editing.setStyle({ blurMode: $event })"
      />
    </aside>

    <div class="flex min-w-0 flex-1 flex-col">
      <EditorToolbar
        :is-gif="isGif"
        :busy="busy"
        :ready="isGif || !!imagePreviewSrc"
        :can-copy="showsFile"
        :can-save="canSaveFromFile"
        :unsaved="autoSaveFailed && !isGif"
        :width="isGif ? (capture?.width ?? 0) : displayLayout.imageWidth"
        :height="isGif ? (capture?.height ?? 0) : displayLayout.imageHeight"
        :zoom-percent="displayLayout.zoomPercent"
        :fit="view.fit.value"
        :is-cropped="crop !== null"
        :copied="copied"
        :error="error"
        :notice="waiting.length > 0 ? t('editor.nextCaptureWaiting') : notice"
        :text-mode="foundText !== null"
        :has-text-selection="pickedText.length > 0"
        :inset-window-buttons="isGif && isMac"
        @copy="copy"
        @save="save"
        @save-as="saveAs"
        @select-text="selectText"
        @copy-text="copyText"
        @leave-text="leaveText"
        @pin="pin"
        @remove="remove"
        @reveal="reveal"
        @close="close"
        @reset-crop="editing.resetCrop"
        @zoom-in="view.zoomBy(ZOOM_STEP)"
        @zoom-out="view.zoomBy(1 / ZOOM_STEP)"
        @fit-view="view.fitView"
        @zoom-to-percent="view.zoomToPercent"
      />

      <div v-if="isGif" class="flex min-h-0 flex-1 flex-col items-center justify-center gap-4 p-7">
        <img
          :src="gifSrc"
          :alt="t('editor.gifAlt')"
          class="min-h-0 max-w-full rounded-[3px] object-contain shadow-popover"
          draggable="false"
        />
        <p v-if="capture?.fresh" class="shrink-0 text-subhead text-fg-muted">
          {{ t("editor.gifSaved") }}
        </p>
      </div>

      <div
        v-else
        ref="canvasHost"
        class="relative min-h-0 flex-1 overflow-hidden"
        @wheel.prevent="onWheel"
        @gesturestart="onGestureStart"
        @gesturechange="onGestureChange"
      >
        <EditorCanvas
          ref="canvasRef"
          :class="locked ? 'pointer-events-none' : undefined"
          :image-preview-src="imagePreviewSrc"
          :konva-image="konvaImage"
          :layout="displayLayout"
          :annotations="annotations"
          :draft="draft"
          :active-tool="activeTool"
          :selected-id="selectedId"
          :text-editor="textEditor"
          :image-load-error="imageLoadError"
          @press="editing.onStagePress"
          @click="editing.onStageClick"
          @select="editing.select"
          @drag-end="editing.onDragEnd"
          @transform-end="editing.onTransformEnd"
          @open-text-editor="editing.openTextEditor"
          @move-arrow-end="editing.moveArrowEnd"
        />
        <TextAnnotationEditor
          v-if="textEditor && editedText"
          :key="textEditor.annotationId"
          :editor="textEditor"
          :annotation="editedText"
          :layout="displayLayout"
          @update="editing.updateText"
          @commit="editing.commitTextEdit"
        />
        <TextSelectionLayer
          v-if="foundText"
          v-model="pickedText"
          :words="placedText"
          :layout="displayLayout"
        />
      </div>
    </div>

    <AppDialog
      :open="dialog === 'close'"
      :title="
        autoSaveFailed ? t('editor.closeDialog.unsavedTitle') : t('editor.closeDialog.title')
      "
      :description="
        autoSaveFailed
          ? t('editor.closeDialog.unsavedDescription')
          : t('editor.closeDialog.description')
      "
      @close="dialog = null"
    >
      <template #footer>
        <AppButton class="mr-auto" @click="close">
          {{ t("editor.closeDialog.discard") }}
        </AppButton>
        <AppButton @click="dialog = null">{{ t("common.cancel") }}</AppButton>
        <AppButton variant="primary" data-autofocus @click="save">
          {{ t("editor.save") }}
        </AppButton>
      </template>
    </AppDialog>

    <AppDialog
      :open="dialog === 'delete'"
      :title="t('editor.deleteDialog.title')"
      :description="t('editor.deleteDialog.description')"
      @close="dialog = null"
    >
      <template #footer>
        <AppButton data-autofocus @click="dialog = null">{{ t("common.cancel") }}</AppButton>
        <AppButton variant="danger" @click="remove">{{ t("editor.delete") }}</AppButton>
      </template>
    </AppDialog>
  </div>
</template>
