import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { createPinia } from "pinia";
import { createMemoryHistory, createRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types";
import { i18n } from "../i18n/index";
import { SETTINGS_NAV } from "../lib/navigation";
import MainLayout from "./MainLayout.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "main" }) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(), emit: vi.fn() }));
vi.mock("../lib/tauri", () => ({
  takeUpdatedFrom: vi.fn(async () => null),
  getSettings: vi.fn(async () => DEFAULT_SETTINGS),
  updateSettings: vi.fn(),
}));
vi.mock("../lib/updater", () => ({
  isUpdaterSupported: () => false,
  getAppVersion: async () => "0.10.2",
  checkForAppUpdate: vi.fn(),
  summarizeUpdate: vi.fn(),
  downloadAndInstallAppUpdate: vi.fn(),
}));

let wrapper: VueWrapper;

async function mountAt(path: string) {
  const page = { template: "<div />" };
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: "/history", component: page },
      ...SETTINGS_NAV.map((item) => ({ path: item.path, component: page })),
    ],
  });
  await router.push(path);
  wrapper = mount(MainLayout, {
    attachTo: document.body,
    global: { plugins: [createPinia(), i18n, router] },
  });
  await flushPromises();
  return router;
}

const links = () => wrapper.findAll("aside a").map((link) => link.attributes("href"));
const captures = () => wrapper.findAll("aside button");

describe("MainLayout", () => {
  afterEach(() => wrapper.unmount());

  it("keeps the settings pages out of the library rail", async () => {
    await mountAt("/history");

    expect(captures()).toHaveLength(7);
    expect(links()).toEqual(["/history", "/settings/general"]);
  });

  it.each(["/settings/general", "/settings/updates"])(
    "shows only settings and the way back at %s",
    async (path) => {
      await mountAt(path);

      expect(captures()).toHaveLength(0);
      expect(links()).toEqual(["/history", ...SETTINGS_NAV.map((item) => item.path)]);
      expect(wrapper.get('[aria-current="page"]').attributes("href")).toBe(path);
    },
  );

  it("still captures from the library rail", async () => {
    await mountAt("/history");
    await captures()[0].trigger("click");

    expect(invoke).toHaveBeenCalledWith("handle_capture_action", { action: "capture-area" });
  });

  it("moves the keyboard focus to the current page when the rail changes", async () => {
    const router = await mountAt("/history");
    wrapper.get<HTMLElement>('a[href="/settings/general"]').element.focus();
    await router.push("/settings/general");
    await flushPromises();
    expect(document.activeElement?.getAttribute("href")).toBe("/settings/general");

    wrapper.get<HTMLElement>('a[href="/history"]').element.focus();
    await router.push("/history");
    await flushPromises();
    expect(document.activeElement?.getAttribute("href")).toBe("/history");
    expect(document.activeElement?.getAttribute("aria-current")).toBe("page");
  });
});
