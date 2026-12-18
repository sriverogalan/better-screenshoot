import { computed, ref } from "vue";
import type { Annotation, ImageRect } from "../lib/editor/types";
import { cloneAnnotations } from "../lib/editor/utils";

export interface EditorSnapshot {
  id: number;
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
  let nextSnapshotId = 0;
  /** Snapshot the user last saved or copied. */
  const cleanSnapshotId = ref(-1);
  /**
   * Snapshot whose image is in the capture's file. Not the same as the clean one: a copy
   * marks the edits as kept without always writing them, and undo can step away from
   * what was written.
   */
  const diskSnapshotId = ref(-1);

  const currentSnapshotId = computed(() => history.value[historyIndex.value]?.id ?? -1);
  const hasUnsavedEdits = computed(() => currentSnapshotId.value !== cleanSnapshotId.value);
  /** The file shows exactly what the editor shows. */
  const matchesFile = computed(() => currentSnapshotId.value === diskSnapshotId.value);

  const canUndo = computed(() => historyIndex.value > 0);
  const canRedo = computed(
    () => historyIndex.value >= 0 && historyIndex.value < history.value.length - 1,
  );

  function pushHistory() {
    history.value = history.value.slice(0, historyIndex.value + 1);
    history.value.push({
      id: nextSnapshotId++,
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
    cleanSnapshotId.value = -1;
    diskSnapshotId.value = -1;
  }

  function markClean() {
    cleanSnapshotId.value = currentSnapshotId.value;
  }

  /** What is shown now was written to the capture's file. */
  function markWritten() {
    diskSnapshotId.value = currentSnapshotId.value;
    markClean();
  }

  /** Starts from an untouched capture. */
  function initHistory() {
    resetHistory();
    pushHistory();
    markWritten();
  }

  return {
    annotations,
    crop,
    history,
    historyIndex,
    canUndo,
    canRedo,
    hasUnsavedEdits,
    matchesFile,
    markClean,
    markWritten,
    pushHistory,
    undo,
    redo,
    resetHistory,
    initHistory,
  };
}
