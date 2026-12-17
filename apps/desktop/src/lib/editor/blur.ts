import type { BlurMode } from "./types";
import { normalizeRect } from "./utils";

/** Edge length of each mosaic cell, in screen points. */
export const PIXELATE_BLOCK_SIZE = 10;
/**
 * Box-blur passes. Three passes of a box blur approximate a gaussian closely enough
 * that text is unreadable, which is the point.
 */
export const BLUR_PASSES = 3;
/** Radius used on the reduced copy of the region. */
const REDUCED_BLUR_RADIUS = 3;

/**
 * Obscures a rectangular region of `sourceImage`.
 *
 * Coordinates and `cell` are in the image's own pixels. `pixelate` is a mosaic, which
 * hides text reliably; `blur` looks softer but can leave very large text faintly
 * readable, so the mosaic stays the default.
 */
export function createObscuredRegion(
  sourceImage: HTMLImageElement,
  x: number,
  y: number,
  width: number,
  height: number,
  mode: BlurMode = "pixelate",
  cell = PIXELATE_BLOCK_SIZE,
): HTMLCanvasElement | null {
  const rect = normalizeRect(x, y, width, height);
  const sx = Math.round(rect.x);
  const sy = Math.round(rect.y);
  const sw = Math.round(rect.width);
  const sh = Math.round(rect.height);
  if (sw < 1 || sh < 1) return null;

  // Both modes work on a reduced copy. For the mosaic each of its pixels is one cell. For
  // the blur it makes a full-screen region instant, and drops detail for good.
  const step = Math.max(2, Math.round(mode === "blur" ? cell / 3 : cell));
  const smallW = Math.max(1, Math.ceil(sw / step));
  const smallH = Math.max(1, Math.ceil(sh / step));

  const small = document.createElement("canvas");
  small.width = smallW;
  small.height = smallH;
  const smallCtx = small.getContext("2d");
  const canvas = document.createElement("canvas");
  canvas.width = sw;
  canvas.height = sh;
  const ctx = canvas.getContext("2d");
  if (!smallCtx || !ctx) return null;

  // Each reduced pixel is the average of what it covers, not a sample of it.
  const soft = mode === "blur";
  smallCtx.imageSmoothingEnabled = true;
  smallCtx.imageSmoothingQuality = "high";
  smallCtx.drawImage(sourceImage, sx, sy, sw, sh, 0, 0, smallW, smallH);
  if (soft) {
    // Computed on pixel data rather than with `ctx.filter`: the macOS webview ignores
    // that property, and the region would look untouched.
    const pixels = smallCtx.getImageData(0, 0, smallW, smallH);
    boxBlurRgba(pixels.data, smallW, smallH, REDUCED_BLUR_RADIUS, BLUR_PASSES);
    smallCtx.putImageData(pixels, 0, 0);
  }

  ctx.imageSmoothingEnabled = soft;
  ctx.drawImage(small, 0, 0, smallW, smallH, 0, 0, sw, sh);
  return canvas;
}

/**
 * Separable box blur over RGBA pixel data, run `passes` times.
 *
 * Alpha is blurred too, so a region that includes transparency stays consistent. Pure
 * array maths, which keeps it testable without a real canvas.
 */
export function boxBlurRgba(
  data: Uint8ClampedArray,
  width: number,
  height: number,
  radius: number,
  passes = BLUR_PASSES,
): void {
  if (width < 1 || height < 1 || radius < 1) return;

  const channels = 4;
  const stride = width * channels;
  const scratch = new Uint8ClampedArray(data.length);

  for (let pass = 0; pass < Math.max(1, passes); pass += 1) {
    blurRows(data, scratch, width, height, radius, stride, channels);
    blurColumns(scratch, data, width, height, radius, stride, channels);
  }
}

/** Horizontal pass: each pixel becomes the mean of `radius` neighbours on its row. */
function blurRows(
  source: Uint8ClampedArray,
  target: Uint8ClampedArray,
  width: number,
  height: number,
  radius: number,
  stride: number,
  channels: number,
): void {
  for (let y = 0; y < height; y += 1) {
    const rowStart = y * stride;
    for (let channel = 0; channel < channels; channel += 1) {
      let sum = 0;
      let count = 0;

      // Prime the window with the left edge, clamped.
      for (let offset = -radius; offset <= radius; offset += 1) {
        const x = Math.min(Math.max(offset, 0), width - 1);
        sum += source[rowStart + x * channels + channel];
        count += 1;
      }

      for (let x = 0; x < width; x += 1) {
        target[rowStart + x * channels + channel] = sum / count;

        const leaving = Math.min(Math.max(x - radius, 0), width - 1);
        const entering = Math.min(Math.max(x + radius + 1, 0), width - 1);
        sum += source[rowStart + entering * channels + channel] -
          source[rowStart + leaving * channels + channel];
      }
    }
  }
}

/** Vertical pass: same running average, down each column. */
function blurColumns(
  source: Uint8ClampedArray,
  target: Uint8ClampedArray,
  width: number,
  height: number,
  radius: number,
  stride: number,
  channels: number,
): void {
  for (let x = 0; x < width; x += 1) {
    const columnOffset = x * channels;
    for (let channel = 0; channel < channels; channel += 1) {
      let sum = 0;
      let count = 0;

      for (let offset = -radius; offset <= radius; offset += 1) {
        const y = Math.min(Math.max(offset, 0), height - 1);
        sum += source[y * stride + columnOffset + channel];
        count += 1;
      }

      for (let y = 0; y < height; y += 1) {
        target[y * stride + columnOffset + channel] = sum / count;

        const leaving = Math.min(Math.max(y - radius, 0), height - 1);
        const entering = Math.min(Math.max(y + radius + 1, 0), height - 1);
        sum += source[entering * stride + columnOffset + channel] -
          source[leaving * stride + columnOffset + channel];
      }
    }
  }
}
