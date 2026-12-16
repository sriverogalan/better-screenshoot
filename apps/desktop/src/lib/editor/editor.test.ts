import { describe, expect, it } from "vitest";
import { DEFAULT_EDITOR_STYLE } from "./types";
import {
  applyAnnotationDragEnd,
  clampRectToImage,
  cloneAnnotations,
  computeDisplayLayout,
  createAnnotation,
  getImagePointer,
  getSourcePointer,
  isAnnotationTooSmall,
  isCropLargeEnough,
  nextStepNumber,
  normalizeRect,
  offsetPoints,
  renumberSteps,
  scaleArrowPoints,
} from "./utils";

describe("editor utils", () => {
  it("computes display layout with centered offsets", () => {
    const layout = computeDisplayLayout(800, 600, 400, 300);
    expect(layout.scale).toBe(0.5);
    expect(layout.displayW).toBe(400);
    expect(layout.displayH).toBe(300);
    expect(layout.offsetX).toBe(0);
    expect(layout.offsetY).toBe(0);
    expect(layout.zoomPercent).toBe(50);
  });

  it("converts stage pointer to image coordinates", () => {
    const layout = computeDisplayLayout(100, 100, 200, 200);
    const pointer = getImagePointer(60, 70, layout);
    expect(pointer).toEqual({ x: 30, y: 35 });
  });

  it("returns null for pointer outside image bounds", () => {
    const layout = computeDisplayLayout(100, 100, 200, 200);
    expect(getImagePointer(-5, 50, layout)).toBeNull();
    expect(getImagePointer(250, 50, layout)).toBeNull();
  });

  it("normalizes rectangles with negative width and height", () => {
    expect(normalizeRect(50, 50, -20, -30)).toEqual({
      x: 30,
      y: 20,
      width: 20,
      height: 30,
    });
  });

  it("detects annotations that are too small", () => {
    expect(
      isAnnotationTooSmall({
        tool: "arrow",
        points: [0, 0, 1, 1],
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        stroke: "#5b8def",
        strokeWidth: 3,
        fontSize: 18,
      }),
    ).toBe(true);

    expect(
      isAnnotationTooSmall({
        tool: "rect",
        points: [],
        x: 0,
        y: 0,
        width: 40,
        height: 20,
        stroke: "#5b8def",
        strokeWidth: 3,
        fontSize: 18,
      }),
    ).toBe(false);
  });

  it("creates annotations with style defaults", () => {
    const annotation = createAnnotation({ tool: "arrow", points: [0, 0, 10, 10] }, DEFAULT_EDITOR_STYLE);
    expect(annotation.stroke).toBe(DEFAULT_EDITOR_STYLE.stroke);
    expect(annotation.strokeWidth).toBe(DEFAULT_EDITOR_STYLE.strokeWidth);
    expect(annotation.fontSize).toBe(DEFAULT_EDITOR_STYLE.fontSize);
    expect(annotation.id).toBeTruthy();
  });

  it("clones annotations without shared references", () => {
    const source = [
      createAnnotation({ tool: "rect", x: 1, y: 2, width: 3, height: 4 }, DEFAULT_EDITOR_STYLE),
    ];
    const cloned = cloneAnnotations(source);
    cloned[0].x = 99;
    expect(source[0].x).toBe(1);
  });

  it("offsets and scales arrow points", () => {
    expect(offsetPoints([0, 0, 10, 10], 5, 5)).toEqual([5, 5, 15, 15]);
    expect(scaleArrowPoints([0, 0, 10, 0], 2, 1)).toEqual([-5, 0, 15, 0]);
  });

  it("persists absolute position when dragging rects", () => {
    const annotation = createAnnotation(
      { tool: "rect", x: 100, y: 80, width: 40, height: 20 },
      DEFAULT_EDITOR_STYLE,
    );

    const result = applyAnnotationDragEnd(annotation, 150, 120);

    expect(result).toEqual({ changed: true });
    expect(annotation.x).toBe(150);
    expect(annotation.y).toBe(120);
    expect(annotation.width).toBe(40);
    expect(annotation.height).toBe(20);
  });

  it("persists absolute position when dragging text", () => {
    const annotation = createAnnotation(
      { tool: "text", x: 100, y: 80, text: "Hola" },
      DEFAULT_EDITOR_STYLE,
    );

    const result = applyAnnotationDragEnd(annotation, 150, 120);

    expect(result).toEqual({ changed: true });
    expect(annotation.x).toBe(150);
    expect(annotation.y).toBe(120);
  });

  it("offsets arrow points when dragging line nodes", () => {
    const annotation = createAnnotation(
      { tool: "arrow", points: [0, 0, 10, 10] },
      DEFAULT_EDITOR_STYLE,
    );

    const result = applyAnnotationDragEnd(annotation, 5, 5);

    expect(result).toEqual({ changed: true });
    expect(annotation.points).toEqual([5, 5, 15, 15]);
  });

  it("returns unchanged when drag node position matches annotation", () => {
    const annotation = createAnnotation(
      { tool: "text", x: 100, y: 80, text: "Hola" },
      DEFAULT_EDITOR_STYLE,
    );

    const result = applyAnnotationDragEnd(annotation, 100, 80);

    expect(result).toEqual({ changed: false });
    expect(annotation.x).toBe(100);
    expect(annotation.y).toBe(80);
  });
});

