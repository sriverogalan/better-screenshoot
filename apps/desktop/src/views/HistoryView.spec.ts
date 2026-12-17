import { describe, it, expect, vi, beforeEach, afterEach } from "vitest"
import { mount, flushPromises, type VueWrapper } from "@vue/test-utils"
import { createPinia } from "pinia"
import { i18n } from "../i18n/index"
import HistoryView from "./HistoryView.vue"

vi.mock("vue-router", () => ({
  useRouter: () => ({ push: vi.fn() }),
  RouterLink: { template: "<a><slot /></a>" },
}))

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}))

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (path: string) => `asset://${path}`,
  invoke: vi.fn(),
}))

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: vi.fn(),
}))

vi.mock("../lib/tauri", () => ({
  captureFileSrc: (path: string, version: number) => `asset://${path}?v=${version}`,
  isGifPath: (path: string) => path.endsWith(".gif"),
  getHistory: vi.fn(),
  deleteHistoryItem: vi.fn(),
  openCaptureInEditor: vi.fn(),
  copyCaptureFile: vi.fn(),
  pinCapture: vi.fn(),
  setCaptureFavorite: vi.fn(),
  setCaptureTags: vi.fn(),
  listTags: vi.fn(),
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
  getCaptureStatus: vi.fn(),
  openScreenRecordingSettings: vi.fn(),
  requestScreenCapturePermission: vi.fn(),
  resetScreenCapturePermission: vi.fn(),
}))

vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }))

import {
  getCaptureStatus,
  getHistory,
  getSettings,
  listTags,
  openCaptureInEditor,
  openScreenRecordingSettings,
  requestScreenCapturePermission,
  resetScreenCapturePermission,
  setCaptureFavorite,
  type HistoryItem,
} from "../lib/tauri"
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types"
import { resetCapturePermissionRepair } from "../composables/useCapturePermissionRepair"

const makeRecord = (id: string, overrides: Partial<HistoryItem> = {}): HistoryItem => ({
  id,
  file_path: `/tmp/${id}.png`,
  width: 1920,
  height: 1080,
  created_at: "2026-01-01T10:00:00Z",
  tags: [],
  favorite: false,
  version: 1,
  ...overrides,
})

function setPermission(messageCode: string, granted = false) {
  vi.mocked(getCaptureStatus).mockResolvedValue({
    displays_found: 1,
    screen_capture_granted: granted,
    messageCode,
    dev_binary_path: null,
  })
}

