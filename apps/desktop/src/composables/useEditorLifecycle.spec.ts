import { describe, it, expect, vi, beforeEach, afterEach } from "vitest"
import { nextTick } from "vue"

vi.mock("vue-i18n", () => ({
  useI18n: () => ({ t: (key: string) => key }),
}))

vi.mock("../lib/load-capture-image", () => ({
  loadCaptureImage: vi.fn(),
}))

import { loadCaptureImage } from "../lib/load-capture-image"
import { useEditorLifecycle } from "./useEditorLifecycle"
import type { SavedCapture } from "../lib/tauri"

const mockLoadCaptureImage = vi.mocked(loadCaptureImage)

function makeCapture(overrides: Partial<SavedCapture> = {}): SavedCapture {
  return {
    id: "test-id",
    file_path: "/test/path.png",
    in_library: true,
    fresh: true,
    width: 1920,
    height: 1080,
    created_at: "2026-01-01T00:00:00Z",
    ...overrides,
  }
}

describe("useEditorLifecycle", () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mockLoadCaptureImage.mockReset()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it("forgets the image when there is no capture", async () => {
    mockLoadCaptureImage.mockResolvedValue({ element: document.createElement("img"), src: "a" })
    const lifecycle = useEditorLifecycle()
    await lifecycle.loadCapture(makeCapture())

    await lifecycle.loadCapture(null)

    expect(lifecycle.konvaImage.value).toBeNull()
    expect(lifecycle.imagePreviewSrc.value).toBeNull()
  })

  it("an image that arrives after closing is ignored", async () => {
    let resolve!: (value: { element: HTMLImageElement; src: string }) => void
    mockLoadCaptureImage.mockReturnValue(new Promise((r) => (resolve = r)))
    const lifecycle = useEditorLifecycle()
    const loading = lifecycle.loadCapture(makeCapture())

    await lifecycle.loadCapture(null)
    resolve({ element: document.createElement("img"), src: "late" })
    await loading

    expect(lifecycle.imagePreviewSrc.value).toBeNull()
  })

  it("sets image refs on successful load", async () => {
    const mockElement = document.createElement("img")
    Object.defineProperty(mockElement, "naturalWidth", { value: 1920, configurable: true })
    Object.defineProperty(mockElement, "naturalHeight", { value: 1080, configurable: true })
    mockLoadCaptureImage.mockResolvedValue({
      element: mockElement,
      src: "data:image/png;base64,abc",
    })

    const lifecycle = useEditorLifecycle()

    await lifecycle.loadCapture(makeCapture())

    expect(lifecycle.konvaImage.value).toBe(mockElement)
    expect(lifecycle.imagePreviewSrc.value).toBe("data:image/png;base64,abc")
    expect(lifecycle.imageNatural.value).toEqual({ width: 1920, height: 1080 })
  })

  it("generation guard: second load wins when first is still pending", async () => {
    let resolveFirst!: (v: any) => void
    const firstPromise = new Promise<any>((resolve) => {
      resolveFirst = resolve
    })
    const secondElement = document.createElement("img")
    Object.defineProperty(secondElement, "naturalWidth", { value: 800, configurable: true })
    Object.defineProperty(secondElement, "naturalHeight", { value: 600, configurable: true })

    mockLoadCaptureImage
      .mockReturnValueOnce(firstPromise)
      .mockResolvedValueOnce({
        element: secondElement,
        src: "data:image/png;base64,second",
      })

    const lifecycle = useEditorLifecycle()

    // Start first load — will hang
    const firstLoad = lifecycle.loadCapture(makeCapture())
    // Start second load — will resolve first
    const secondLoad = lifecycle.loadCapture(makeCapture())

    await secondLoad

    // Release the first load — must not overwrite second result
    resolveFirst({
      element: document.createElement("img"),
      src: "data:image/png;base64,first",
    })
    await firstLoad

    expect(lifecycle.konvaImage.value).toBe(secondElement)
    expect(lifecycle.imagePreviewSrc.value).toBe("data:image/png;base64,second")
  })

  it("sets imageLoadError after 8 s timeout when image never loads", async () => {
    // loadCaptureImage never resolves
    mockLoadCaptureImage.mockReturnValue(new Promise(() => {}))

    const lifecycle = useEditorLifecycle()

    void lifecycle.loadCapture(makeCapture())

    vi.advanceTimersByTime(8000)
    await nextTick()

    expect(lifecycle.imageLoadError.value).toBe("errors.imageLoadFailed")
  })

  it("cleanup cancels pending load timeout so imageLoadError stays null", async () => {
    mockLoadCaptureImage.mockReturnValue(new Promise(() => {}))

    const lifecycle = useEditorLifecycle()

    void lifecycle.loadCapture(makeCapture())
    lifecycle.cleanup()

    vi.advanceTimersByTime(9000)
    await nextTick()

    expect(lifecycle.imageLoadError.value).toBeNull()
  })
})
