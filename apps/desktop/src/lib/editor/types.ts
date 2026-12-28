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

/**
 * Sizes are in screen points when they come from the style bar, and in image pixels once
 * they are part of an annotation.
 */
export interface EditorStyle {
  stroke: string;
  strokeWidth: number;
  fontSize: number;
  /** Diameter of a numbered step badge. */
  stepSize: number;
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
  /** Set only for `blur`. */
  blurMode?: BlurMode;
  /** Set only for `blur`: mosaic cell, in image pixels. */
  blurCell?: number;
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
  /** 100 means one image pixel per screen pixel. */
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
  fontSize: 24,
  stepSize: 32,
  blurMode: "pixelate",
};

export const MIN_DRAW_SIZE = 4;
export const HIGHLIGHT_OPACITY = 0.35;

/** Text in the canvas and in the box it is typed in must look the same. */
export const TEXT_FONT_FAMILY = '"Libre Franklin", "Helvetica Neue", sans-serif';
export const TEXT_FONT_WEIGHT = "600";
export const TEXT_LINE_HEIGHT = 1.25;
/** Width of the outline that keeps text readable on any background, over the font size. */
export const TEXT_HALO_RATIO = 0.24;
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

export type SizeKey = "strokeWidth" | "fontSize" | "stepSize";

export interface SizeOptions {
  /** S, M, L and XL. */
  presets: readonly [number, number, number, number];
  min: number;
  max: number;
  /** What − and + change it by. */
  step: number;
}

export const SIZES: Record<SizeKey, SizeOptions> = {
  strokeWidth: { presets: [2, 4, 7, 12], min: 1, max: 40, step: 1 },
  fontSize: { presets: [16, 24, 36, 56], min: 8, max: 200, step: 2 },
  stepSize: { presets: [24, 32, 48, 72], min: 16, max: 200, step: 4 },
};

/** The size each tool draws with. The others have none. */
export const TOOL_SIZE: Partial<Record<Tool, SizeKey>> = {
  arrow: "strokeWidth",
  rect: "strokeWidth",
  pen: "strokeWidth",
  text: "fontSize",
  step: "stepSize",
};

export type DraftAnnotation = Omit<Annotation, "id" | "text"> & {
  text?: string;
};
