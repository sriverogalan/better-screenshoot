import { afterEach, describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../i18n/index";
import PinView from "./PinView.vue";

const api = vi.hoisted(() => ({ closePinWindow: vi.fn(), takeKeyboard: vi.fn() }));

vi.mock("../lib/tauri", () => api);
vi.mock("vue-router", () => ({ useRoute: () => ({ query: { src: "/shots/a.png" } }) }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (path: string) => path }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "pin-1" }) }));

/** What Tauri's own script does with a click on a drag region. */
const startDragging = (event: Event) => event.stopImmediatePropagation();

describe("PinView", () => {
  afterEach(() => document.removeEventListener("mousedown", startDragging));

  it("asks for the keyboard when the image is clicked, so Esc closes it", async () => {
    document.addEventListener("mousedown", startDragging);
    const wrapper = mount(PinView, { global: { plugins: [i18n] }, attachTo: document.body });
    expect(api.takeKeyboard).not.toHaveBeenCalled();

    await wrapper.get("img").trigger("mousedown");
    expect(api.takeKeyboard).toHaveBeenCalledOnce();

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(api.closePinWindow).toHaveBeenCalledWith("pin-1");
    wrapper.unmount();
  });
});
