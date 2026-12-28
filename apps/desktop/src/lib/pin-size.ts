export interface Size {
  width: number;
  height: number;
}

/** Which way a handle pulls: -1 is left or up, 1 is right or down, 0 is not at all. */
export interface Handle {
  x: -1 | 0 | 1;
  y: -1 | 0 | 1;
}

/** The corners go last: they are on top of the edges. */
export const PIN_HANDLES: readonly Handle[] = [
  { x: 0, y: -1 },
  { x: 0, y: 1 },
  { x: -1, y: 0 },
  { x: 1, y: 0 },
  { x: -1, y: -1 },
  { x: 1, y: -1 },
  { x: -1, y: 1 },
  { x: 1, y: 1 },
];

const STEP = 1.25;

/** The next size for a button or a key. The original size is always one of the steps. */
export function stepScale(scale: number, direction: 1 | -1): number {
  const next = direction === 1 ? scale * STEP : scale / STEP;
  const nearOriginal = Math.abs(scale - 1) < 0.01;
  const passesOriginal = (scale - 1) * (next - 1) < 0;
  return !nearOriginal && passesOriginal ? 1 : next;
}

/** The size a handle leads to after moving the pointer, in the same shape as `start`. */
export function dragSize(start: Size, handle: Handle, movedX: number, movedY: number): Size {
  const pulled = movedX * handle.x * start.width + movedY * handle.y * start.height;
  const diagonal = (handle.x * start.width) ** 2 + (handle.y * start.height) ** 2;
  // Never zero or less, which is not a size. The app sets the real minimum.
  const scale = Math.max(1 + pulled / diagonal, 0.01);
  return { width: start.width * scale, height: start.height * scale };
}

/** The point opposite to a handle, which must not move. */
export function opposite(handle: Handle): readonly [number, number] {
  return [(1 - handle.x) / 2, (1 - handle.y) / 2];
}
