import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../lib/tauri", () => ({ pickDirectory: vi.fn() }));
vi.mock("vue-i18n", () => ({ useI18n: () => ({ t: (key: string) => key }) }));

import CaptureSettingsSection from "./CaptureSettingsSection.vue";
import { useSettingsStore } from "../../stores/settings";

describe("CaptureSettingsSection", () => {
  beforeEach(() => setActivePinia(createPinia()));

  it("starts with the macOS selector and saves the app's own when chosen", async () => {
    const store = useSettingsStore();
    const save = vi.spyOn(store, "save").mockResolvedValue(undefined as never);
    expect(store.settings.region_selector).toBe("system");

    const wrapper = mount(CaptureSettingsSection);
    const own = wrapper
      .findAll("button")
      .find((button) => button.text() === "settings.regionSelector.app");
    await own!.trigger("click");

    expect(save).toHaveBeenCalledWith(expect.objectContaining({ region_selector: "app" }));
  });

  it("can leave a capture only copied and saved", async () => {
    const save = vi.spyOn(useSettingsStore(), "save").mockResolvedValue(undefined as never);
    const wrapper = mount(CaptureSettingsSection);
    const nowhere = wrapper
      .findAll("button")
      .find((button) => button.text() === "settings.showCapture.nothing");
    await nowhere!.trigger("click");
    expect(save).toHaveBeenCalledWith(expect.objectContaining({ after_capture: "nothing" }));
  });
});
