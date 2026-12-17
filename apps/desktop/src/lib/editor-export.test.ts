import { describe, expect, it } from "vitest";
import type { Annotation, TextEditorState } from "./editor/types";
import { commitPendingText } from "./editor-export";

const baseLines: Annotation[] = [
  {
    id: "text-1",
    tool: "text",
    points: [],
    x: 10,
    y: 20,
    width: 0,
    height: 0,
    text: "hola",
    stroke: "#5b8def",
    strokeWidth: 3,
    fontSize: 18,
  },
  {
    id: "arrow-1",
    tool: "arrow",
    points: [0, 0, 100, 100],
    x: 0,
    y: 0,
    width: 0,
    height: 0,
    text: "",
    stroke: "#5b8def",
    strokeWidth: 3,
    fontSize: 18,
  },
];

describe("commitPendingText", () => {
  it("applies pending text and marks history as changed", () => {
    const editor: TextEditorState = { annotationId: "text-1", value: "  nuevo texto  " };

    const result = commitPendingText(editor, baseLines);

    expect(result.historyChanged).toBe(true);
    expect(result.lines.find((line) => line.id === "text-1")?.text).toBe("nuevo texto");
  });

  it("removes a text that was emptied, and that can be undone", () => {
    const editor: TextEditorState = { annotationId: "text-1", value: "   " };

    const result = commitPendingText(editor, baseLines);

    expect(result.historyChanged).toBe(true);
    expect(result.lines.some((line) => line.id === "text-1")).toBe(false);
    expect(result.lines).toHaveLength(1);
  });

  it("leaves no trace of a new text that was never written", () => {
    const fresh = baseLines.map((line) => ({ ...line, text: "" }));

    const result = commitPendingText({ annotationId: "text-1", value: "" }, fresh);

    expect(result.historyChanged).toBe(false);
    expect(result.lines).toHaveLength(1);
  });

  it("does not modify lines when annotation does not exist", () => {
    const editor: TextEditorState = { annotationId: "missing", value: "texto" };

    const result = commitPendingText(editor, baseLines);

    expect(result.historyChanged).toBe(false);
    expect(result.lines).toEqual(baseLines);
  });
});
