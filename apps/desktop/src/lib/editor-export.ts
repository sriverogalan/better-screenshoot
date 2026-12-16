import { loadHtmlImage } from "./load-capture-image";
import type { Annotation, ImageRect, TextEditorState } from "./editor/types";

export interface CommitPendingTextResult {
  lines: Annotation[];
  historyChanged: boolean;
}

export function commitPendingText(
  editor: TextEditorState,
  lines: Annotation[],
): CommitPendingTextResult {
  const annotation = lines.find((line) => line.id === editor.annotationId);
  const trimmed = editor.value.trim();

  if (!annotation) {
    return { lines, historyChanged: false };
  }

  if (trimmed === "") {
    return {
      lines: lines.filter((line) => line.id !== editor.annotationId),
      historyChanged: false,
    };
  }

  const updated = lines.map((line) =>
    line.id === editor.annotationId ? { ...line, text: trimmed } : line,
  );
  return { lines: updated, historyChanged: true };
}

export interface ExportLayout {
  scale: number;
  offsetX: number;
  offsetY: number;
  displayW: number;
  displayH: number;
  sourceX: number;
  sourceY: number;
}

export interface AnnotationLayer {
  toDataURL: (config: {
    pixelRatio: number;
    x: number;
    y: number;
    width: number;
    height: number;
  }) => string;
}

/**
 * Composes the capture with its annotations.
 *
 * `sourceRect` is the part of the original image that is being kept: the whole image
 * before a crop, the cropped area after. `nativeWidth`/`nativeHeight` are that area's
 * real pixel size, so a crop never resamples the capture.
 */
export async function compositeCaptureExport(
  baseImage: HTMLImageElement,
  annotationLayer: AnnotationLayer,
  layout: ExportLayout,
  nativeWidth: number,
  nativeHeight: number,
  sourceRect: ImageRect = { x: 0, y: 0, width: nativeWidth, height: nativeHeight },
): Promise<string> {
  const { scale, offsetX, offsetY, displayW, displayH } = layout;
  const pixelRatio = scale > 0 ? 1 / scale : 1;

  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(nativeWidth));
  canvas.height = Math.max(1, Math.round(nativeHeight));
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    throw new Error("Could not prepare export");
  }

  // 1:1 blit of the kept area — disable smoothing to keep native sharpness.
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(
    baseImage,
    sourceRect.x,
    sourceRect.y,
    sourceRect.width,
    sourceRect.height,
    0,
    0,
    canvas.width,
    canvas.height,
  );

  const annotationsDataUrl = annotationLayer.toDataURL({
    pixelRatio,
    x: offsetX,
    y: offsetY,
    width: displayW,
    height: displayH,
  });

  const overlay = await loadHtmlImage(annotationsDataUrl);
  // Soft edges on vector strokes look better with smoothing on.
  ctx.imageSmoothingEnabled = true;
  ctx.drawImage(overlay, 0, 0, canvas.width, canvas.height);

  return canvas
    .toDataURL("image/png")
    .replace(/^data:image\/png;base64,/, "");
}
