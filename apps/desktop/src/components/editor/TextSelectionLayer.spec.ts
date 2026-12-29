// @vitest-environment jsdom
import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import { i18n } from "../../i18n/index";
import type { DisplayLayout } from "../../lib/editor/types";
import { placeWords, type WordRange } from "../../lib/editor/text-selection";
import TextSelectionLayer from "./TextSelectionLayer.vue";

const box = (text: string, x: number, y: number) => ({ text, x, y, width: 0.2, height: 0.1 });
const words = placeWords(
  [
    { paragraph_start: true, words: [box("a", 0, 0), box("b", 0.25, 0), box("c", 0.5, 0)] },
    { paragraph_start: false, words: [box("d", 0, 0.5), box("e", 0.25, 0.5)] },
  ],
  1000,
  400,
);

/** A crop that starts at (300, 200) of the capture, at half its size on screen. */
const layout: DisplayLayout = {
  stageWidth: 700,
  stageHeight: 400,
  scale: 0.5,
  offsetX: 40,
  offsetY: 30,
  displayW: 500,
  displayH: 200,
  zoomPercent: 50,
  imageWidth: 1000,
  imageHeight: 400,
  sourceX: 300,
  sourceY: 200,
};

function open(picked: WordRange[] = []) {
  const wrapper = mount(TextSelectionLayer, {
    props: {
      words,
      layout,
      modelValue: picked,
      "onUpdate:modelValue": (value: WordRange[]) => wrapper.setProps({ modelValue: value }),
    },
    global: { plugins: [i18n] },
  });
  return wrapper;
}

/** Screen position of the middle of a word. */
function middle(index: number) {
  const word = words[index];
  return {
    clientX: layout.offsetX + (word.x + word.width / 2) * layout.scale,
    clientY: layout.offsetY + (word.y + word.height / 2) * layout.scale,
  };
}

type Wrapper = ReturnType<typeof open>;

async function press(wrapper: Wrapper, at: object, init: MouseEventInit = {}) {
  wrapper.element.dispatchEvent(new MouseEvent("mousedown", { detail: 1, ...at, ...init }));
  await wrapper.vm.$nextTick();
}

async function drag(wrapper: Wrapper, from: number, to: number, init: MouseEventInit = {}) {
  await press(wrapper, middle(from), init);
  window.dispatchEvent(new MouseEvent("mousemove", middle(to)));
  window.dispatchEvent(new MouseEvent("mouseup", middle(to)));
  await wrapper.vm.$nextTick();
}

describe("TextSelectionLayer", () => {
  it("lies over the visible part of the capture", () => {
    const frame = open().find('[aria-hidden="true"]').element as HTMLElement;
    expect(frame.style.left).toBe("40px");
    expect(frame.style.top).toBe("30px");
    expect(frame.style.width).toBe("500px");
    expect(frame.style.height).toBe("200px");
  });

  it("marks what was found, and what is picked", async () => {
    const wrapper = open();
    expect(wrapper.findAll('[data-test="found-text"]').length).toBeGreaterThan(0);
    expect(wrapper.findAll('[data-test="picked-text"]')).toHaveLength(0);
    await drag(wrapper, 0, 1);
    expect(wrapper.findAll('[data-test="picked-text"]').length).toBeGreaterThan(0);
  });

  it("picks from one word to another, in either direction", async () => {
    const wrapper = open();
    await drag(wrapper, 1, 3);
    expect(wrapper.props("modelValue")).toEqual([{ start: 1, end: 3 }]);
    await drag(wrapper, 2, 0);
    expect(wrapper.props("modelValue")).toEqual([{ start: 0, end: 2 }]);
  });

  it("adds another piece with ⌘", async () => {
    const wrapper = open();
    await drag(wrapper, 0, 0);
    await drag(wrapper, 0, 1);
    await drag(wrapper, 3, 4, { metaKey: true });
    expect(wrapper.props("modelValue")).toEqual([
      { start: 0, end: 1 },
      { start: 3, end: 4 },
    ]);
  });

  it("picks a word with two clicks and its line with three", async () => {
    const wrapper = open();
    await press(wrapper, middle(1), { detail: 2 });
    expect(wrapper.props("modelValue")).toEqual([{ start: 1, end: 1 }]);
    await press(wrapper, middle(1), { detail: 3 });
    expect(wrapper.props("modelValue")).toEqual([{ start: 0, end: 2 }]);
  });

  it("a click outside the text picks nothing", async () => {
    const wrapper = open([{ start: 0, end: 1 }]);
    await press(wrapper, { clientX: 600, clientY: 350 });
    expect(wrapper.props("modelValue")).toEqual([]);
  });

  it("stops picking when the button comes up", async () => {
    const wrapper = open();
    await drag(wrapper, 0, 1);
    window.dispatchEvent(new MouseEvent("mousemove", middle(4)));
    expect(wrapper.props("modelValue")).toEqual([{ start: 0, end: 1 }]);
  });
});
