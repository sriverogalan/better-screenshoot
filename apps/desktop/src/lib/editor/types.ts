export type Tool =
  | "select"
  | "arrow"
  | "rect"
  | "text"
  | "highlight"
  | "pen"
  | "blur"
  | "step"
  | "crop";

/** How a hidden region is obscured. */
export type BlurMode = "pixelate" | "blur";

export interface EditorStyle {
  stroke: string;
  strokeWidth: number;
  fontSize: number;
  blurMode: BlurMode;
}

export interface Annotation {
  id: string;
  tool: Tool;
  points: number[];
  x: number;
  y: number;
  width: number;
  height: number;
  text: string;
  stroke: string;
  strokeWidth: number;
  fontSize: number;
  fill?: string;
  blurImageDataUrl?: string;
  /** Set only for `blur`; older captures fall back to pixelate. */
  blurMode?: BlurMode;
  /** Set only for `step`: the badge number shown in the circle. */
  step?: number;
}

export interface DisplayLayout {
  stageWidth: number;
  stageHeight: number;
  scale: number;
  offsetX: number;
  offsetY: number;
  displayW: number;
  displayH: number;
  zoomPercent: number;
  imageWidth: number;
  imageHeight: number;
  /** Top-left of the visible region in image pixels (non-zero after a crop). */
  sourceX: number;
  sourceY: number;
}

export interface TextEditorState {
  annotationId: string;
  value: string;
}

export interface ImageRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const DEFAULT_EDITOR_STYLE: EditorStyle = {
  stroke: "#D23B2F",
  strokeWidth: 4,
  fontSize: 18,
  blurMode: "pixelate",
};

/** Fallback when the canvas host has not been measured yet (action bar). */
export const HEADER_HEIGHT = 52;
export const MIN_DRAW_SIZE = 4;
export const HIGHLIGHT_OPACITY = 0.35;

/** Diameter of a numbered step badge, in image pixels. */
export const STEP_BADGE_SIZE = 32;
/** A crop smaller than this on either side is treated as a misclick. */
export const MIN_CROP_SIZE = 24;

export const COLOR_PRESETS = [
  "#D23B2F",
  "#1F4E79",
  "#1F7A4D",
  "#E8B931",
  "#FFFFFF",
  "#14181C",
  "#9A3412",
  "#5C4D78",
] as const;

export const STROKE_WIDTHS = [2, 4, 6] as const;
export const FONT_SIZES = [14, 18, 24, 32] as const;

export type DraftAnnotation = Omit<Annotation, "id" | "text"> & {
  text?: string;
};
