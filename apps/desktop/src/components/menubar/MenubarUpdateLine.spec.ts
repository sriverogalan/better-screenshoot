import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { i18n } from "../../i18n/index";

type Handler = (event: { payload: unknown }) => void;
const handlers = new Map<string, Handler>();

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: Handler) => {
    handlers.set(name, handler);
    return () => handlers.delete(name);
  }),
  emit: vi.fn(async () => undefined),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: vi.fn(() => ({ hide: vi.fn() })),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { emit } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import MenubarUpdateLine from "./MenubarUpdateLine.vue";

describe("MenubarUpdateLine", () => {
  beforeEach(() => {
    handlers.clear();
    vi.clearAllMocks();
  });

  it("asks for the current state, shows a new version and opens the updates page", async () => {
    const wrapper = mount(MenubarUpdateLine, { global: { plugins: [i18n] } });
    await flushPromises();
    expect(emit).toHaveBeenCalledWith("app-update-status-request");
    expect(wrapper.find("button").exists()).toBe(false);

    handlers.get("app-update-status")?.({ payload: "0.9.4" });
    await flushPromises();
    expect(wrapper.text()).toContain("0.9.4");

    await wrapper.get("button").trigger("click");
    expect(invoke).toHaveBeenCalledWith("open_main_route", { route: "/settings/updates" });
  });
});
