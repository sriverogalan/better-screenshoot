import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../../i18n/index";
import AppHotkeyRecorder from "./AppHotkeyRecorder.vue";

async function recording(modelValue = "CommandOrControl+Shift+X") {
  const wrapper = mount(AppHotkeyRecorder, {
    props: { modelValue },
    global: { plugins: [i18n] },
  });
  await wrapper.trigger("click");
  return wrapper;
}

describe("AppHotkeyRecorder", () => {
  it("takes the focus when clicked, which WebKit does not do by itself", async () => {
    const wrapper = mount(AppHotkeyRecorder, {
      props: { modelValue: "" },
      global: { plugins: [i18n] },
      attachTo: document.body,
    });
    await wrapper.trigger("click");
    expect(document.activeElement).toBe(wrapper.element);
    wrapper.unmount();
  });

  it("records a combination with ⌘, ⌃ or ⌥", async () => {
    const wrapper = await recording();
    await wrapper.trigger("keydown", { key: "4", code: "Digit4", ctrlKey: true, shiftKey: true });
    expect(wrapper.emitted("update:modelValue")).toEqual([["Control+Shift+4"]]);
  });

  it("does not record a key alone, and keeps listening", async () => {
    const wrapper = await recording();
    await wrapper.trigger("keydown", { key: "a", code: "KeyA" });
    await wrapper.trigger("keydown", { key: "X", code: "KeyX", shiftKey: true });
    expect(wrapper.emitted("update:modelValue")).toBeUndefined();
    expect(wrapper.attributes("aria-pressed")).toBe("true");
    expect(wrapper.text()).toContain("⌘, ⌃");

    await wrapper.trigger("keydown", { key: "a", code: "KeyA", altKey: true });
    expect(wrapper.emitted("update:modelValue")).toEqual([["Option+A"]]);
  });

  it("records a function key alone", async () => {
    const wrapper = await recording();
    await wrapper.trigger("keydown", { key: "F6", code: "F6" });
    expect(wrapper.emitted("update:modelValue")).toEqual([["F6"]]);
  });

  it("lets Tab move focus instead of recording it", async () => {
    const wrapper = await recording();
    const event = new KeyboardEvent("keydown", { key: "Tab", code: "Tab", cancelable: true });
    wrapper.element.dispatchEvent(event);
    await wrapper.vm.$nextTick();
    expect(event.defaultPrevented).toBe(false);
    expect(wrapper.emitted("update:modelValue")).toBeUndefined();
    expect(wrapper.attributes("aria-pressed")).toBe("false");
  });

  it("removes the shortcut with Backspace", async () => {
    const wrapper = await recording();
    await wrapper.trigger("keydown", { key: "Backspace", code: "Backspace" });
    expect(wrapper.emitted("update:modelValue")).toEqual([[""]]);
  });

  it("cancels with Esc without changing anything", async () => {
    const wrapper = await recording();
    await wrapper.trigger("keydown", { key: "Escape", code: "Escape" });
    expect(wrapper.emitted("update:modelValue")).toBeUndefined();
    expect(wrapper.attributes("aria-pressed")).toBe("false");
  });
});
