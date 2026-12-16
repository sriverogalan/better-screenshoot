import { describe, expect, it, vi } from "vitest";
import {
  BLUR_PASSES,
  PIXELATE_BLOCK_SIZE,
  boxBlurRgba,
  createBlurredRegionDataUrl,
  createObscuredRegionDataUrl,
  createPixelatedRegionDataUrl,
} from "./blur";

function mockImage(width: number, height: number): HTMLImageElement {
  return { width, height, naturalWidth: width, naturalHeight: height } as HTMLImageElement;
}

describe("createPixelatedRegionDataUrl", () => {
  it("returns empty string for zero-size region", async () => {
    const result = await createPixelatedRegionDataUrl(mockImage(100, 100), 10, 10, 0, 0);
    expect(result).toBe("");
  });

  it("draws a mosaic via downscale then nearest-neighbor upscale", async () => {
    const drawCalls: Array<{ w: number; h: number; dw: number; dh: number }> = [];
    const contexts: Array<{ imageSmoothingEnabled: boolean }> = [];

    const originalCreateElement = document.createElement.bind(document);
    vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      if (tag !== "canvas") return originalCreateElement(tag);
      const canvas = {
        width: 0,
        height: 0,
        getContext: () => {
          const ctx = {
            imageSmoothingEnabled: true,
            drawImage: (...args: unknown[]) => {
              // drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)
              if (args.length >= 9) {
                drawCalls.push({
                  w: args[3] as number,
                  h: args[4] as number,
                  dw: args[7] as number,
                  dh: args[8] as number,
                });
              }
            },
          };
          contexts.push(ctx);
          return ctx;
        },
        toDataURL: () => "data:image/png;base64,PIXELATED",
      };
      return canvas as unknown as HTMLCanvasElement;
    });

    const result = await createPixelatedRegionDataUrl(
      mockImage(200, 200),
      0,
      0,
      100,
      50,
      PIXELATE_BLOCK_SIZE,
    );

    expect(result).toBe("data:image/png;base64,PIXELATED");
    expect(contexts.length).toBe(2);
    expect(contexts.every((c) => c.imageSmoothingEnabled === false)).toBe(true);
    expect(drawCalls.length).toBe(2);
    expect(drawCalls[0].dw).toBe(Math.ceil(100 / PIXELATE_BLOCK_SIZE));
    expect(drawCalls[0].dh).toBe(Math.ceil(50 / PIXELATE_BLOCK_SIZE));
    expect(drawCalls[1].dw).toBe(100);
    expect(drawCalls[1].dh).toBe(50);

    vi.restoreAllMocks();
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

describe("createBlurredRegionDataUrl", () => {
  it("returns empty string for zero-size region", async () => {
    const result = await createBlurredRegionDataUrl(mockImage(100, 100), 0, 0, 0, 40);
    expect(result).toBe("");
  });

  it("reads pixels, blurs them, and writes them back", async () => {
    const width = 10;
    const height = 10;
    const pixels = new Uint8ClampedArray(width * height * 4);
    // A bright pixel in the middle so the blur has something to spread.
    pixels[(5 * width + 5) * 4] = 255;
    pixels[(5 * width + 5) * 4 + 3] = 255;

    const getImageData = vi.fn(() => ({ data: pixels, width, height }));
    const putImageData = vi.fn();
    const drawImage = vi.fn();

    const originalCreateElement = document.createElement.bind(document);
    vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      if (tag !== "canvas") return originalCreateElement(tag);
      return {
        width: 0,
        height: 0,
        getContext: () => ({ drawImage, getImageData, putImageData }),
        toDataURL: () => "data:image/png;base64,BLURRED",
      } as unknown as HTMLCanvasElement;
    });

    const result = await createBlurredRegionDataUrl(mockImage(40, 40), 0, 0, width, height, 3);

    expect(result).toBe("data:image/png;base64,BLURRED");
    // Only the region is copied, then its pixels are blurred in place.
    expect(drawImage).toHaveBeenCalledWith(expect.anything(), 0, 0, width, height, 0, 0, width, height);
    expect(getImageData).toHaveBeenCalledWith(0, 0, width, height);
    expect(putImageData).toHaveBeenCalledTimes(1);

    const centre = pixels[(5 * width + 5) * 4];
    expect(centre).toBeLessThan(255);
    expect(centre).toBeGreaterThan(0);

    vi.restoreAllMocks();
  });
});

describe("createObscuredRegionDataUrl", () => {
  it("uses the mosaic when the mode is pixelate", async () => {
    const originalCreateElement = document.createElement.bind(document);
    const getImageData = vi.fn();
    vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      if (tag !== "canvas") return originalCreateElement(tag);
      return {
        width: 0,
        height: 0,
        getContext: () => ({
          imageSmoothingEnabled: true,
          drawImage: () => {},
          getImageData,
        }),
        toDataURL: () => "data:image/png;base64,MOSAIC",
      } as unknown as HTMLCanvasElement;
    });

    await createObscuredRegionDataUrl(mockImage(300, 300), 0, 0, 60, 60, "pixelate");

    // The mosaic path never touches pixel data.
    expect(getImageData).not.toHaveBeenCalled();

    vi.restoreAllMocks();
  });

  it("uses the pixel blur when the mode is blur", async () => {
    const originalCreateElement = document.createElement.bind(document);
    const getImageData = vi.fn(() => ({
      data: new Uint8ClampedArray(20 * 20 * 4),
      width: 20,
      height: 20,
    }));
    vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      if (tag !== "canvas") return originalCreateElement(tag);
      return {
        width: 0,
        height: 0,
        getContext: () => ({ drawImage: () => {}, getImageData, putImageData: () => {} }),
        toDataURL: () => "data:image/png;base64,BLUR",
      } as unknown as HTMLCanvasElement;
    });

    await createObscuredRegionDataUrl(mockImage(300, 300), 0, 0, 20, 20, "blur");

    expect(getImageData).toHaveBeenCalled();

    vi.restoreAllMocks();
  });
});
