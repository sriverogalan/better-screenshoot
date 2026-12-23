import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { DEFAULT_SETTINGS, type SystemCaptureMode } from "@better-screenshoot/shared-types";
import { i18n } from "../../i18n/index";
import { useSettingsStore } from "../../stores/settings";
import CaptureModeSettingsSection from "./CaptureModeSettingsSection.vue";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  convertFileSrc: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";

describe("CaptureModeSettingsSection", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it.each<SystemCaptureMode>(["replace_system", "independent"])(
    "repairs the shortcuts without leaving %s mode",
    async (mode) => {
      const settings = { ...DEFAULT_SETTINGS, system_capture_mode: mode };
      const status = {
        mode,
        effective_mode: mode === "independent" ? "replace_system" : "independent",
        drift_detected: true,
        can_restore: true,
        system_shortcuts: [],
        app_hotkeys: settings.hotkeys,
        messageCode: "driftGeneric",
      };
      vi.mocked(invoke).mockImplementation(async (command) => {
        if (command === "get_system_capture_status") return status;
        if (command === "set_system_capture_mode") {
          return {
            messageCode: "systemCapturesReplaced",
            status: { ...status, drift_detected: false },
            settings,
          };
        }
        return undefined;
      });

      const pinia = createPinia();
      setActivePinia(pinia);
      useSettingsStore().settings = settings;
      const wrapper = mount(CaptureModeSettingsSection, { global: { plugins: [pinia, i18n] } });
      await flushPromises();

      const label = i18n.global.t("settings.repairState");
      await wrapper.findAll("button").find((button) => button.text() === label)!.trigger("click");
      await flushPromises();

      expect(invoke).toHaveBeenCalledWith("set_system_capture_mode", { mode });
    },
  );
});
