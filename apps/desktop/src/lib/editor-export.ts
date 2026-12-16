import type { Annotation, ImageRect, TextEditorState } from "./editor/types";

export interface CommitPendingTextResult {
  lines: Annotation[];
  historyChanged: boolean;
}

/** Ends a text edit. Text left empty removes its annotation. */
export function commitPendingText(
  editor: TextEditorState,
  lines: Annotation[],
): CommitPendingTextResult {
  const annotation = lines.find((line) => line.id === editor.annotationId);
  if (!annotation) {
    return { lines, historyChanged: false };
  }

  const text = editor.value.trim();
  if (text === "") {
    return {
      lines: lines.filter((line) => line.id !== editor.annotationId),
      // A new annotation that never had text leaves no trace.
      historyChanged: annotation.text !== "",
    };
  }
  if (text === annotation.text) {
    return { lines, historyChanged: false };
  }
  return {
    lines: lines.map((line) =>
      line.id === editor.annotationId ? { ...line, text } : line,
    ),
    historyChanged: true,
  };
}

export interface ExportLayout {
  scale: number;
  offsetX: number;
  offsetY: number;
  displayW: number;
  displayH: number;
}

export interface AnnotationLayer {
  toCanvas: (config: {
    pixelRatio: number;
    x: number;
    y: number;
    width: number;
    height: number;
  }) => HTMLCanvasElement;
}

/**
 * Composes the capture with its annotations, at the capture's own resolution.
 *
 * `source` is the part of the original image being kept: all of it, or the cropped area.
 */
export function composeCapture(
  baseImage: HTMLImageElement,
  annotationLayer: AnnotationLayer,
  layout: ExportLayout,
  source: ImageRect,
): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(source.width));
  canvas.height = Math.max(1, Math.round(source.height));
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    throw new Error("Could not prepare export");
  }

  // 1:1 copy of the kept area.
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(
    baseImage,
    source.x,
    source.y,
    source.width,
    source.height,
    0,
    0,
    canvas.width,
    canvas.height,
  );

  // The layer is drawn again at full resolution, whatever the zoom on screen.
  const overlay = annotationLayer.toCanvas({
    pixelRatio: 1 / layout.scale,
    x: layout.offsetX,
    y: layout.offsetY,
    width: layout.displayW,
    height: layout.displayH,
  });
  ctx.imageSmoothingEnabled = true;
  ctx.drawImage(overlay, 0, 0);
  return canvas;
}

export async function canvasToPng(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/png"),
  );
  if (!blob) throw new Error("Could not encode the image");
  return new Uint8Array(await blob.arrayBuffer());
}
