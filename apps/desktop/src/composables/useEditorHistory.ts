import { computed, ref } from "vue";
import type { Annotation, ImageRect } from "../lib/editor/types";
import { cloneAnnotations } from "../lib/editor/utils";

export interface EditorSnapshot {
  annotations: Annotation[];
  crop: ImageRect | null;
}

function cloneCrop(crop: ImageRect | null): ImageRect | null {
  return crop ? { ...crop } : null;
}

/**
 * Undo/redo for the editor.
 *
 * A snapshot holds the annotations and the crop together, because cropping is an edit the
 * user expects Cmd+Z to take back, in the same order as everything else they did.
 */
export function useEditorHistory() {
  const annotations = ref<Annotation[]>([]);
  const crop = ref<ImageRect | null>(null);
  const history = ref<EditorSnapshot[]>([]);
  const historyIndex = ref(-1);

  const canUndo = computed(() => historyIndex.value > 0);
  const canRedo = computed(
    () => historyIndex.value >= 0 && historyIndex.value < history.value.length - 1,
  );

  function pushHistory() {
    history.value = history.value.slice(0, historyIndex.value + 1);
    history.value.push({
      annotations: cloneAnnotations(annotations.value),
      crop: cloneCrop(crop.value),
    });
    historyIndex.value = history.value.length - 1;
  }

  function applySnapshot(snapshot: EditorSnapshot) {
    annotations.value = cloneAnnotations(snapshot.annotations);
    crop.value = cloneCrop(snapshot.crop);
  }

  function undo(): boolean {
    if (historyIndex.value <= 0) return false;
    historyIndex.value -= 1;
    applySnapshot(history.value[historyIndex.value]);
    return true;
  }

  function redo(): boolean {
    if (historyIndex.value >= history.value.length - 1) return false;
    historyIndex.value += 1;
    applySnapshot(history.value[historyIndex.value]);
    return true;
  }

  function resetHistory() {
    annotations.value = [];
    crop.value = null;
    history.value = [];
    historyIndex.value = -1;
  }

  function initHistory() {
    pushHistory();
  }

  return {
    annotations,
    crop,
    history,
    historyIndex,
    canUndo,
    canRedo,
    pushHistory,
    undo,
    redo,
    resetHistory,
    initHistory,
  };
}
