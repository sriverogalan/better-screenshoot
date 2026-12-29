import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types";
import { i18n } from "../i18n/index";
import NoticeView from "./NoticeView.vue";

const api = vi.hoisted(() => ({
  noticeState: vi.fn(),
  noticeReady: vi.fn(),
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
}));
const events = vi.hoisted(() => ({ change: (_: { payload: unknown }) => {} }));

vi.mock("../lib/tauri", () => api);
vi.mock("@tauri-apps/api/event", () => ({
  emit: vi.fn(),
  listen: vi.fn(async (_name: string, handler: typeof events.change) => {
    events.change = handler;
    return () => {};
  }),
}));

describe("NoticeView", () => {
  let wrapper: VueWrapper;

  async function open(notice: unknown) {
    api.noticeState.mockResolvedValue(notice);
    wrapper = mount(NoticeView, { global: { plugins: [i18n] } });
    await flushPromises();
  }

  beforeEach(() => {
    setActivePinia(createPinia());
    api.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, locale: "es" });
  });

  afterEach(() => {
    wrapper.unmount();
    i18n.global.locale.value = "en";
  });

  it("says what was copied, in the user's language, before it appears", async () => {
    let shown = "";
    api.noticeReady.mockImplementation(async () => {
      shown = wrapper.text();
    });
    await open({ kind: "text", preview: "Factura A-00192" });
    expect(shown).toContain("Texto copiado");
    expect(shown).toContain("Factura A-00192");
  });

  it("goes from reading to the result in the same window", async () => {
    await open({ kind: "reading" });
    expect(wrapper.text()).toBe("Leyendo el texto…");
    events.change({ payload: { kind: "code", preview: "https://example.com" } });
    await flushPromises();
    expect(wrapper.text()).toContain("Código QR copiado");
    expect(wrapper.get("[data-test=preview]").text()).toBe("https://example.com");
  });

  it("has no preview when there was nothing to copy", async () => {
    await open({ kind: "nothing" });
    expect(wrapper.text()).toBe("Aquí no hay texto");
    expect(wrapper.find("[data-test=preview]").exists()).toBe(false);
  });

  it.each([
    ["captured", "Captura copiada y guardada"],
    ["copied", "Captura copiada"],
    ["saved", "Captura guardada"],
  ])("confirms a capture that is shown nowhere else: %s", async (kind, text) => {
    await open({ kind });
    expect(wrapper.text()).toBe(text);
  });
});
