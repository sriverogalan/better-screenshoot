import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { DEFAULT_HOTKEYS, DEFAULT_SETTINGS, type AppSettings } from "@better-screenshoot/shared-types";
import { i18n } from "../../i18n/index";
import { useSettingsStore } from "../../stores/settings";
import HotkeysSettingsSection from "./HotkeysSettingsSection.vue";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

import { invoke } from "@tauri-apps/api/core";

let failures: string[] = [];

function mountSection(hotkeys: Partial<AppSettings["hotkeys"]> = {}, isReplaceMode = false) {
  const pinia = createPinia();
  setActivePinia(pinia);
  const store = useSettingsStore();
  store.settings = { ...DEFAULT_SETTINGS, hotkeys: { ...DEFAULT_HOTKEYS, ...hotkeys } };
  return mount(HotkeysSettingsSection, {
    props: { isReplaceMode },
    global: { plugins: [pinia, i18n] },
  });
}

function savedSettings(): AppSettings | undefined {
  const call = vi
    .mocked(invoke)
    .mock.calls.find(([command]) => command === "update_settings");
  return (call?.[1] as { settings: AppSettings } | undefined)?.settings;
}

describe("HotkeysSettingsSection", () => {
  beforeEach(() => {
    failures = [];
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      if (command === "get_hotkey_failures") return failures;
      if (command === "update_settings") return (args as { settings: AppSettings }).settings;
      return undefined;
    });
  });

  it("refuses a combination another action uses, and names it", async () => {
    const wrapper = mountSection();
    await flushPromises();
    const recorders = wrapper.findAll("button[aria-pressed]");
    // Capture GIF gets ⌘⇧X, which belongs to Capture region.
    const gif = recorders[3]!;
    await gif.trigger("click");
    await gif.trigger("keydown", { key: "x", code: "KeyX", metaKey: true, shiftKey: true });
    await flushPromises();

    expect(savedSettings()).toBeUndefined();
    expect(wrapper.text()).toContain("«Capture region»");
  });

  it("flags two actions that already share a saved shortcut", async () => {
    const wrapper = mountSection({ capture_gif: DEFAULT_HOTKEYS.capture_area });
    await flushPromises();
    expect(wrapper.text()).toContain("«Record GIF»");
    expect(wrapper.text()).toContain("«Capture region»");
    expect(savedSettings()).toBeUndefined();
  });

  it("shows on its row a shortcut macOS did not accept", async () => {
    failures = ["capture_window"];
    const wrapper = mountSection();
    await flushPromises();
    expect(wrapper.text()).toContain("macOS did not accept this shortcut");
  });

  it("flags a saved shortcut without ⌘, ⌃ or ⌥ but keeps it", async () => {
    const wrapper = mountSection({ capture_scroll: "A" });
    await flushPromises();
    expect(wrapper.text()).toContain("this key stops working in other apps");
    expect(wrapper.text()).toContain("A");
    expect(savedSettings()).toBeUndefined();
  });

  it("offers to repeat the last region, off until the user sets a shortcut", async () => {
    const wrapper = mountSection();
    await flushPromises();
    const repeat = wrapper.get('button[aria-label="Repeat last region"]');
    expect(repeat.text()).toBe("No shortcut");
    await repeat.trigger("click");
    await repeat.trigger("keydown", { key: "F6", code: "F6" });
    await flushPromises();
    expect(savedSettings()?.hotkeys).toEqual({ ...DEFAULT_HOTKEYS, capture_repeat: "F6" });
  });

  it("restores the original shortcuts", async () => {
    const wrapper = mountSection({ capture_gif: "F5", open_history: "" });
    await flushPromises();
    const restore = wrapper.findAll("button").find((button) =>
      button.text().includes("Restore default shortcuts"),
    )!;
    await restore.trigger("click");
    await flushPromises();
    expect(savedSettings()?.hotkeys).toEqual(DEFAULT_HOTKEYS);
  });

  it("keeps the shortcuts locked by «Replace system captures» when restoring", async () => {
    const wrapper = mountSection(
      { capture_area: "Command+Shift+4", capture_screen: "Command+Shift+3", capture_gif: "F5" },
      true,
    );
    await flushPromises();
    const restore = wrapper.findAll("button").find((button) =>
      button.text().includes("Restore default shortcuts"),
    )!;
    await restore.trigger("click");
    await flushPromises();
    expect(savedSettings()?.hotkeys).toEqual({
      ...DEFAULT_HOTKEYS,
      capture_area: "Command+Shift+4",
      capture_screen: "Command+Shift+3",
    });
  });
});
