import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";

const completeRegionSelection = vi.fn();
const cancelRegionSelector = vi.fn();
const regionSelectorState = vi.fn();

vi.mock("../lib/tauri", () => ({
  completeRegionSelection: (...args: unknown[]) => completeRegionSelection(...args),
  cancelRegionSelector: () => cancelRegionSelector(),
  regionSelectorState: () => regionSelectorState(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("vue-i18n", () => ({ useI18n: () => ({ t: (key: string) => key }) }));

import OverlayView from "./OverlayView.vue";

const state = {
  tool: "scroll",
  display: { id: 7, width: window.innerWidth, height: window.innerHeight },
  windows: [
    { pid: 11, x: 300, y: 100, width: 200, height: 200 },
    { pid: 22, x: 100, y: 50, width: 600, height: 500 },
  ],
};

async function open() {
  regionSelectorState.mockResolvedValue(state);
  const wrapper = mount(OverlayView);
  await flushPromises();
  const root = wrapper.get('[role="application"]');
  (root.element as HTMLElement).setPointerCapture = vi.fn();
  return { wrapper, root };
}

describe("OverlayView", () => {
  beforeEach(() => vi.clearAllMocks());

  it("dims the screen while a region is being chosen", async () => {
    const { root } = await open();
    expect(root.classes()).toContain("bg-black/30");
  });

  it("leaves nothing painted once the region is chosen", async () => {
    const { wrapper, root } = await open();
    const send = async (type: string, clientX: number, clientY: number) => {
      root.element.dispatchEvent(new MouseEvent(type, { button: 0, clientX, clientY }));
      await flushPromises();
    };
    await send("pointerdown", 10, 10);
    await send("pointermove", 200, 150);
    expect(wrapper.html()).toContain("box-shadow");
    await send("pointerup", 200, 150);

    expect(completeRegionSelection).toHaveBeenCalledWith(
      "scroll",
      7,
      { x: 10, y: 10, width: 190, height: 140 },
      null,
    );
    expect(root.classes()).not.toContain("bg-black/30");
    expect(wrapper.html()).not.toContain("box-shadow");
  });

  it("hands over a still region in screen points", async () => {
    regionSelectorState.mockResolvedValue({ ...state, tool: "area", windows: [] });
    const root = mount(OverlayView).get('[role="application"]');
    await flushPromises();
    (root.element as HTMLElement).setPointerCapture = vi.fn();
    expect(root.text()).toBe("overlay.hint");
    for (const [type, clientX, clientY] of [["pointerdown", 200, 150], ["pointerup", 10, 20]] as const) {
      root.element.dispatchEvent(new MouseEvent(type, { button: 0, clientX, clientY }));
      await flushPromises();
    }
    expect(completeRegionSelection).toHaveBeenCalledWith("area", 7, { x: 10, y: 20, width: 190, height: 130 }, null);
  });

  it("picks the front window under a click, and a region with a drag over it", async () => {
    const { wrapper, root } = await open();
    const send = async (type: string, clientX: number, clientY: number) => {
      root.element.dispatchEvent(new MouseEvent(type, { button: 0, clientX, clientY }));
      await flushPromises();
    };
    await send("pointermove", 350, 150);
    expect(wrapper.html()).toContain("width: 200px");
    await send("pointerdown", 350, 150);
    await send("pointermove", 353, 151);
    await send("pointerup", 353, 151);
    const picked = { x: 300, y: 100, width: 200, height: 200 };
    expect(completeRegionSelection).toHaveBeenLastCalledWith("scroll", 7, picked, 11);
  });

  it("does nothing with a click outside any window", async () => {
    const { root } = await open();
    for (const type of ["pointerdown", "pointerup"]) {
      root.element.dispatchEvent(new MouseEvent(type, { button: 0, clientX: 5, clientY: 5 }));
    }
    await flushPromises();
    expect(completeRegionSelection).not.toHaveBeenCalled();
    expect(root.classes()).toContain("bg-black/30");
  });

  it("leaves nothing painted once cancelled", async () => {
    const { root } = await open();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flushPromises();
    expect(cancelRegionSelector).toHaveBeenCalled();
    expect(root.classes()).not.toContain("bg-black/30");
  });
});
