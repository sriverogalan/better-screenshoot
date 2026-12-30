import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { i18n } from "../i18n/index";
import { newSince } from "../lib/changelog";
import { takeUpdatedFrom } from "../lib/tauri";
import ReleaseChanges from "./ReleaseChanges.vue";
import WhatsNewDialog from "./WhatsNewDialog.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(), emit: vi.fn() }));
vi.mock("../lib/tauri", () => ({ takeUpdatedFrom: vi.fn() }));
vi.mock("../lib/updater", () => ({ getAppVersion: async () => "0.13.0" }));

let wrapper: VueWrapper;
const dialog = () => document.querySelector('[role="dialog"]');

async function open(previous: string | null) {
  vi.mocked(takeUpdatedFrom).mockResolvedValue(previous);
  wrapper = mount(WhatsNewDialog, { global: { plugins: [i18n] } });
  await flushPromises();
}

describe("WhatsNewDialog", () => {
  afterEach(() => {
    wrapper.unmount();
    i18n.global.locale.value = "en";
  });

  it("shows what is new after an update, in the user's language", async () => {
    i18n.global.locale.value = "es";
    await open("0.12.0");

    expect(dialog()?.querySelector("h2")?.textContent).toContain("Novedades de Zashot 0.13.0");
    const [{ changes }] = newSince("0.12.0", "0.13.0", "es");
    expect([...(dialog()?.querySelectorAll("li") ?? [])].map((li) => li.textContent)).toEqual(changes);
    expect(dialog()?.querySelector("h3")).toBeNull();
  });

  it("names each version when some were skipped", async () => {
    await open("0.11.1");

    const headings = [...(dialog()?.querySelectorAll("h3") ?? [])].map((h) => h.textContent?.trim());
    expect(headings).toEqual(["Version 0.13.0", "Version 0.12.0"]);
  });

  it("shows what is inside backticks as code", () => {
    wrapper = mount(ReleaseChanges, { props: { changes: ["Run `brew upgrade` once."] } });

    expect(wrapper.get("code").text()).toBe("brew upgrade");
    expect(wrapper.get("li").text()).toBe("Run brew upgrade once.");
  });

  it("closes with its button", async () => {
    await open("0.12.0");
    dialog()?.querySelector("button")?.click();
    await flushPromises();

    expect(dialog()).toBeNull();
  });

  it("stays away on a first install or when it is asked again", async () => {
    await open(null);

    expect(dialog()).toBeNull();
  });
});
