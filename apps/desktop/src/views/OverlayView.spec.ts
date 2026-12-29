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

    expect(completeRegionSelection).toHaveBeenCalledWith("scroll", 7, expect.anything());
    expect(root.classes()).not.toContain("bg-black/30");
    expect(wrapper.html()).not.toContain("box-shadow");
  });

  it("hands over a still region in screen points", async () => {
    regionSelectorState.mockResolvedValue({ ...state, tool: "area" });
    const root = mount(OverlayView).get('[role="application"]');
    await flushPromises();
    (root.element as HTMLElement).setPointerCapture = vi.fn();
    expect(root.text()).toBe("overlay.hint");
    for (const [type, clientX, clientY] of [["pointerdown", 200, 150], ["pointerup", 10, 20]] as const) {
      root.element.dispatchEvent(new MouseEvent(type, { button: 0, clientX, clientY }));
      await flushPromises();
    }
    expect(completeRegionSelection).toHaveBeenCalledWith("area", 7, { x: 10, y: 20, width: 190, height: 130 });
  });

  it("leaves nothing painted once cancelled", async () => {
    const { root } = await open();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flushPromises();
    expect(cancelRegionSelector).toHaveBeenCalled();
    expect(root.classes()).not.toContain("bg-black/30");
  });
});
