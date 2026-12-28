import { DEFAULT_EDITOR_STYLE, SIZES, type EditorStyle, type SizeKey } from "./types";

export type EditorSizes = Pick<EditorStyle, SizeKey>;

const KEY = "editor-sizes";
const NAMES = Object.keys(SIZES) as SizeKey[];

/** Width in points that a capture has at most when its sizes are the ones on the screen. */
const REFERENCE_WIDTH = 1000;

/**
 * Image pixels per point of the style bar. It comes from the width of the capture and never
 * from its height or the window: the same size has to look the same in a long page, in a
 * piece of it and in a small window.
 */
export function pixelsPerPoint(imageWidth: number, pixelRatio: number): number {
  return Math.max(pixelRatio, imageWidth / REFERENCE_WIDTH);
}

export function clampSize(name: SizeKey, value: number): number {
  const { min, max } = SIZES[name];
  return Math.min(Math.max(value, min), max);
}

/** The next size for − or +, on the scale that has the presets on it when possible. */
export function stepSize(name: SizeKey, value: number, direction: 1 | -1): number {
  const { step } = SIZES[name];
  const steps = direction === 1 ? Math.floor(value / step) + 1 : Math.ceil(value / step) - 1;
  return clampSize(name, steps * step);
}

/** The sizes used last, which are the ones people want again. */
export function loadSizes(): EditorSizes {
  const { strokeWidth, fontSize, stepSize } = DEFAULT_EDITOR_STYLE;
  const sizes: EditorSizes = { strokeWidth, fontSize, stepSize };
  try {
    const saved = JSON.parse(window.localStorage?.getItem(KEY) ?? "{}") as Partial<EditorSizes>;
    for (const name of NAMES) {
      const value = saved?.[name];
      if (typeof value === "number" && Number.isFinite(value)) sizes[name] = clampSize(name, value);
    }
  } catch {
    // Nothing saved that can be read: the standard ones.
  }
  return sizes;
}

export function saveSizes({ strokeWidth, fontSize, stepSize }: EditorSizes) {
  try {
    window.localStorage?.setItem(KEY, JSON.stringify({ strokeWidth, fontSize, stepSize }));
  } catch {
    // They still last until the app closes.
  }
}
