import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick, ref } from "vue";
import { withSetup } from "../test-utils/with-setup";
import { CANVAS_PADDING, computeDisplayLayout } from "../lib/editor/utils";
import { useAnnotationEditing, type CanvasMouseEvent } from "./useAnnotationEditing";
import { useEditorHistory } from "./useEditorHistory";

/** A 2x capture of 800×600 shown at half size, with its corner at the padding. */
function setup() {
  return withSetup(() => {
    const history = useEditorHistory();
    history.initHistory();
    const editing = useAnnotationEditing({
      canvasHost: ref(null),
      layout: ref(
        computeDisplayLayout({
          source: { x: 0, y: 0, width: 800, height: 600 },
          host: { width: 400 + CANVAS_PADDING * 2, height: 300 + CANVAS_PADDING * 2 },
        }),
      ),
      imagePixelsPerPoint: () => 2,
      history,
    });
    return { history, editing };
  });
}

/** Point over the image, in screen points from its corner. */
function mouse(x: number, y: number, name = ""): CanvasMouseEvent {
  return {
    evt: new MouseEvent("mouse", { clientX: x + CANVAS_PADDING, clientY: y + CANVAS_PADDING }),
    target: { getClassName: () => (name ? "Text" : "Stage"), name: () => name } as never,
  };
}

describe("useAnnotationEditing", () => {
  let unmount: () => void;
  let history: ReturnType<typeof setup>[0]["history"];
  let editing: ReturnType<typeof setup>[0]["editing"];

  beforeEach(() => {
    [{ history, editing }, unmount] = setup();
  });
  afterEach(() => {
    unmount();
    vi.restoreAllMocks();
  });

  async function click(x: number, y: number, name = "") {
    editing.onStagePress(mouse(x, y, name));
    editing.onStageClick(mouse(x, y, name));
    await nextTick();
  }

  function drag(from: [number, number], to: [number, number]) {
    editing.onStagePress(mouse(...from));
    window.dispatchEvent(
      new MouseEvent("mousemove", {
        clientX: to[0] + CANVAS_PADDING,
        clientY: to[1] + CANVAS_PADDING,
      }),
    );
    window.dispatchEvent(new MouseEvent("mouseup"));
  }

  it("lets the user write where they click, and keeps the text", async () => {
    editing.setTool("text");
    await click(100, 50);
    expect(editing.textEditor.value).not.toBeNull();

    editing.updateText("Hola");
    await nextTick();
    expect(editing.textEditor.value?.value).toBe("Hola");

    editing.commitTextEdit();
    expect(history.annotations.value).toHaveLength(1);
    expect(history.annotations.value[0]).toMatchObject({ text: "Hola", x: 200 });
    expect(history.hasUnsavedEdits.value).toBe(true);
  });

  it("finishes a text with a click elsewhere, without starting another", async () => {
    editing.setTool("text");
    await click(100, 50);
    editing.updateText("Uno");

    await click(200, 200);

    expect(editing.textEditor.value).toBeNull();
    expect(history.annotations.value.map((item) => item.text)).toEqual(["Uno"]);
  });

  it("leaves nothing behind when no text was written", async () => {
    editing.setTool("text");
    await click(100, 50);
    editing.commitTextEdit();

    expect(history.annotations.value).toHaveLength(0);
    expect(history.hasUnsavedEdits.value).toBe(false);
  });

  it("changes the colour of the text being written", async () => {
    editing.setTool("text");
    await click(100, 50);
    editing.updateText("Azul");
    editing.setStyle({ stroke: "#1F4E79" });

    expect(editing.textEditor.value?.value).toBe("Azul");
    editing.commitTextEdit();
    expect(history.annotations.value[0].stroke).toBe("#1F4E79");
  });

  it("keeps a size of its own when a shape is selected and gets another colour", () => {
    editing.setTool("rect");
    editing.setStyle({ strokeWidth: 9 });
    drag([10, 10], [60, 40]);
    const [shape] = history.annotations.value;
    editing.setStyle({ strokeWidth: 2 });

    editing.setTool("select");
    editing.select(shape.id);
    expect(editing.editorStyle.value.strokeWidth).toBe(9);
    editing.setStyle({ stroke: "#1F4E79" });
    expect(history.annotations.value[0]).toMatchObject({ strokeWidth: 18, stroke: "#1F4E79" });
  });

  it("leaves the text size alone when another kind of shape is selected", () => {
    editing.setTool("rect");
    drag([10, 10], [60, 40]);
    editing.setStyle({ fontSize: 56 });
    editing.select(history.annotations.value[0].id);
    expect(editing.editorStyle.value.fontSize).toBe(56);
  });

  it("changes the size of a numbered step", async () => {
    editing.setTool("step");
    editing.setStyle({ stepSize: 48 });
    await click(50, 50);
    expect(history.annotations.value[0]).toMatchObject({ width: 96, height: 96 });

    editing.setTool("select");
    editing.select(history.annotations.value[0].id);
    editing.setStyle({ stepSize: 24 });
    expect(history.annotations.value[0]).toMatchObject({ width: 48, height: 48, x: 100 });
  });

  it("draws with the size seen on screen, whatever the resolution", () => {
    editing.setTool("rect");
    drag([10, 10], [60, 40]);

    expect(history.annotations.value[0]).toMatchObject({
      x: 20,
      y: 20,
      width: 100,
      height: 60,
      strokeWidth: editing.editorStyle.value.strokeWidth * 2,
    });
  });

  it("ends a drag released outside the window at the edge of the image", () => {
    editing.setTool("rect");
    drag([300, 200], [5000, 5000]);

    expect(history.annotations.value[0]).toMatchObject({ width: 200, height: 200 });
    expect(editing.draft.value).toBeNull();
  });

  it("starts at the edge when the press is just outside the image", () => {
    editing.setTool("crop");
    drag([-15, -10], [100, 100]);

    expect(history.crop.value).toEqual({ x: 0, y: 0, width: 200, height: 200 });
  });

  it("crops in both directions and goes back to selecting", () => {
    editing.setTool("crop");
    drag([200, 150], [100, 50]);

    expect(history.crop.value).toEqual({ x: 200, y: 100, width: 200, height: 200 });
    expect(editing.activeTool.value).toBe("select");
  });

  it("moves only the end of the arrow that is dragged", () => {
    editing.setTool("arrow");
    drag([10, 10], [60, 40]);
    const { id } = history.annotations.value[0];

    editing.moveArrowEnd(id, 1, { x: 300, y: 310 }, true);

    expect(history.annotations.value[0].points).toEqual([20, 20, 300, 310]);
    history.undo();
    expect(history.annotations.value[0].points).toEqual([20, 20, 120, 80]);
  });
});
