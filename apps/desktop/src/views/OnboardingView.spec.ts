import { describe, it, expect, vi, beforeEach, afterEach } from "vitest"
import { mount, flushPromises, type VueWrapper } from "@vue/test-utils"
import { createPinia } from "pinia"
import { i18n } from "../i18n/index"
import OnboardingView from "./OnboardingView.vue"
import type { CaptureStatus } from "../lib/tauri"

vi.mock("vue-router", () => ({
  useRouter: () => ({
    replace: vi.fn(),
  }),
}))

vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }))

vi.mock("../lib/tauri", () => ({
  getCaptureStatus: vi.fn(),
  openScreenRecordingSettings: vi.fn(),
  requestScreenCapturePermission: vi.fn(),
  resetScreenCapturePermission: vi.fn(),
  setLaunchAtLogin: vi.fn(),
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
}))

import {
  getCaptureStatus,
  openScreenRecordingSettings,
  requestScreenCapturePermission,
  resetScreenCapturePermission,
  setLaunchAtLogin,
  updateSettings,
} from "../lib/tauri"
import { resetCapturePermissionRepair } from "../composables/useCapturePermissionRepair"

const captureStatus = (messageCode: string, granted = false): CaptureStatus => ({
  displays_found: 1,
  screen_capture_granted: granted,
  messageCode,
  dev_binary_path: null,
})

function findOpenSettingsButton(wrapper: VueWrapper) {
  const button = wrapper
    .findAll("button")
    .find((candidate) => candidate.text() === "Open System Settings")

  expect(button).toBeDefined()
  return button!
}

async function mountAtPermissionStep(status = captureStatus("macosPermissionRequired")) {
  vi.mocked(getCaptureStatus).mockResolvedValue(status)

  const wrapper = mount(OnboardingView, {
    global: {
      plugins: [createPinia(), i18n],
    },
  })

  await wrapper.get("button").trigger("click")
  await flushPromises()

  vi.mocked(getCaptureStatus).mockClear()
  return wrapper
}

describe("OnboardingView", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.clearAllMocks()
    vi.mocked(updateSettings).mockImplementation(async (settings) => settings)
  })

  afterEach(() => {
    resetCapturePermissionRepair()
    vi.useRealTimers()
  })

  it("opens screen recording settings before continuing status checks and polling", async () => {
    vi.mocked(requestScreenCapturePermission).mockResolvedValue(true)
    vi.mocked(openScreenRecordingSettings).mockResolvedValue()
    const wrapper = await mountAtPermissionStep()

    await findOpenSettingsButton(wrapper).trigger("click")
    await flushPromises()

    expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
    expect(openScreenRecordingSettings).toHaveBeenCalledTimes(1)
    expect(getCaptureStatus).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(2000)

    expect(getCaptureStatus).toHaveBeenCalledTimes(2)

    wrapper.unmount()
  })

  it("opens settings and continues status checks when requesting screen capture permission rejects", async () => {
    vi.mocked(requestScreenCapturePermission).mockRejectedValue(
      new Error("permission prompt failed"),
    )
    vi.mocked(openScreenRecordingSettings).mockResolvedValue()
    const wrapper = await mountAtPermissionStep()

    await findOpenSettingsButton(wrapper).trigger("click")
    await flushPromises()

    expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
    expect(openScreenRecordingSettings).toHaveBeenCalledTimes(1)
    expect(getCaptureStatus).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(2000)

    expect(getCaptureStatus).toHaveBeenCalledTimes(2)

    wrapper.unmount()
  })

  it("continues status checks and polling when opening screen recording settings rejects", async () => {
    vi.mocked(requestScreenCapturePermission).mockResolvedValue(false)
    vi.mocked(openScreenRecordingSettings).mockRejectedValue(
      new Error("settings failed"),
    )
    const wrapper = await mountAtPermissionStep()

    await findOpenSettingsButton(wrapper).trigger("click")
    await flushPromises()

    expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
    expect(openScreenRecordingSettings).toHaveBeenCalledTimes(1)
    expect(getCaptureStatus).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(2000)

    expect(getCaptureStatus).toHaveBeenCalledTimes(2)

    wrapper.unmount()
  })

  const continueButton = (wrapper: VueWrapper) => wrapper.get("footer button")

  it("does not let the user continue because displays exist", async () => {
    const wrapper = await mountAtPermissionStep(captureStatus("displaysDetected", false))
    expect(continueButton(wrapper).attributes("disabled")).toBeDefined()
    wrapper.unmount()
  })

  it("continues and stops asking macOS once the permission is there", async () => {
    const wrapper = await mountAtPermissionStep(captureStatus("displaysDetected", true))
    expect(continueButton(wrapper).attributes("disabled")).toBeUndefined()
    expect(requestScreenCapturePermission).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(10_000)
    expect(getCaptureStatus).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it("offers the repair when the grant belongs to an earlier version", async () => {
    const wrapper = await mountAtPermissionStep(captureStatus("macosPermissionStale"))
    expect(resetScreenCapturePermission).not.toHaveBeenCalled()
    const button = wrapper.findAll("button").find((b) => b.text() === "Repair permission")!
    await button.trigger("click")
    await flushPromises()
    expect(resetScreenCapturePermission).toHaveBeenCalledTimes(1)
    expect(requestScreenCapturePermission).toHaveBeenCalledTimes(1)
    expect(button.attributes("disabled")).toBeDefined()
    expect(wrapper.text()).toContain("Restart Better Screenshoot")
    wrapper.unmount()
  })

  async function mountAtLaunchStep() {
    const wrapper = await mountAtPermissionStep(captureStatus("displaysDetected", true))
    await continueButton(wrapper).trigger("click")
    await flushPromises()
    return wrapper
  }

  it("does not turn on launch at login just by showing the step", async () => {
    const wrapper = await mountAtLaunchStep()
    expect(wrapper.text()).toContain("Launch at Login")
    expect(setLaunchAtLogin).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it("applies the launch at login choice when the user presses Next", async () => {
    const wrapper = await mountAtLaunchStep()
    await wrapper.get("[role='switch']").setValue(false)
    expect(setLaunchAtLogin).not.toHaveBeenCalled()

    await continueButton(wrapper).trigger("click")
    await flushPromises()

    expect(setLaunchAtLogin).toHaveBeenCalledExactlyOnceWith(false)
    wrapper.unmount()
  })
})
