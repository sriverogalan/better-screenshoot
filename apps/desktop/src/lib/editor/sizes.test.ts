import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadSizes, pixelsPerPoint, saveSizes, stepSize } from "./sizes";
import { DEFAULT_EDITOR_STYLE } from "./types";

describe("pixelsPerPoint", () => {
  it("is the one of the screen for captures of an ordinary width", () => {
    expect(pixelsPerPoint(600, 2)).toBe(2);
    expect(pixelsPerPoint(1600, 2)).toBe(2);
  });

  it("grows with captures so wide that they are always seen reduced", () => {
    expect(pixelsPerPoint(3456, 2)).toBeCloseTo(3.456);
  });
});

describe("stepSize", () => {
  it("goes through the presets and stops at the limits", () => {
    expect(stepSize("fontSize", 24, 1)).toBe(26);
    expect(stepSize("fontSize", 24, -1)).toBe(22);
    expect(stepSize("strokeWidth", 1, -1)).toBe(1);
    expect(stepSize("stepSize", 200, 1)).toBe(200);
  });

  it("takes an odd size back to the scale", () => {
    expect(stepSize("fontSize", 24.7, 1)).toBe(26);
    expect(stepSize("fontSize", 24.7, -1)).toBe(24);
  });
});

describe("saved sizes", () => {
  let store: Record<string, string>;
  beforeEach(() => {
    store = {};
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => store[key] ?? null,
      setItem: (key: string, value: string) => (store[key] = value),
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it("come back the next time", () => {
    saveSizes({ strokeWidth: 9, fontSize: 40, stepSize: 60 });
    expect(loadSizes()).toEqual({ strokeWidth: 9, fontSize: 40, stepSize: 60 });
  });

  it("are the standard ones when there is nothing that can be used", () => {
    const { strokeWidth, fontSize, stepSize: step } = DEFAULT_EDITOR_STYLE;
    const standard = { strokeWidth, fontSize, stepSize: step };
    expect(loadSizes()).toEqual(standard);
    for (const saved of ["not json", "null", '{"fontSize":"big"}']) {
      store["editor-sizes"] = saved;
      expect(loadSizes()).toEqual(standard);
    }
    store["editor-sizes"] = '{"fontSize":9000}';
    expect(loadSizes().fontSize).toBe(200);
  });
});
