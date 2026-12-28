import type {
  Annotation,
  DisplayLayout,
  DraftAnnotation,
  EditorStyle,
} from "./types";
import {
  MIN_CROP_SIZE,
  MIN_DRAW_SIZE,
  TEXT_FONT_FAMILY,
  TEXT_FONT_WEIGHT,
  TEXT_LINE_HEIGHT,
} from "./types";

export interface PointerPosition {
  x: number;
  y: number;
}

export interface NormalizedRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Space kept around the image. */
export const CANVAS_PADDING = 28;
/** A whole capture shown this much smaller than at full width cannot be read. */
const READABLE_SHARE = 0.5;
export const MAX_ZOOM = 8;

export interface DisplayLayoutInput {
  /** Visible area of the capture, in image pixels. */
  source: NormalizedRect;
  host: { width: number; height: number };
  pixelRatio?: number;
  /** Screen points per image pixel chosen by the user, or how to fit the image. */
  zoom?: number | Fit;
  /** Where the user moved the image to; `null` centres it. */
  pan?: PointerPosition | null;
}

/** `auto` shows all of a capture, or the full width of a long one, which is scrolled. */
export type Fit = "auto" | "width" | "whole";

/** Scale that fits a capture in the window, never larger than it was on screen. */
export function fitScale(
  source: { width: number; height: number },
  host: { width: number; height: number },
  pixelRatio = 1,
  fit: Fit = "auto",
): number {
  const availW = Math.max(host.width - CANVAS_PADDING * 2, 1);
  const availH = Math.max(host.height - CANVAS_PADDING * 2, 1);
  const width = Math.min(availW / source.width, 1 / pixelRatio);
  const whole = Math.min(width, availH / source.height);
  if (fit === "auto") return whole < width * READABLE_SHARE ? width : whole;
  return fit === "width" ? width : whole;
}

/** Centres an image that fits, and keeps one that does not from leaving the view. */
function placeAxis(display: number, host: number, wanted: number | undefined): number {
  if (display + CANVAS_PADDING * 2 <= host) return (host - display) / 2;
  const start = CANVAS_PADDING;
  return Math.min(Math.max(wanted ?? start, host - CANVAS_PADDING - display), start);
}

export function computeDisplayLayout({
  source,
  host,
  pixelRatio = 1,
  zoom = "auto",
  pan = null,
}: DisplayLayoutInput): DisplayLayout {
  const hostW = Math.max(host.width, 1);
  const hostH = Math.max(host.height, 1);
  const scale =
    typeof zoom === "number"
      ? zoom
      : fitScale(source, { width: hostW, height: hostH }, pixelRatio, zoom);
  const displayW = source.width * scale;
  const displayH = source.height * scale;

  return {
    stageWidth: Math.round(hostW),
    stageHeight: Math.round(hostH),
    scale,
    offsetX: placeAxis(displayW, hostW, pan?.x),
    offsetY: placeAxis(displayH, hostH, pan?.y),
    displayW,
    displayH,
    zoomPercent: Math.round(scale * pixelRatio * 100),
    imageWidth: source.width,
    imageHeight: source.height,
    sourceX: source.x,
    sourceY: source.y,
  };
}

export function getImagePointer(
  stageX: number,
  stageY: number,
  layout: DisplayLayout,
): PointerPosition | null {
  if (layout.scale <= 0) return null;

  const x = (stageX - layout.offsetX) / layout.scale;
  const y = (stageY - layout.offsetY) / layout.scale;

  if (x < 0 || y < 0 || x > layout.imageWidth || y > layout.imageHeight) {
    return null;
  }

  return { x, y };
}

/**
 * Pointer in full-image coordinates, adding back the cropped origin. Annotations live in
 * full-image space so a later crop or re-crop never shifts what was already drawn.
 */
export function getSourcePointer(
  stageX: number,
  stageY: number,
  layout: DisplayLayout,
): PointerPosition | null {
  const local = getImagePointer(stageX, stageY, layout);
  if (!local) return null;
  return { x: local.x + layout.sourceX, y: local.y + layout.sourceY };
}

/** Like `getSourcePointer`, but a point outside the image lands on its edge. */
export function getClampedSourcePointer(
  stageX: number,
  stageY: number,
  layout: DisplayLayout,
): PointerPosition {
  const local = clampPointToImage(
    {
      x: (stageX - layout.offsetX) / layout.scale,
      y: (stageY - layout.offsetY) / layout.scale,
    },
    layout.imageWidth,
    layout.imageHeight,
  );
  return { x: local.x + layout.sourceX, y: local.y + layout.sourceY };
}

export function normalizeRect(
  x: number,
  y: number,
  width: number,
  height: number,
): NormalizedRect {
  return {
    x: width < 0 ? x + width : x,
    y: height < 0 ? y + height : y,
    width: Math.abs(width),
    height: Math.abs(height),
  };
}

export function isAnnotationTooSmall(annotation: DraftAnnotation): boolean {
  if (annotation.tool === "arrow") {
    const [x1, y1, x2, y2] = annotation.points;
    const dx = Math.abs(x2 - x1);
    const dy = Math.abs(y2 - y1);
    return dx < MIN_DRAW_SIZE && dy < MIN_DRAW_SIZE;
  }

  if (
    annotation.tool === "rect" ||
    annotation.tool === "highlight" ||
    annotation.tool === "blur" ||
    annotation.tool === "crop"
  ) {
    return (
      Math.abs(annotation.width) < MIN_DRAW_SIZE &&
      Math.abs(annotation.height) < MIN_DRAW_SIZE
    );
  }

  if (annotation.tool === "pen") {
    if (annotation.points.length < 4) return true;
    let minX = annotation.points[0];
    let maxX = annotation.points[0];
    let minY = annotation.points[1];
    let maxY = annotation.points[1];
    for (let i = 2; i < annotation.points.length; i += 2) {
      minX = Math.min(minX, annotation.points[i]);
      maxX = Math.max(maxX, annotation.points[i]);
      minY = Math.min(minY, annotation.points[i + 1]);
      maxY = Math.max(maxY, annotation.points[i + 1]);
    }
    return (
      maxX - minX < MIN_DRAW_SIZE && maxY - minY < MIN_DRAW_SIZE
    );
  }

  return false;
}

