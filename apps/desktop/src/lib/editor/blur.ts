import type { BlurMode } from "./types";
import { normalizeRect } from "./utils";

/** Edge length of each mosaic cell in source pixels. */
export const PIXELATE_BLOCK_SIZE = 10;
/** Blur radius, in source pixels. */
export const BLUR_RADIUS = 12;
/**
 * Box-blur passes. Three passes of a box blur approximate a gaussian closely enough
 * that text is unreadable, which is the point.
 */
export const BLUR_PASSES = 3;

/**
 * Obscures a rectangular region of `sourceImage` and returns a PNG data URL.
 *
 * Coordinates are in the source image's native pixel space. `pixelate` is a mosaic,
 * which hides text reliably; `blur` is a gaussian-like blur that looks softer but can
 * leave very large text faintly readable, so mosaic stays the default.
 */
export async function createObscuredRegionDataUrl(
  sourceImage: HTMLImageElement,
  x: number,
  y: number,
  width: number,
  height: number,
  mode: BlurMode = "pixelate",
): Promise<string> {
  return mode === "blur"
    ? createBlurredRegionDataUrl(sourceImage, x, y, width, height, BLUR_RADIUS)
    : createPixelatedRegionDataUrl(sourceImage, x, y, width, height);
}

/**
 * Pixelates a rectangular region of `sourceImage` (mosaic) and returns a PNG data URL.
 * Coordinates are in the source image's native pixel space.
 */
export async function createPixelatedRegionDataUrl(
  sourceImage: HTMLImageElement,
  x: number,
  y: number,
  width: number,
  height: number,
  blockSize = PIXELATE_BLOCK_SIZE,
): Promise<string> {
  const rect = normalizeRect(x, y, width, height);
  const sx = Math.round(rect.x);
  const sy = Math.round(rect.y);
  const sw = Math.round(rect.width);
  const sh = Math.round(rect.height);

  if (sw < 1 || sh < 1) {
    return "";
  }

  const cell = Math.max(2, Math.round(blockSize));
  const smallW = Math.max(1, Math.ceil(sw / cell));
  const smallH = Math.max(1, Math.ceil(sh / cell));

  const small = document.createElement("canvas");
  small.width = smallW;
  small.height = smallH;
  const smallCtx = small.getContext("2d");
  if (!smallCtx) return "";

  smallCtx.imageSmoothingEnabled = false;
  smallCtx.drawImage(sourceImage, sx, sy, sw, sh, 0, 0, smallW, smallH);

  const canvas = document.createElement("canvas");
  canvas.width = sw;
  canvas.height = sh;
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";

  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(small, 0, 0, smallW, smallH, 0, 0, sw, sh);

  return canvas.toDataURL("image/png");
}

/**
 * Blurs a rectangular region of `sourceImage` and returns a PNG data URL.
 *
 * The blur is computed on pixel data rather than with `ctx.filter`, because the macOS
 * webview (WKWebView) ignores that property: using it would produce a sharp image that
 * looks like the region was never hidden.
 */
export async function createBlurredRegionDataUrl(
  sourceImage: HTMLImageElement,
  x: number,
  y: number,
  width: number,
  height: number,
  radius = BLUR_RADIUS,
): Promise<string> {
  const rect = normalizeRect(x, y, width, height);
  const sx = Math.round(rect.x);
  const sy = Math.round(rect.y);
  const sw = Math.round(rect.width);
  const sh = Math.round(rect.height);

  if (sw < 1 || sh < 1) {
    return "";
  }

  const canvas = document.createElement("canvas");
  canvas.width = sw;
  canvas.height = sh;
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";

  ctx.drawImage(sourceImage, sx, sy, sw, sh, 0, 0, sw, sh);

  const imageData = ctx.getImageData(0, 0, sw, sh);
  boxBlurRgba(imageData.data, sw, sh, Math.max(1, Math.round(radius)), BLUR_PASSES);
  ctx.putImageData(imageData, 0, 0);

  return canvas.toDataURL("image/png");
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
