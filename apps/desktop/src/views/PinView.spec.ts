import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { enableAutoUnmount, flushPromises, mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { i18n } from "../i18n/index";
import PinView from "./PinView.vue";

const api = vi.hoisted(() => ({
  closePinWindow: vi.fn(),
  resizePin: vi.fn(),
  takeKeyboard: vi.fn(),
}));
const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>());

vi.mock("../lib/tauri", () => api);
vi.mock("vue-router", () => ({
  useRoute: () => ({ query: { src: "/shots/a.png", width: "400", height: "300" } }),
}));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (path: string) => path }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: "pin-1",
    listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
      listeners.set(name, handler);
      return () => listeners.delete(name);
    },
  }),
}));

/** What Tauri's own script does with a click on a drag region. */
const startDragging = (event: Event) => event.stopImmediatePropagation();

const open = () => mount(PinView, { global: { plugins: [i18n] }, attachTo: document.body });

async function setWidth(width: number) {
  window.innerWidth = width;
  window.dispatchEvent(new Event("resize"));
  await nextTick();
}

async function pointerOver(over: boolean) {
  listeners.get("pin-pointer")!({ payload: over });
  await nextTick();
}

const press = (key: string, options: KeyboardEventInit = {}) =>
  window.dispatchEvent(new KeyboardEvent("keydown", { key, ...options }));

enableAutoUnmount(afterEach);

describe("PinView", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.resizePin.mockImplementation(async (_width, _height, scale) => scale);
    vi.spyOn(document, "hasFocus").mockReturnValue(false);
    window.innerWidth = 400;
  });

  afterEach(() => {
    document.removeEventListener("mousedown", startDragging);
    vi.restoreAllMocks();
  });

  it("asks for the keyboard when the image is clicked, so Esc closes it", async () => {
    document.addEventListener("mousedown", startDragging);
    const wrapper = open();
    expect(api.takeKeyboard).not.toHaveBeenCalled();

    await wrapper.get("img").trigger("mousedown");
    expect(api.takeKeyboard).toHaveBeenCalledOnce();

    press("Escape");
    expect(api.closePinWindow).toHaveBeenCalledWith("pin-1");
  });

  it("always shows the close button, and the size only when the user is on it", async () => {
    const wrapper = open();
    expect(wrapper.get("[data-test=close]").classes()).not.toContain("opacity-0");
    expect(wrapper.find("[data-test=size]").exists()).toBe(false);

    await pointerOver(true);
    expect(wrapper.find("[data-test=size]").exists()).toBe(true);
    await pointerOver(false);
    expect(wrapper.find("[data-test=size]").exists()).toBe(false);

    window.dispatchEvent(new Event("focus"));
    await nextTick();
    expect(wrapper.find("[data-test=size]").exists()).toBe(true);
  });

  it("keeps only the controls that fit on a small pin", async () => {
    const wrapper = open();
    await pointerOver(true);
    await setWidth(130);
    expect(wrapper.find("[data-test=larger]").exists()).toBe(true);
    expect(wrapper.find("[data-test=original]").exists()).toBe(false);
    await setWidth(90);
    expect(wrapper.find("[data-test=size]").exists()).toBe(false);
    expect(wrapper.find("[data-test=close]").exists()).toBe(true);
  });

  it("changes size with the buttons, held by the corner they are in", async () => {
    const wrapper = open();
    await pointerOver(true);
    await wrapper.get("[data-test=larger]").trigger("click");
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1.25, [1, 0], true);

    await flushPromises();
    expect(wrapper.get("[data-test=original]").text()).toBe("125%");
    await wrapper.get("[data-test=smaller]").trigger("click");
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1, [1, 0], true);

    await wrapper.get("[data-test=original]").trigger("click");
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1, [1, 0], true);
  });

  it("shows the size it really got when the screen has no room for more", async () => {
    api.resizePin.mockResolvedValue(1.1);
    const wrapper = open();
    await pointerOver(true);
    await wrapper.get("[data-test=larger]").trigger("click");
    await flushPromises();
    expect(wrapper.get("[data-test=original]").text()).toBe("110%");
  });

  it("changes size with the keyboard, with or without command", async () => {
    open();
    press("+", { metaKey: true });
    await flushPromises();
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1.25, [0.5, 0.5], true);
    press("-");
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1, [0.5, 0.5], true);
    press("0");
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 1, [0.5, 0.5], true);
    press("a");
    expect(api.resizePin).toHaveBeenCalledTimes(3);
  });

  it("follows a dragged corner until it is released", async () => {
    vi.stubGlobal("requestAnimationFrame", (run: () => void) => (run(), null));
    const wrapper = open();
    const corner = wrapper.get<HTMLElement>("[data-x='1'][data-y='1']");
    corner.element.setPointerCapture = vi.fn();
    const pointer = (type: string, screenX: number, screenY: number) =>
      corner.element.dispatchEvent(
        new MouseEvent(type, { button: 0, screenX, screenY, bubbles: true }),
      );

    pointer("pointerdown", 1000, 1000);
    pointer("pointermove", 1400, 1300);
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 2, [0, 0], false);

    pointer("pointerup", 1400, 1300);
    pointer("pointermove", 1000, 1000);
    expect(api.resizePin).toHaveBeenCalledOnce();
    vi.unstubAllGlobals();
  });

  it("follows a pinch from the size it had", () => {
    vi.stubGlobal("requestAnimationFrame", (run: () => void) => (run(), null));
    open();
    window.dispatchEvent(new Event("gesturestart"));
    window.dispatchEvent(Object.assign(new Event("gesturechange"), { scale: 0.5 }));
    expect(api.resizePin).toHaveBeenLastCalledWith(400, 300, 0.5, [0.5, 0.5], true);
    vi.unstubAllGlobals();
  });
});
