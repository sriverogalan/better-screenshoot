import { onMounted, onUnmounted } from "vue";
import type { Tool } from "../lib/editor/types";

export interface EditorShortcutHandlers {
  undo: () => void;
  redo: () => void;
  deleteSelected: () => void;
  /** Escape: steps back from whatever is going on, and closes when nothing is. */
  escape: () => void;
  setTool: (tool: Tool) => void;
  copy: () => void;
  save: () => void;
  saveAs: () => void;
  zoomIn: () => void;
  zoomOut: () => void;
  zoomReset: () => void;
  /** A dialog is open and owns the keyboard. */
  isBlocked: () => boolean;
}

export const TOOL_KEYS: Record<string, Tool> = {
  v: "select",
  a: "arrow",
  r: "rect",
  n: "step",
  t: "text",
  h: "highlight",
  p: "pen",
  b: "blur",
  c: "crop",
};

export function useEditorShortcuts(handlers: EditorShortcutHandlers) {
  function commandFor(event: KeyboardEvent): (() => void) | undefined {
    const key = event.key.toLowerCase();
    if (key === "s") return event.shiftKey ? handlers.saveAs : handlers.save;
    // These belong to the text field while typing.
    if (isTextField(event.target)) return undefined;
    if (key === "z") return event.shiftKey ? handlers.redo : handlers.undo;
    if (key === "c") return handlers.copy;
    if (key === "+" || key === "=") return handlers.zoomIn;
    if (key === "-") return handlers.zoomOut;
    if (key === "0") return handlers.zoomReset;
    return undefined;
  }

  function onKeydown(event: KeyboardEvent) {
    if (handlers.isBlocked()) return;

    let run: (() => void) | undefined;
    if (event.metaKey || event.ctrlKey) {
      run = commandFor(event);
    } else if (isTextField(event.target) || event.altKey) {
      return;
    } else if (event.key === "Delete" || event.key === "Backspace") {
      run = handlers.deleteSelected;
    } else if (event.key === "Escape") {
      run = handlers.escape;
    } else {
      const tool = TOOL_KEYS[event.key.toLowerCase()];
      run = tool && (() => handlers.setTool(tool));
    }

    if (!run) return;
    event.preventDefault();
    if (!event.repeat || event.key === "Backspace") run();
  }

  onMounted(() => window.addEventListener("keydown", onKeydown));
  onUnmounted(() => window.removeEventListener("keydown", onKeydown));
}

function isTextField(target: EventTarget | null): boolean {
  return target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement;
}
