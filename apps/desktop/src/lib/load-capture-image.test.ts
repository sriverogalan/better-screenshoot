import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
  convertFileSrc: (path: string) => `asset://localhost/${encodeURIComponent(path)}`,
}));

import { loadCaptureImage } from "./load-capture-image";

const capture = {
  id: "1",
  file_path: "/tmp/capture.png",
  width: 100,
  height: 80,
  created_at: "2026-01-01T00:00:00Z",
  in_library: true,
  fresh: true,
};

describe("loadCaptureImage", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    // Loads anything except the sources listed as broken.
    class FakeImage {
      static broken: (src: string) => boolean = () => false;
      crossOrigin = "";
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(value: string) {
        queueMicrotask(() => (FakeImage.broken(value) ? this.onerror?.() : this.onload?.()));
      }
    }
    vi.stubGlobal("Image", FakeImage);
  });

  afterEach(() => vi.unstubAllGlobals());

  function breakSources(test: (src: string) => boolean) {
    (Image as unknown as { broken: (src: string) => boolean }).broken = test;
  }

  it("loads straight from the file", async () => {
    const loaded = await loadCaptureImage(capture);

    expect(loaded.src).toContain("asset://localhost/");
    expect(loaded.element.crossOrigin).toBe("anonymous");
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("asks the backend for the file when the webview cannot reach it", async () => {
    breakSources((src) => src.startsWith("asset:"));
    invokeMock.mockResolvedValue("data:image/png;base64,AAAA");

    const loaded = await loadCaptureImage(capture);

    expect(invokeMock).toHaveBeenCalledWith("read_capture_data_url", {
      filePath: capture.file_path,
    });
    expect(loaded.src).toBe("data:image/png;base64,AAAA");
  });

  it("fails when neither works", async () => {
    breakSources(() => true);
    invokeMock.mockResolvedValue("data:image/png;base64,AAAA");

    await expect(loadCaptureImage(capture)).rejects.toThrow();
  });
});
