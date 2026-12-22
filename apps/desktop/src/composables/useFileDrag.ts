/** How far the mouse moves with the button down before it is a drag and not a click. */
const DRAG_DISTANCE = 4;

/**
 * Listeners for an element that can be dragged out of the app as a file.
 *
 * The drag starts from the mouse movement and not from the page's own `dragstart`. Started
 * from there, the thumbnail's drag reached other apps with an empty pasteboard, so nothing
 * was dropped. The element must not be `draggable`.
 */
export function useFileDrag(start: () => void) {
  let pressedAt: { x: number; y: number } | null = null;

  return {
    pointerdown(event: PointerEvent) {
      pressedAt = event.button === 0 ? { x: event.clientX, y: event.clientY } : null;
    },
    pointermove(event: PointerEvent) {
      if (!pressedAt) return;
      if (event.buttons !== 1) {
        pressedAt = null;
        return;
      }
      const distance = Math.hypot(event.clientX - pressedAt.x, event.clientY - pressedAt.y);
      if (distance < DRAG_DISTANCE) return;
      pressedAt = null;
      start();
    },
    pointerup() {
      pressedAt = null;
    },
    dragstart(event: Event) {
      event.preventDefault();
    },
  };
}
