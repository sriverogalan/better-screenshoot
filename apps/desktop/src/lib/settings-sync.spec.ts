import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { DEFAULT_SETTINGS, type AppSettings } from "@better-screenshoot/shared-types";

type Handler = (event: { payload: AppSettings }) => void;
const handlers = new Map<string, Handler>();

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: Handler) => {
    handlers.set(name, handler);
    return () => handlers.delete(name);
  }),
}));

vi.mock("./tauri", () => ({
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
}));

import { updateSettings } from "./tauri";
import { useSettingsStore } from "../stores/settings";
import { listenForSettingsChanges } from "./settings-sync";

describe("listenForSettingsChanges", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    handlers.clear();
    vi.clearAllMocks();
  });

  it("takes settings saved in another window without saving them again", async () => {
    const store = useSettingsStore();
    await listenForSettingsChanges();

    handlers.get("settings-changed")?.({
      payload: { ...DEFAULT_SETTINGS, appearance: "dark", auto_copy: false },
    });

    expect(store.settings.appearance).toBe("dark");
    expect(store.settings.auto_copy).toBe(false);
    expect(updateSettings).not.toHaveBeenCalled();
  });
});
