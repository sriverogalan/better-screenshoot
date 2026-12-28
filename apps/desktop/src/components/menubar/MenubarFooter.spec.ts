import { describe, it, expect, vi } from "vitest"
import { mount } from "@vue/test-utils"
import { createPinia, setActivePinia } from "pinia"
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types"
import { i18n } from "../../i18n/index"
import MenubarFooter from "./MenubarFooter.vue"
import { useSettingsStore } from "../../stores/settings"

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: vi.fn(() => ({ hide: vi.fn() })),
}))

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}))

vi.mock("@tauri-apps/plugin-process", () => ({
  exit: vi.fn(),
}))

import { invoke } from "@tauri-apps/api/core"
import { exit } from "@tauri-apps/plugin-process"

describe("MenubarFooter", () => {
  it("quits the app when the quit button is clicked", async () => {
    const wrapper = mount(MenubarFooter, {
      global: {
        plugins: [createPinia(), i18n],
      },
    })

    const quitButton = wrapper.findAll("button").at(-1)
    await quitButton?.trigger("click")

    expect(exit).toHaveBeenCalledWith(0)
  })

  it("opens history in the main window", async () => {
    const wrapper = mount(MenubarFooter, {
      global: {
        plugins: [createPinia(), i18n],
      },
    })

    await wrapper.findAll("button").at(0)?.trigger("click")

    expect(invoke).toHaveBeenCalledWith("open_main_route", { route: "/history" })
  })

  it("separates the history from the settings and quit", () => {
    const wrapper = mount(MenubarFooter, {
      global: {
        plugins: [createPinia(), i18n],
      },
    })

    const order = wrapper
      .findAll("button, [role=separator]")
      .map((item) => (item.element.tagName === "BUTTON" ? "item" : "separator"))
    expect(order).toEqual(["separator", "item", "separator", "item", "item"])
  })

  it("shows the shortcut the user chose for the library", async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useSettingsStore()
    store.apply({
      ...DEFAULT_SETTINGS,
      hotkeys: { ...DEFAULT_SETTINGS.hotkeys, open_history: "CommandOrControl+Option+L" },
    })

    const wrapper = mount(MenubarFooter, {
      global: {
        plugins: [pinia, i18n],
      },
    })

    expect(wrapper.text()).toContain("⌘⌥L")
    expect(wrapper.text()).not.toContain("⌘⇧H")
  })
})
