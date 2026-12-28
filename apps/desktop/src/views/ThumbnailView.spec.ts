import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { i18n } from "../i18n/index";
import ThumbnailView from "./ThumbnailView.vue";

const api = vi.hoisted(() => ({
  thumbnailState: vi.fn(),
  thumbnailReady: vi.fn(),
  closeThumbnail: vi.fn(),
  editThumbnail: vi.fn(),
  saveThumbnail: vi.fn(),
  copyCaptureFile: vi.fn(),
  pinCapture: vi.fn(),
  takeKeyboard: vi.fn(),
  captureFileSrc: (path: string) => path,
}));
const startDrag = vi.hoisted(() => vi.fn());

vi.mock("../lib/tauri", () => api);
vi.mock("@crabnebula/tauri-plugin-drag", () => ({ startDrag }));

function stateWith(inLibrary: boolean) {
  return {
    capture: {
      id: "a",
      file_path: "/shots/a.png",
      width: 800,
      height: 600,
      created_at: "",
      in_library: inLibrary,
      fresh: true,
    },
    drag_icon: "/cache/icon.png",
  };
}

describe("ThumbnailView", () => {
  let wrapper: VueWrapper;

  async function open(inLibrary = true) {
    api.thumbnailState.mockResolvedValue(stateWith(inLibrary));
    wrapper = mount(ThumbnailView, { global: { plugins: [i18n] } });
    await flushPromises();
  }

  const click = async (name: string) => {
    await wrapper.get(`[data-test=${name}]`).trigger("click");
    await flushPromises();
  };

  beforeEach(() => {
    vi.useFakeTimers();
    vi.resetAllMocks();
  });

  afterEach(() => {
    wrapper.unmount();
    vi.useRealTimers();
  });

  it("asks to be shown once the image is drawn", async () => {
    await open();
    expect(api.thumbnailReady).not.toHaveBeenCalled();
    await wrapper.get("img").trigger("load");
    expect(api.thumbnailReady).toHaveBeenCalled();
  });

  it("asks for the keyboard only when it is clicked", async () => {
    await open();
    expect(api.takeKeyboard).not.toHaveBeenCalled();
    window.dispatchEvent(new MouseEvent("mousedown"));
    expect(api.takeKeyboard).toHaveBeenCalled();
  });

  it("copies, says so and leaves", async () => {
    await open();
    await click("copy");
    expect(api.copyCaptureFile).toHaveBeenCalledWith("/shots/a.png");
    expect(api.closeThumbnail).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1000);
    expect(api.closeThumbnail).toHaveBeenCalledOnce();
  });

  it("stays, with the reason, when an action fails", async () => {
    await open();
    api.copyCaptureFile.mockRejectedValue(new Error("no"));
    await click("copy");
    await vi.advanceTimersByTimeAsync(5000);
    expect(wrapper.find("[role=alert]").exists()).toBe(true);
    expect(api.closeThumbnail).not.toHaveBeenCalled();
  });

  it("offers to save only what is not saved yet", async () => {
    await open(true);
    expect(wrapper.find("[data-test=save]").exists()).toBe(false);
    wrapper.unmount();

    await open(false);
    api.saveThumbnail.mockResolvedValue(stateWith(true));
    await click("save");
    expect(api.saveThumbnail).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(1000);
    expect(api.closeThumbnail).toHaveBeenCalledOnce();
  });

  it("leaves after a drop and stays after a cancelled drag", async () => {
    await open();
    const image = wrapper.get("[data-test=drag]");
    expect(image.attributes("draggable")).toBeUndefined();
    const at = { button: 0, buttons: 1, clientY: 10 };
    image.element.dispatchEvent(new MouseEvent("pointerdown", { ...at, clientX: 10 }));
    image.element.dispatchEvent(new MouseEvent("pointermove", { ...at, clientX: 30 }));
    await flushPromises();
    const [options, onEvent] = startDrag.mock.calls[0];
    expect(options).toEqual({ item: ["/shots/a.png"], icon: "/cache/icon.png" });

    onEvent({ result: "Cancelled" });
    expect(api.closeThumbnail).not.toHaveBeenCalled();
    onEvent({ result: "Dropped" });
    expect(api.closeThumbnail).toHaveBeenCalledOnce();
  });

  it("pins the capture before leaving", async () => {
    await open();
    await click("pin");
    expect(api.pinCapture).toHaveBeenCalledWith("/shots/a.png");
    expect(api.closeThumbnail).toHaveBeenCalledOnce();
  });
});
