import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { DEFAULT_EDITOR_SHORTCUTS, DEFAULT_SETTINGS, type AppSettings } from "@better-screenshoot/shared-types";
import { i18n } from "../../i18n/index";
import { useSettingsStore } from "../../stores/settings";
import EditorShortcutsSection from "./EditorShortcutsSection.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: vi.fn() }));
import { invoke } from "@tauri-apps/api/core";

function mountSection(editor_shortcuts: AppSettings["editor_shortcuts"] = {}) {
  const pinia = createPinia();
  setActivePinia(pinia);
  useSettingsStore().settings = { ...DEFAULT_SETTINGS, editor_shortcuts };
  return mount(EditorShortcutsSection, { global: { plugins: [pinia, i18n] } });
}

function saved() {
  const calls = vi.mocked(invoke).mock.calls.filter(([command]) => command === "update_settings");
  return (calls[calls.length - 1]?.[1] as { settings: AppSettings } | undefined)?.settings.editor_shortcuts;
}

async function record(wrapper: ReturnType<typeof mountSection>, label: string, init: KeyboardEventInit) {
  const recorder = wrapper.get(`button[aria-label="${label}"]`);
  await recorder.trigger("click");
  await recorder.trigger("keydown", init);
  await flushPromises();
}

describe("EditorShortcutsSection", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (_command, args) => (args as { settings: AppSettings }).settings);
  });

  it("lists every editor action", () => {
    expect(mountSection().findAll("button[aria-pressed]")).toHaveLength(
      Object.keys(DEFAULT_EDITOR_SHORTCUTS).length,
    );
  });

  it("saves a single key, and forgets it when it is the original again", async () => {
    const wrapper = mountSection();
    await record(wrapper, "Pen", { key: "d", code: "KeyD" });
    expect(saved()).toEqual({ tool_pen: "D" });
    await record(wrapper, "Pen", { key: "p", code: "KeyP" });
    expect(saved()).toEqual({});
  });

  it("refuses keys used in the editor, by a global shortcut or by macOS", async () => {
    const wrapper = mountSection();
    await record(wrapper, "Pen", { key: "a", code: "KeyA" });
    expect(wrapper.text()).toContain("«Arrow»");
    await record(wrapper, "Pen", { key: "x", code: "KeyX", metaKey: true, shiftKey: true });
    expect(wrapper.text()).toContain("«Capture region»");
    await record(wrapper, "Pen", { key: "q", code: "KeyQ", metaKey: true });
    expect(wrapper.text()).toContain("macOS uses this combination");
    expect(saved()).toBeUndefined();
  });

  it("removes a shortcut with Backspace, except where Backspace is the shortcut", async () => {
    const wrapper = mountSection({ delete_selected: "X" });
    await record(wrapper, "Pen", { key: "Backspace", code: "Backspace" });
    expect(saved()).toEqual({ delete_selected: "X", tool_pen: "" });
    await record(wrapper, "Delete selection", { key: "Backspace", code: "Backspace" });
    expect(saved()).toEqual({ tool_pen: "" });
  });

  it("restores the original shortcuts", async () => {
    const wrapper = mountSection({ tool_pen: "D" });
    await wrapper.findAll("button").at(-1)!.trigger("click");
    expect(saved()).toEqual({});
  });
});
