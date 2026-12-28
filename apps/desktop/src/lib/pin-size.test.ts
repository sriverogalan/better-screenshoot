import { describe, expect, it } from "vitest";
import { dragSize, opposite, stepScale } from "./pin-size";

const start = { width: 400, height: 300 };

describe("stepScale", () => {
  it("goes up and down from the original size and back to it", () => {
    expect(stepScale(1, 1)).toBe(1.25);
    expect(stepScale(1.25, -1)).toBe(1);
    expect(stepScale(1, -1)).toBe(0.8);
  });

  it("stops at the original size instead of jumping over it", () => {
    expect(stepScale(0.9, 1)).toBe(1);
    expect(stepScale(1.1, -1)).toBe(1);
  });

  it("does not get stuck when the size is off by a rounded point", () => {
    expect(stepScale(0.998, 1)).toBeGreaterThan(1.2);
    expect(stepScale(1.002, -1)).toBeLessThan(0.85);
  });
});

describe("dragSize", () => {
  it("follows a corner along its diagonal", () => {
    expect(dragSize(start, { x: 1, y: 1 }, 400, 300)).toEqual({ width: 800, height: 600 });
    expect(dragSize(start, { x: -1, y: -1 }, 200, 150)).toEqual({ width: 200, height: 150 });
  });

  it("keeps the shape when an edge is dragged", () => {
    expect(dragSize(start, { x: 1, y: 0 }, 200, 999)).toEqual({ width: 600, height: 450 });
    expect(dragSize(start, { x: 0, y: -1 }, 999, -300)).toEqual({ width: 800, height: 600 });
  });

  it("never turns inside out", () => {
    expect(dragSize(start, { x: 1, y: 0 }, -5000, 0).width).toBeGreaterThan(0);
  });
});

it("holds the pin by the side opposite to the handle", () => {
  expect(opposite({ x: 1, y: 1 })).toEqual([0, 0]);
  expect(opposite({ x: -1, y: 0 })).toEqual([1, 0.5]);
});