describe("crop helpers", () => {
  it("reports the visible origin in the layout", () => {
    const layout = computeDisplayLayout(400, 300, 400, 300, 100, 50);
    expect(layout.sourceX).toBe(100);
    expect(layout.sourceY).toBe(50);
    expect(layout.imageWidth).toBe(400);
    expect(layout.imageHeight).toBe(300);
  });

  it("maps the pointer back to full-image coordinates after a crop", () => {
    // 400x300 crop shown 1:1 in an exactly matching host.
    const layout = computeDisplayLayout(400, 300, 400, 300, 1000, 500);
    expect(layout.scale).toBe(1);
    expect(layout.offsetX).toBe(0);
    expect(layout.offsetY).toBe(0);

    const pointer = getImagePointer(10, 20, layout);
    expect(pointer).toEqual({ x: 10, y: 20 });

    expect(getSourcePointer(10, 20, layout)).toEqual({
      x: 1010,
      y: 520,
    });
  });

  it("rejects a pointer outside the visible area", () => {
    const layout = computeDisplayLayout(100, 100, 200, 200, 0, 0);
    expect(getSourcePointer(-5, 50, layout)).toBeNull();
  });

  it("clamps a rectangle to the image bounds", () => {
    const clamped = clampRectToImage(
      { x: 90, y: 40, width: 50, height: 80 },
      100,
      100,
    );
    expect(clamped).toEqual({ x: 90, y: 40, width: 10, height: 60 });
  });

  it("keeps a rectangle that already fits", () => {
    const rect = { x: 10, y: 10, width: 20, height: 20 };
    expect(clampRectToImage(rect, 100, 100)).toEqual(rect);
  });

  it("treats a tiny crop as a misclick", () => {
    expect(isCropLargeEnough({ x: 0, y: 0, width: 5, height: 200 })).toBe(false);
    expect(isCropLargeEnough({ x: 0, y: 0, width: 200, height: 5 })).toBe(false);
    expect(isCropLargeEnough({ x: 0, y: 0, width: 200, height: 120 })).toBe(true);
  });
});

describe("numbered steps", () => {
  it("starts numbering at one", () => {
    expect(nextStepNumber([])).toBe(1);
  });

  it("continues after the highest badge even when order was changed", () => {
    const annotations = [
      createAnnotation({ tool: "step", step: 2 }, DEFAULT_EDITOR_STYLE),
      createAnnotation({ tool: "step", step: 7 }, DEFAULT_EDITOR_STYLE),
    ];
    expect(nextStepNumber(annotations)).toBe(8);
  });

  it("ignores non-step annotations when numbering", () => {
    const annotations = [
      createAnnotation({ tool: "rect" }, DEFAULT_EDITOR_STYLE),
      createAnnotation({ tool: "step", step: 3 }, DEFAULT_EDITOR_STYLE),
    ];
    expect(nextStepNumber(annotations)).toBe(4);
  });

  it("renumbers steps so a deletion never leaves a gap", () => {
    const annotations = [
      createAnnotation({ tool: "step", step: 1 }, DEFAULT_EDITOR_STYLE),
      createAnnotation({ tool: "rect" }, DEFAULT_EDITOR_STYLE),
      createAnnotation({ tool: "step", step: 3 }, DEFAULT_EDITOR_STYLE),
      createAnnotation({ tool: "step", step: 4 }, DEFAULT_EDITOR_STYLE),
    ];

    const renumbered = renumberSteps(annotations);
    const steps = renumbered.filter((item) => item.tool === "step");
    expect(steps.map((item) => item.step)).toEqual([1, 2, 3]);
  });

  it("keeps the same objects when numbering does not change", () => {
    const first = createAnnotation({ tool: "step", step: 1 }, DEFAULT_EDITOR_STYLE);
    const second = createAnnotation({ tool: "step", step: 2 }, DEFAULT_EDITOR_STYLE);
    const result = renumberSteps([first, second]);
    expect(result[0]).toBe(first);
    expect(result[1]).toBe(second);
  });
});