export function createAnnotation(
  partial: Partial<Annotation> & Pick<Annotation, "tool">,
  style: EditorStyle,
): Annotation {
  const fill =
    partial.tool === "highlight"
      ? partial.fill ?? style.stroke
      : partial.fill;

  return {
    id: partial.id ?? crypto.randomUUID(),
    tool: partial.tool,
    points: partial.points ?? [],
    x: partial.x ?? 0,
    y: partial.y ?? 0,
    width: partial.width ?? 0,
    height: partial.height ?? 0,
    text: partial.text ?? "",
    stroke: partial.stroke ?? style.stroke,
    strokeWidth: partial.strokeWidth ?? style.strokeWidth,
    fontSize: partial.fontSize ?? style.fontSize,
    fill,
    blurMode: partial.blurMode,
    blurCell: partial.blurCell,
    step: partial.step,
  };
}

export function cloneAnnotations(annotations: Annotation[]): Annotation[] {
  return JSON.parse(JSON.stringify(annotations)) as Annotation[];
}

/** Size a text takes on the canvas, in the same units as `fontSize`. */
export function measureTextBlock(
  text: string,
  fontSize: number,
): { width: number; height: number } {
  const lines = text.split("\n");
  const height = lines.length * fontSize * TEXT_LINE_HEIGHT;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) return { width: fontSize, height };

  ctx.font = `${TEXT_FONT_WEIGHT} ${fontSize}px ${TEXT_FONT_FAMILY}`;
  const width = Math.max(...lines.map((line) => ctx.measureText(line).width));
  return { width, height };
}

export function isLightColor(hex: string): boolean {
  const value = hex.replace("#", "");
  if (value.length !== 6) return false;
  const [r, g, b] = [0, 2, 4].map((at) => Number.parseInt(value.slice(at, at + 2), 16));
  return (r * 299 + g * 587 + b * 114) / 1000 > 160;
}

/** Outline colour that keeps text of `color` readable on any background. */
export function textHaloColor(color: string): string {
  return isLightColor(color) ? "#14181C" : "#FFFFFF";
}

export function offsetPoints(
  points: number[],
  dx: number,
  dy: number,
): number[] {
  return points.map((value, index) =>
    index % 2 === 0 ? value + dx : value + dy,
  );
}

export function applyAnnotationDragEnd(
  annotation: Annotation,
  nodeX: number,
  nodeY: number,
): { changed: boolean } {
  if (annotation.tool === "arrow" || annotation.tool === "pen") {
    if (nodeX === 0 && nodeY === 0) {
      return { changed: false };
    }
    annotation.points = offsetPoints(annotation.points, nodeX, nodeY);
    return { changed: true };
  }

  if (annotation.tool === "text" || annotation.tool === "step") {
    if (nodeX === annotation.x && nodeY === annotation.y) {
      return { changed: false };
    }
    annotation.x = nodeX;
    annotation.y = nodeY;
    return { changed: true };
  }

  if (
    annotation.tool === "rect" ||
    annotation.tool === "highlight" ||
    annotation.tool === "blur"
  ) {
    const rect = normalizeRect(
      nodeX,
      nodeY,
      annotation.width,
      annotation.height,
    );
    if (
      rect.x === annotation.x &&
      rect.y === annotation.y &&
      rect.width === annotation.width &&
      rect.height === annotation.height
    ) {
      return { changed: false };
    }
    annotation.x = rect.x;
    annotation.y = rect.y;
    annotation.width = rect.width;
    annotation.height = rect.height;
    return { changed: true };
  }

  return { changed: false };
}

/** Next badge number for a new step marker: one past the highest in use. */
export function nextStepNumber(annotations: Annotation[]): number {
  const highest = annotations
    .filter((item) => item.tool === "step")
    .reduce((max, item) => Math.max(max, item.step ?? 0), 0);
  return highest + 1;
}

/**
 * Renumbers step badges after a deletion, so a sequence never shows a gap
 * (1, 3, 4 becomes 1, 2, 3).
 */
export function renumberSteps(annotations: Annotation[]): Annotation[] {
  let next = 1;
  return annotations.map((item) => {
    if (item.tool !== "step") return item;
    const step = next;
    next += 1;
    // Reuse the same array when nothing moves, so history snapshots stay stable.
    return item.step === step ? item : { ...item, step };
  });
}

/** Clamps a point to the image bounds. */
export function clampPointToImage(
  point: PointerPosition,
  imageWidth: number,
  imageHeight: number,
): PointerPosition {
  return {
    x: Math.min(Math.max(point.x, 0), imageWidth),
    y: Math.min(Math.max(point.y, 0), imageHeight),
  };
}

/** A crop is only applied when both sides are large enough to be deliberate. */
export function isCropLargeEnough(rect: NormalizedRect): boolean {
  return rect.width >= MIN_CROP_SIZE && rect.height >= MIN_CROP_SIZE;
}
