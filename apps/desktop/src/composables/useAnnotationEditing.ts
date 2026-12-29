import { computed, nextTick, onUnmounted, ref, type Ref } from "vue";
import type { useEditorHistory } from "./useEditorHistory";
import type { KonvaNode } from "../lib/editor/konva";
import type {
  Annotation,
  DisplayLayout,
  DraftAnnotation,
  EditorStyle,
  ImageRect,
  TextEditorState,
  Tool,
} from "../lib/editor/types";
import {
  DEFAULT_EDITOR_STYLE,
  SIZES,
  TOOL_SIZE,
  type SizeKey,
} from "../lib/editor/types";
import { loadSizes, saveSizes } from "../lib/editor/sizes";
import { PIXELATE_BLOCK_SIZE } from "../lib/editor/blur";
import {
  appendTextAnnotation,
  createTextEditorState,
  updateTextEditorState,
} from "../lib/editor/text-editor";
import {
  applyAnnotationDragEnd,
  createAnnotation,
  getClampedSourcePointer,
  getSourcePointer,
  isAnnotationTooSmall,
  isCropLargeEnough,
  nextStepNumber,
  normalizeRect,
  renumberSteps,
  type PointerPosition,
} from "../lib/editor/utils";
import { commitPendingText } from "../lib/editor-export";

export interface CanvasMouseEvent {
  evt: MouseEvent;
  target: KonvaNode;
}

interface AnnotationEditingOptions {
  canvasHost: Ref<HTMLElement | null>;
  layout: Ref<DisplayLayout>;
  imagePixelsPerPoint: () => number;
  history: ReturnType<typeof useEditorHistory>;
}

