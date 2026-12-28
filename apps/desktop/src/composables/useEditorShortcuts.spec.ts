import { afterEach, describe, expect, it, vi } from "vitest";
import { mount, type VueWrapper } from "@vue/test-utils";
import type { EditorShortcuts } from "@better-screenshoot/shared-types";
import { useEditorShortcuts } from "./useEditorShortcuts";

let wrapper: VueWrapper;

function editor(saved: Partial<EditorShortcuts> = {}) {
  const spies = {
    undo: vi.fn(), redo: vi.fn(), deleteSelected: vi.fn(), escape: vi.fn(), setTool: vi.fn(),
    copy: vi.fn(), save: vi.fn(), saveAs: vi.fn(), copyText: vi.fn(), pin: vi.fn(),
    deleteCapture: vi.fn(), zoomIn: vi.fn(), zoomOut: vi.fn(), zoomReset: vi.fn(),
    isBlocked: () => false,
  };
  wrapper = mount(
    { template: "<div><textarea /><button /></div>", setup: () => useEditorShortcuts(spies, () => saved) },
    { attachTo: document.body },
  );
  return spies;
}

describe("useEditorShortcuts", () => {
  afterEach(() => wrapper.unmount());

  it("runs the action with the shortcut the user chose", async () => {
    const spies = editor({ tool_pen: "D", pin: "CommandOrControl+Shift+P" });
    await wrapper.trigger("keydown", { key: "d" });
    expect(spies.setTool).toHaveBeenCalledWith("pen");
    await wrapper.trigger("keydown", { key: "p", metaKey: true, shiftKey: true });
    expect(spies.pin).toHaveBeenCalledOnce();
  });

  it("leaves the keyboard to the text being typed, except for saving", async () => {
    const spies = editor({ save_as: "D" });
    const text = wrapper.get("textarea");
    await text.trigger("keydown", { key: "a" });
    await text.trigger("keydown", { key: "d" });
    await text.trigger("keydown", { key: "c", metaKey: true });
    await text.trigger("keydown", { key: "Backspace" });
    expect(spies.setTool).not.toHaveBeenCalled();
    expect(spies.saveAs).not.toHaveBeenCalled();
    expect(spies.copy).not.toHaveBeenCalled();
    expect(spies.deleteSelected).not.toHaveBeenCalled();
    await text.trigger("keydown", { key: "s", metaKey: true });
    expect(spies.save).toHaveBeenCalledOnce();
  });

  it("lets Space press the focused button", async () => {
    const spies = editor({ copy: "Space" });
    await wrapper.get("button").trigger("keydown", { key: " ", code: "Space" });
    expect(spies.copy).not.toHaveBeenCalled();
    await wrapper.trigger("keydown", { key: " ", code: "Space" });
    expect(spies.copy).toHaveBeenCalledOnce();
  });

  it("keeps Esc fixed", async () => {
    const spies = editor();
    await wrapper.trigger("keydown", { key: "Escape" });
    expect(spies.escape).toHaveBeenCalledOnce();
  });
});
