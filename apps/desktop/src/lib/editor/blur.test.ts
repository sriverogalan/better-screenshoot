import { afterEach, describe, expect, it, vi } from "vitest";
import { BLUR_PASSES, boxBlurRgba, createObscuredRegion } from "./blur";

function mockImage(width: number, height: number): HTMLImageElement {
  return { width, height, naturalWidth: width, naturalHeight: height } as HTMLImageElement;
}

interface FakeCanvas {
  width: number;
  height: number;
  smoothing: boolean;
  drawn: number[];
}

/** jsdom has no canvas; this records what is drawn on each one. */
function fakeCanvases() {
  const canvases: FakeCanvas[] = [];
  const putImageData = vi.fn();
  const original = document.createElement.bind(document);
  vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
    if (tag !== "canvas") return original(tag);
    const canvas: FakeCanvas = { width: 0, height: 0, smoothing: true, drawn: [] };
    canvases.push(canvas);
    const context = {
      set imageSmoothingEnabled(value: boolean) {
        canvas.smoothing = value;
      },
      drawImage: (_: unknown, ...numbers: number[]) => {
        canvas.drawn = numbers;
      },
      getImageData: (_x: number, _y: number, w: number, h: number) => ({
        data: new Uint8ClampedArray(w * h * 4),
      }),
      putImageData,
    };
    return Object.assign(canvas, { getContext: () => context }) as unknown as HTMLElement;
  });
  return { canvases, putImageData };
}

describe("createObscuredRegion", () => {
  afterEach(() => vi.restoreAllMocks());

  it("returns nothing for an empty region", () => {
    expect(createObscuredRegion(mockImage(100, 100), 10, 10, 0, 0)).toBeNull();
  });

  it("keeps one pixel per mosaic cell and enlarges it without smoothing", () => {
    const { canvases, putImageData } = fakeCanvases();

    createObscuredRegion(mockImage(200, 200), 20, 10, 100, 50, "pixelate", 10);

    const [small, full] = canvases;
    expect([small.width, small.height]).toEqual([10, 5]);
    expect([full.width, full.height]).toEqual([100, 50]);
    expect(small.drawn).toEqual([20, 10, 100, 50, 0, 0, 10, 5]);
    expect(small.smoothing).toBe(true);
    expect(full.smoothing).toBe(false);
    expect(putImageData).not.toHaveBeenCalled();
  });

  it("blurs the pixels themselves when asked for a soft look", () => {
    const { canvases, putImageData } = fakeCanvases();

    createObscuredRegion(mockImage(200, 200), 0, 0, 90, 90, "blur", 30);

    expect(canvases[0].width).toBe(9);
    expect(putImageData).toHaveBeenCalledOnce();
  });

  it("accepts a region dragged up and to the left", () => {
    const { canvases } = fakeCanvases();

    createObscuredRegion(mockImage(200, 200), 100, 100, -40, -20, "pixelate", 10);

    expect(canvases[0].drawn.slice(0, 4)).toEqual([60, 80, 40, 20]);
  });
});

describe("boxBlurRgba", () => {
  /** Builds an RGBA buffer of solid `background` with a solid `blob` block in the middle. */
  function bufferWithBlock(
    width: number,
    height: number,
    blob: [number, number, number],
    background: [number, number, number] = [0, 0, 0],
    blockSize = 1,
  ): Uint8ClampedArray {
    const data = new Uint8ClampedArray(width * height * 4);
    const centerX = Math.floor(width / 2);
    const centerY = Math.floor(height / 2);
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const inside =
          Math.abs(x - centerX) < blockSize && Math.abs(y - centerY) < blockSize;
        const [r, g, b] = inside ? blob : background;
        const offset = (y * width + x) * 4;
        data[offset] = r;
        data[offset + 1] = g;
        data[offset + 2] = b;
        data[offset + 3] = 255;
      }
    }
    return data;
  }

  it("spreads a sharp edge into a gradient", () => {
    const data = bufferWithBlock(21, 21, [255, 255, 255], [0, 0, 0], 3);
    const before = data[(10 * 21 + 10) * 4];

    boxBlurRgba(data, 21, 21, 4, BLUR_PASSES);

    const after = data[(10 * 21 + 10) * 4];
    // The bright centre loses intensity as its energy spreads outwards.
    expect(after).toBeLessThan(before);
    expect(after).toBeGreaterThan(40);

    // A neighbour that was black now receives part of that light.
    const neighbour = data[(10 * 21 + 14) * 4];
    expect(neighbour).toBeGreaterThan(0);
  });

  it("keeps a uniform area unchanged", () => {
    const width = 12;
    const height = 12;
    const data = new Uint8ClampedArray(width * height * 4);
    for (let index = 0; index < data.length; index += 4) {
      data[index] = 90;
      data[index + 1] = 90;
      data[index + 2] = 90;
      data[index + 3] = 255;
    }

    boxBlurRgba(data, width, height, 5, BLUR_PASSES);

    for (let index = 0; index < data.length; index += 4) {
      expect(Math.abs(data[index] - 90)).toBeLessThanOrEqual(1);
      expect(data[index + 3]).toBe(255);
    }
  });

  it("preserves total brightness instead of darkening edges", () => {
    const width = 15;
    const height = 15;
    const data = bufferWithBlock(width, height, [200, 200, 200], [0, 0, 0], 4);

    let before = 0;
    for (let index = 0; index < data.length; index += 4) before += data[index];

    boxBlurRgba(data, width, height, 3, BLUR_PASSES);

    let after = 0;
    for (let index = 0; index < data.length; index += 4) after += data[index];

    // Clamped edges replicate pixels, so total light stays in the same ballpark.
    expect(Math.abs(after - before) / before).toBeLessThan(0.35);
  });

  it("ignores a zero radius and degenerate sizes", () => {
    const data = new Uint8ClampedArray([10, 20, 30, 255]);
    const copy = Uint8ClampedArray.from(data);
    boxBlurRgba(data, 1, 1, 0);
    expect(Array.from(data)).toEqual(Array.from(copy));

    boxBlurRgba(data, 0, 0, 5);
    expect(Array.from(data)).toEqual(Array.from(copy));
  });
});