/** Drawing, selecting and changing annotations with the mouse. */
export function useAnnotationEditing({
  canvasHost,
  layout,
  imagePixelsPerPoint,
  history,
}: AnnotationEditingOptions) {
  const { annotations, crop, pushHistory } = history;

  const activeTool = ref<Tool>("arrow");
  const editorStyle = ref<EditorStyle>({ ...DEFAULT_EDITOR_STYLE, ...loadSizes() });
  const selectedId = ref<string | null>(null);
  const draft = ref<DraftAnnotation | null>(null);
  const textEditor = ref<TextEditorState | null>(null);
  /** Image pixels per point of the style bar. Fixed per capture, so sizes match. */
  let unit = 1;
  /** The press that ends a text edit must not start another one. */
  let pressEndedTextEdit = false;

  const styledId = computed(() => textEditor.value?.annotationId ?? selectedId.value);
  const selectedTool = computed(
    () => annotations.value.find((item) => item.id === styledId.value)?.tool ?? null,
  );
  const editedText = computed(() =>
    annotations.value.find((item) => item.id === textEditor.value?.annotationId),
  );

  function findAnnotation(id: string | null) {
    return annotations.value.find((item) => item.id === id);
  }

  /** The style bar in image pixels. */
  function imageStyle(): EditorStyle {
    if (annotations.value.length === 0) unit = imagePixelsPerPoint();
    const style = editorStyle.value;
    return {
      ...style,
      strokeWidth: style.strokeWidth * unit,
      fontSize: style.fontSize * unit,
      stepSize: style.stepSize * unit,
    };
  }

  function stagePoint(event: MouseEvent): PointerPosition {
    const box = canvasHost.value?.getBoundingClientRect();
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
  }

  function setTool(tool: Tool) {
    commitTextEdit();
    activeTool.value = tool;
    if (tool !== "select") selectedId.value = null;
  }

  // ── Style ────────────────────────────────────────────────────────────────────

  function setStyle(change: Partial<EditorStyle>) {
    editorStyle.value = { ...editorStyle.value, ...change };
    if (Object.keys(change).some((key) => key in SIZES)) saveSizes(editorStyle.value);
    const annotation = findAnnotation(styledId.value);
    if (!annotation) return;

    const style = imageStyle();
    // Only what was changed: the rest of the bar may not be what this shape has.
    if (change.stroke !== undefined) {
      annotation.stroke = style.stroke;
      if (annotation.fill !== undefined) annotation.fill = style.stroke;
    }
    const size = TOOL_SIZE[annotation.tool];
    if (size && change[size] !== undefined) {
      if (size === "stepSize") annotation.width = annotation.height = style.stepSize;
      else annotation[size] = style[size];
    }
    if (annotation.tool === "blur" && change.blurMode) annotation.blurMode = style.blurMode;
    // While typing, the change is part of the text edit.
    if (!textEditor.value) pushHistory();
  }

  /** In points of the style bar, without the noise of having been in image pixels. */
  function sizeOf(annotation: Annotation, size: SizeKey): number {
    const pixels = size === "stepSize" ? annotation.width : annotation[size];
    return Math.round((pixels / unit) * 100) / 100;
  }

  function select(id: string | null) {
    selectedId.value = id;
    const annotation = findAnnotation(id);
    if (!annotation) return;
    const style = { ...editorStyle.value };
    if (annotation.tool === "blur") style.blurMode = annotation.blurMode ?? style.blurMode;
    else style.stroke = annotation.stroke;
    const size = TOOL_SIZE[annotation.tool];
    if (size) style[size] = sizeOf(annotation, size);
    editorStyle.value = style;
  }

  function deleteSelected() {
    if (textEditor.value || !selectedId.value) return;
    annotations.value = renumberSteps(
      annotations.value.filter((item) => item.id !== selectedId.value),
    );
    selectedId.value = null;
    pushHistory();
  }

  // ── Text ─────────────────────────────────────────────────────────────────────

  function openTextEditor(id: string) {
    const annotation = findAnnotation(id);
    if (annotation?.tool !== "text") return;
    select(id);
    selectedId.value = null;
    textEditor.value = createTextEditorState(id, annotation.text);
  }

  async function placeText(at: PointerPosition) {
    const style = imageStyle();
    // The click marks the middle of the first line, where the caret will be.
    const position = { x: at.x, y: at.y - style.fontSize * 0.6 };
    const result = appendTextAnnotation(annotations.value, position, style);
    annotations.value = result.annotations;
    await nextTick();
    openTextEditor(result.annotation.id);
  }

  function updateText(value: string) {
    textEditor.value = updateTextEditorState(textEditor.value, value);
  }

  function commitTextEdit() {
    const editor = textEditor.value;
    if (!editor) return;
    textEditor.value = null;
    const before = JSON.stringify(
      history.history.value[history.historyIndex.value]?.annotations ?? [],
    );
    annotations.value = commitPendingText(editor, annotations.value).lines;
    // The size or the colour may have changed while typing, not only the text.
    if (JSON.stringify(annotations.value) !== before) pushHistory();
  }

  // ── Drawing ──────────────────────────────────────────────────────────────────

  function onStagePress({ evt, target }: CanvasMouseEvent) {
    if (evt.button !== 0) return;
    pressEndedTextEdit = textEditor.value !== null;
    if (pressEndedTextEdit) {
      commitTextEdit();
      return;
    }

    if (activeTool.value === "select") {
      const empty = ["Stage", "Layer", "Image"].includes(target.getClassName());
      if (empty && !target.name()) selectedId.value = null;
      return;
    }
    if (activeTool.value === "text") return;

    const point = stagePoint(evt);
    if (activeTool.value === "step") {
      const at = getSourcePointer(point.x, point.y, layout.value);
      if (!at) return;
      const style = imageStyle();
      annotations.value.push(
        createAnnotation(
          {
            tool: "step",
            x: at.x,
            y: at.y,
            width: style.stepSize,
            height: style.stepSize,
            fill: style.stroke,
            step: nextStepNumber(annotations.value),
          },
          style,
        ),
      );
      pushHistory();
      return;
    }

    // Reaching a corner often means starting a little outside of it.
    const at = getClampedSourcePointer(point.x, point.y, layout.value);
    const style = imageStyle();
    draft.value = {
      tool: activeTool.value,
      points: activeTool.value === "arrow" ? [at.x, at.y, at.x, at.y] : [at.x, at.y],
      x: at.x,
      y: at.y,
      width: 0,
      height: 0,
      stroke: style.stroke,
      strokeWidth: style.strokeWidth,
      fontSize: style.fontSize,
      fill: style.stroke,
    };
    // On the window, so a drag that leaves the canvas still follows and still ends.
    window.addEventListener("mousemove", onDraftMove);
    window.addEventListener("mouseup", finishDraft);
  }

  /** Text goes on the click rather than the press, which would take the focus back. */
  function onStageClick({ evt, target }: CanvasMouseEvent) {
    if (evt.button !== 0 || activeTool.value !== "text" || pressEndedTextEdit) return;
    const existing = findAnnotation(target.name());
    if (existing?.tool === "text") {
      openTextEditor(existing.id);
      return;
    }
    const point = stagePoint(evt);
    const at = getSourcePointer(point.x, point.y, layout.value);
    if (at) void placeText(at);
  }

  function onDraftMove(event: MouseEvent) {
    const current = draft.value;
    if (!current) return;
    const point = stagePoint(event);
    const at = getClampedSourcePointer(point.x, point.y, layout.value);

    if (current.tool === "arrow") {
      current.points = [current.points[0], current.points[1], at.x, at.y];
    } else if (current.tool === "pen") {
      current.points = [...current.points, at.x, at.y];
    } else {
      current.width = at.x - current.x;
      current.height = at.y - current.y;
    }
  }

  function stopDraft() {
    window.removeEventListener("mousemove", onDraftMove);
    window.removeEventListener("mouseup", finishDraft);
    draft.value = null;
  }

  function finishDraft() {
    const current = draft.value;
    stopDraft();
    if (!current || isAnnotationTooSmall(current)) return;

    if (current.tool === "crop") {
      applyCrop(normalizeRect(current.x, current.y, current.width, current.height));
      return;
    }
    const isBox = ["rect", "highlight", "blur"].includes(current.tool);
    annotations.value.push(
      createAnnotation(
        {
          ...current,
          ...(isBox && normalizeRect(current.x, current.y, current.width, current.height)),
          ...(current.tool === "blur" && {
            blurMode: editorStyle.value.blurMode,
            blurCell: PIXELATE_BLOCK_SIZE * unit,
          }),
        },
        imageStyle(),
      ),
    );
    pushHistory();
  }

  function applyCrop(rect: ImageRect) {
    if (!isCropLargeEnough(rect)) return;
    const x = Math.round(rect.x);
    const y = Math.round(rect.y);
    crop.value = {
      x,
      y,
      width: Math.round(rect.x + rect.width) - x,
      height: Math.round(rect.y + rect.height) - y,
    };
    // Leave crop mode so the next drag does not crop again.
    activeTool.value = "select";
    selectedId.value = null;
    pushHistory();
  }

  function resetCrop() {
    if (!crop.value) return;
    crop.value = null;
    pushHistory();
  }

  // ── Changing shapes ──────────────────────────────────────────────────────────

  function onDragEnd(id: string, node: KonvaNode) {
    const annotation = findAnnotation(id);
    if (!annotation) return;
    const { changed } = applyAnnotationDragEnd(annotation, node.x(), node.y());
    if (annotation.tool === "arrow" || annotation.tool === "pen") {
      // Their position lives in the points, which have just moved.
      node.x(0);
      node.y(0);
    }
    if (changed) pushHistory();
  }

  function onTransformEnd(id: string, node: KonvaNode) {
    const annotation = findAnnotation(id);
    if (!annotation) return;
    Object.assign(
      annotation,
      normalizeRect(node.x(), node.y(), node.width(), node.height()),
    );
    pushHistory();
  }

  function moveArrowEnd(id: string, end: 0 | 1, at: PointerPosition, done: boolean) {
    const annotation = findAnnotation(id);
    if (!annotation) return;
    const points = [...annotation.points];
    points[end * 2] = at.x;
    points[end * 2 + 1] = at.y;
    annotation.points = points;
    if (done) pushHistory();
  }

  /** Forgets whatever was half done. */
  function resetInteraction() {
    stopDraft();
    textEditor.value = null;
    selectedId.value = null;
  }

  onUnmounted(stopDraft);

  return {
    activeTool,
    editorStyle,
    selectedId,
    selectedTool,
    draft,
    textEditor,
    editedText,
    setTool,
    setStyle,
    select,
    deleteSelected,
    openTextEditor,
    updateText,
    commitTextEdit,
    onStagePress,
    onStageClick,
    finishDraft,
    stopDraft,
    resetCrop,
    onDragEnd,
    onTransformEnd,
    moveArrowEnd,
    resetInteraction,
  };
}
