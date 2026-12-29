import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types";
import { i18n } from "./i18n/index";

type Handler = (event: { payload: unknown }) => void;
const handlers = new Map<string, Handler>();
const windowLabel = { value: "main" };

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: Handler) => {
    handlers.set(name, handler);
    return () => handlers.delete(name);
  }),
  emit: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ label: windowLabel.value, listen: async () => () => {} }),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const router = {
  currentRoute: { value: { path: "/history" } },
  replace: vi.fn(async (path: string) => {
    router.currentRoute.value.path = path;
  }),
  push: vi.fn(),
};
vi.mock("vue-router", () => ({ useRouter: () => router }));

vi.mock("./lib/tauri", () => ({
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
  takeStartRoute: vi.fn(async () => null),
}));

const checkMock = vi.fn(async () => null);
vi.mock("./lib/updater", () => ({
  isUpdaterSupported: () => true,
  getAppVersion: async () => "0.9.3",
  checkForAppUpdate: () => checkMock(),
  summarizeUpdate: (update: { version: string }) => ({
    version: update.version,
    notes: null,
    date: null,
  }),
  downloadAndInstallAppUpdate: vi.fn(),
}));

import { getSettings, takeStartRoute } from "./lib/tauri";

const DAY_MS = 24 * 60 * 60 * 1000;

async function mountApp(settings = { ...DEFAULT_SETTINGS, onboarding_completed: true }) {
  vi.mocked(getSettings).mockResolvedValue(settings);
  const { default: App } = await import("./App.vue");
  const wrapper = mount(App, {
    global: { plugins: [createPinia(), i18n], stubs: { "router-view": true } },
  });
  await flushPromises();
  return wrapper;
}

describe("App", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.resetModules();
    handlers.clear();
    router.currentRoute.value.path = "/history";
    router.push.mockClear();
    vi.mocked(takeStartRoute).mockReset().mockResolvedValue(null);
    checkMock.mockClear();
    windowLabel.value = "main";
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("checks for updates soon after start and again a day later", async () => {
    await mountApp();
    expect(checkMock).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(5_000);
    expect(checkMock).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(DAY_MS);
    expect(checkMock).toHaveBeenCalledTimes(2);
  });

  it("does not check when the user turned automatic checks off", async () => {
    await mountApp({
      ...DEFAULT_SETTINGS,
      onboarding_completed: true,
      check_updates_automatically: false,
    });

    await vi.advanceTimersByTimeAsync(DAY_MS + 5_000);
    expect(checkMock).not.toHaveBeenCalled();
  });

  it("waits for a capture to end before checking", async () => {
    await mountApp();
    handlers.get("capture-session-active")?.({ payload: null });

    await vi.advanceTimersByTimeAsync(5_000);
    expect(checkMock).not.toHaveBeenCalled();

    handlers.get("capture-session-ended")?.({ payload: null });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(checkMock).toHaveBeenCalledTimes(1);
  });

  it("leaves the check to the library window", async () => {
    windowLabel.value = "menubar";
    await mountApp();

    await vi.advanceTimersByTimeAsync(DAY_MS + 5_000);
    expect(checkMock).not.toHaveBeenCalled();
  });

  it("goes to the page a link asked for while the library was loading", async () => {
    vi.mocked(takeStartRoute).mockImplementation(async () => {
      // Asked for any earlier, a route sent in between would be lost.
      expect(handlers.has("navigate")).toBe(true);
      return "/settings";
    });
    await mountApp();
    expect(router.push).toHaveBeenCalledExactlyOnceWith("/settings");
  });

  it("does not leave the first setup halfway", async () => {
    vi.mocked(takeStartRoute).mockResolvedValue("/settings");
    await mountApp({ ...DEFAULT_SETTINGS, onboarding_completed: false });
    handlers.get("navigate")?.({ payload: "/history" });
    expect(router.push).not.toHaveBeenCalled();
  });

  it("leaves the page asked for to the library window", async () => {
    windowLabel.value = "editor";
    await mountApp();
    expect(takeStartRoute).not.toHaveBeenCalled();
  });
});