describe("HistoryView", () => {
  let wrapper: VueWrapper | null = null

  beforeEach(() => {
    vi.useFakeTimers()
    vi.clearAllMocks()
    vi.mocked(listTags).mockResolvedValue([])
    vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS })
    setPermission("displaysDetected", true)
  })

  afterEach(() => {
    resetCapturePermissionRepair()
    wrapper?.unmount()
    wrapper = null
    vi.useRealTimers()
  })

  async function mountView() {
    wrapper = mount(HistoryView, { global: { plugins: [createPinia(), i18n] } })
    await flushPromises()
    return wrapper
  }

  it("loads history on mount with no filter", async () => {
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a")])

    await mountView()

    expect(getHistory).toHaveBeenCalledWith(500, { query: "", favoritesOnly: false })
  })

  it("debounces typing into a single extra search", async () => {
    vi.mocked(getHistory).mockResolvedValue([])
    const view = await mountView()
    vi.mocked(getHistory).mockClear()

    const input = view.find('input[type="search"]')
    await input.setValue("fa")
    await input.setValue("fac")
    await input.setValue("fact")

    // Nothing fires until the pause elapses.
    expect(getHistory).not.toHaveBeenCalled()

    await vi.advanceTimersByTimeAsync(200)
    await flushPromises()

    expect(getHistory).toHaveBeenCalledTimes(1)
    expect(getHistory).toHaveBeenCalledWith(500, { query: "fact", favoritesOnly: false })
  })

  it("asks for favourites only when the filter is on", async () => {
    vi.mocked(getHistory).mockResolvedValue([])
    const view = await mountView()
    vi.mocked(getHistory).mockClear()

    const favoriteFilter = view
      .findAll("button")
      .find(
        (button) =>
          button.attributes("aria-label") === i18n.global.t("history.onlyFavorites"),
      )
    expect(favoriteFilter).toBeTruthy()

    await favoriteFilter!.trigger("click")
    await flushPromises()

    expect(getHistory).toHaveBeenCalledWith(500, { query: "", favoritesOnly: true })
  })

  it("shows the empty state when a search returns nothing", async () => {
    vi.mocked(getHistory).mockResolvedValue([])
    const view = await mountView()

    await view.find('input[type="search"]').setValue("nada")
    await vi.advanceTimersByTimeAsync(200)
    await flushPromises()

    // The "no matches" copy is a different message from the first-run empty state.
    expect(view.text()).toContain(i18n.global.t("history.noMatches"))
  })

  it("renders tags as filter chips", async () => {
    vi.mocked(getHistory).mockResolvedValue([
      makeRecord("a", { tags: ["factura", "trabajo"] }),
    ])
    vi.mocked(listTags).mockResolvedValue(["factura", "trabajo"])

    const view = await mountView()

    expect(view.text()).toContain("factura")
    expect(view.text()).toContain("trabajo")
  })

  it("toggles a favourite without reloading when not filtering by favourites", async () => {
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a")])
    vi.mocked(setCaptureFavorite).mockResolvedValue()

    const view = await mountView()
    vi.mocked(getHistory).mockClear()

    const star = view
      .findAll("button")
      .find((button) => button.attributes("aria-label") === i18n.global.t("history.favorite"))
    expect(star).toBeTruthy()

    await star!.trigger("click")
    await flushPromises()

    expect(setCaptureFavorite).toHaveBeenCalledWith("a", true)
    // Not filtering by favourites, so the row stays put and no reload is needed.
    expect(getHistory).not.toHaveBeenCalled()
  })

  it("reloads after unfavouriting while the favourites filter is on", async () => {
    // Inside the favourites view, un-favouriting removes the row, so the list must reload.
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a", { favorite: true })])
    vi.mocked(setCaptureFavorite).mockResolvedValue()

    const view = await mountView()

    const favoriteFilter = view
      .findAll("button")
      .find(
        (button) =>
          button.attributes("aria-label") === i18n.global.t("history.onlyFavorites"),
      )
    await favoriteFilter!.trigger("click")
    await flushPromises()
    vi.mocked(getHistory).mockClear()

    const star = view
      .findAll("button")
      .find((button) => button.attributes("aria-label") === i18n.global.t("history.unfavorite"))
    expect(star).toBeTruthy()

    await star!.trigger("click")
    await flushPromises()

    expect(setCaptureFavorite).toHaveBeenCalledWith("a", false)
    expect(getHistory).toHaveBeenCalledWith(500, { query: "", favoritesOnly: true })
  })

  it("opens a recording in the app like any other capture", async () => {
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a", { file_path: "/tmp/a.gif" })])
    const view = await mountView()

    expect(view.text()).toContain("GIF")
    await view.find(".carbon-sheet__top").trigger("click")

    expect(openCaptureInEditor).toHaveBeenCalledWith("a")
  })

  it("says so when the file of a capture is gone", async () => {
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a", { version: 0 })])

    const view = await mountView()

    expect(view.text()).toContain(i18n.global.t("history.missingFile"))
    expect(view.find("img").exists()).toBe(false)
  })

  it("shows why a capture could not be opened", async () => {
    vi.mocked(getHistory).mockResolvedValue([makeRecord("a")])
    // Tauri rejects with a string, not with an Error.
    vi.mocked(openCaptureInEditor).mockRejectedValue('{"code":"captureFileMissing"}')
    const view = await mountView()

    await view.find(".carbon-sheet__top").trigger("click")
    await flushPromises()

    expect(view.text()).toContain(i18n.global.t("errors.captureFileMissing"))
  })

  describe("permission banner", () => {
    const button = (view: VueWrapper, key: string) =>
      view.findAll("button").find((b) => b.text() === i18n.global.t(key))

    beforeEach(() => {
      vi.mocked(getHistory).mockResolvedValue([])
    })

    it("stays silent when the permission still works after an update", async () => {
      const view = await mountView()
      expect(button(view, "history.repairPermission")).toBeUndefined()
      expect(button(view, "history.openMacosPermissions")).toBeUndefined()
      expect(requestScreenCapturePermission).not.toHaveBeenCalled()
    })

    it("offers the repair as soon as the library opens, and only acts when pressed", async () => {
      setPermission("macosPermissionStale")
      const view = await mountView()
      expect(view.text()).toContain(i18n.global.t("errors.macosPermissionStale"))
      expect(button(view, "history.openMacosPermissions")).toBeUndefined()
      expect(resetScreenCapturePermission).not.toHaveBeenCalled()

      await button(view, "history.repairPermission")!.trigger("click")
      await flushPromises()
      expect(resetScreenCapturePermission).toHaveBeenCalledTimes(1)
      expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
      expect(view.text()).toContain(i18n.global.t("history.repairWaiting"))
      expect(button(view, "history.repairPermission")).toBeUndefined()
    })

    it("asks normally, without a reset, when the app never had it", async () => {
      setPermission("macosPermissionRequired")
      vi.mocked(requestScreenCapturePermission).mockResolvedValue(false)
      vi.mocked(openScreenRecordingSettings).mockResolvedValue()
      const view = await mountView()
      expect(button(view, "history.repairPermission")).toBeUndefined()
      await button(view, "history.openMacosPermissions")!.trigger("click")
      await flushPromises()
      expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
      expect(openScreenRecordingSettings).toHaveBeenCalledTimes(1)
      expect(resetScreenCapturePermission).not.toHaveBeenCalled()
    })

    it("goes away when the user comes back with the permission on", async () => {
      setPermission("macosPermissionRequired")
      const view = await mountView()
      setPermission("displaysDetected", true)
      window.dispatchEvent(new Event("focus"))
      await flushPromises()
      expect(button(view, "history.openMacosPermissions")).toBeUndefined()
    })
  })
})
