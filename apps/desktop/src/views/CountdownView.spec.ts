import { describe, it, expect, vi, beforeEach, afterEach } from "vitest"
import { mount, type VueWrapper } from "@vue/test-utils"
import { i18n } from "../i18n/index"
import CountdownView from "./CountdownView.vue"

// The countdown reads its length from the route (`/countdown?secs=5`).
let currentQuery: Record<string, string> = { secs: "3" }

vi.mock("vue-router", () => ({
  useRoute: () => ({ query: currentQuery }),
}))

describe("CountdownView", () => {
  let wrapper: VueWrapper | null = null

  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    wrapper?.unmount()
    wrapper = null
    vi.useRealTimers()
    document.documentElement.classList.remove("countdown-mode")
  })

  function mountWith(secs: string) {
    currentQuery = { secs }
    wrapper = mount(CountdownView, { global: { plugins: [i18n] } })
    return wrapper
  }

  it("starts at the requested number of seconds", () => {
    const view = mountWith("5")
    expect(view.text()).toContain("5")
  })

  it("counts down one second at a time and stops at zero", async () => {
    const view = mountWith("3")
    expect(view.text()).toContain("3")

    await vi.advanceTimersByTimeAsync(1000)
    expect(view.text()).toContain("2")

    await vi.advanceTimersByTimeAsync(1000)
    expect(view.text()).toContain("1")

    await vi.advanceTimersByTimeAsync(1000)
    expect(view.text()).toContain("0")

    // Further time must not push it below zero.
    await vi.advanceTimersByTimeAsync(5000)
    expect(view.text()).toContain("0")
  })

  it("clamps an absurd delay to the supported maximum", () => {
    const view = mountWith("600")
    expect(view.text()).toContain("30")
  })

  it("shows zero for a missing or invalid value", () => {
    const view = mountWith("nonsense")
    expect(view.text()).toContain("0")
  })

  it("adds the transparent window class while mounted", () => {
    mountWith("3")
    expect(document.documentElement.classList.contains("countdown-mode")).toBe(true)
  })

  it("clears the interval and the class on unmount", async () => {
    const view = mountWith("10")
    view.unmount()
    wrapper = null

    expect(document.documentElement.classList.contains("countdown-mode")).toBe(false)
    // No pending timer should run after unmount.
    await vi.advanceTimersByTimeAsync(5000)
  })
})
