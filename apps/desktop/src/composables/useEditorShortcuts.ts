import { onMounted, onUnmounted } from "vue";
import type { EditorShortcuts } from "@better-screenshoot/shared-types";
import {
  belongsToTextField,
  findEditorAction,
  resolveEditorShortcuts,
  type EditorAction,
} from "../lib/editor/shortcuts";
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
  copyText: () => void;
  pin: () => void;
  deleteCapture: () => void;
  zoomIn: () => void;
  zoomOut: () => void;
  zoomReset: () => void;
  /** A dialog is open and owns the keyboard. */
  isBlocked: () => boolean;
}

/** `saved` gives the shortcuts the user changed, read on each key so changes apply at once. */
export function useEditorShortcuts(
  handlers: EditorShortcutHandlers,
  saved: () => Partial<EditorShortcuts> | undefined = () => undefined,
) {
  const commands: Record<EditorAction, () => void> = {
    tool_select: () => handlers.setTool("select"),
    tool_arrow: () => handlers.setTool("arrow"),
    tool_rect: () => handlers.setTool("rect"),
    tool_step: () => handlers.setTool("step"),
    tool_text: () => handlers.setTool("text"),
    tool_highlight: () => handlers.setTool("highlight"),
    tool_pen: () => handlers.setTool("pen"),
    tool_blur: () => handlers.setTool("blur"),
    tool_crop: () => handlers.setTool("crop"),
    undo: handlers.undo,
    redo: handlers.redo,
    delete_selected: handlers.deleteSelected,
    copy: handlers.copy,
    save: handlers.save,
    save_as: handlers.saveAs,
    copy_text: handlers.copyText,
    pin: handlers.pin,
    delete_capture: handlers.deleteCapture,
    zoom_in: handlers.zoomIn,
    zoom_out: handlers.zoomOut,
    zoom_reset: handlers.zoomReset,
  };

  function onKeydown(event: KeyboardEvent) {
    if (handlers.isBlocked()) return;
    const typing = isTextField(event.target);

    if (event.key === "Escape") {
      if (typing || event.metaKey || event.ctrlKey || event.altKey) return;
      event.preventDefault();
      if (!event.repeat) handlers.escape();
      return;
    }

    const action = findEditorAction(event, resolveEditorShortcuts(saved()));
    if (!action) return;
    // While typing, only saving works, and never with keys that edit the text.
    if (typing && (!["save", "save_as"].includes(action) || belongsToTextField(event))) return;
    if (pressesButton(event)) return;

    event.preventDefault();
    if (!event.repeat || action === "delete_selected") commands[action]();
  }

  onMounted(() => window.addEventListener("keydown", onKeydown));
  onUnmounted(() => window.removeEventListener("keydown", onKeydown));
}

function isTextField(target: EventTarget | null): boolean {
  return target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement;
}

/** Space and Enter press the button that has the focus. */
function pressesButton(event: KeyboardEvent): boolean {
  return (
    event.target instanceof HTMLButtonElement &&
    (event.key === " " || event.key === "Enter") &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.altKey
  );
}
