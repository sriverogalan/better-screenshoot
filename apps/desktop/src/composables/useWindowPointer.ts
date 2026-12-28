import { onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { setPointerShape } from "../lib/tauri";

/** Windows that are used while another app is in front. See `pointer.rs`. */
const FLOATING = /^(pin-|thumbnail-|recorder$|menubar$)/;

/** Whether the pointer is over this window. `:hover` misses it while another app is in front. */
export const pointerIsOver = ref(false);

/**
 * Follows the pointer over a floating window, also while the user is in another app. The webview
 * does not follow it there, so the shape the styles ask for is passed on to macOS. Once per window, from the app.
 */
export function useWindowPointer() {
  const appWindow = getCurrentWindow();
  let shape: string | null = null;
  let stop: Promise<() => void> | null = null;

  function follow(point: [number, number] | null) {
    pointerIsOver.value = point !== null;
    if (!point) {
      shape = null;
      return;
    }
    const element = document.elementFromPoint(...point);
    const next = element ? getComputedStyle(element).cursor : "default";
    if (next === shape) return;
    shape = next;
    void setPointerShape(next);
  }

  onMounted(() => {
    if (!FLOATING.test(appWindow.label)) return;
    stop = appWindow.listen<[number, number] | null>("window-pointer", ({ payload }) =>
      follow(payload),
    );
  });
  onUnmounted(() => void stop?.then((unlisten) => unlisten()));
}
