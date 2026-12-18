import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_HOTKEYS } from "@better-screenshoot/shared-types";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
  convertFileSrc: (path: string) => path,
}));

describe("tauri integration contracts", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("uses shared default hotkeys", () => {
    expect(DEFAULT_HOTKEYS.capture_area).toContain("Shift");
  });

  it("openCaptureInEditor invokes backend command", async () => {
    invokeMock.mockResolvedValue(undefined);
    const { openCaptureInEditor } = await import("./tauri");

    await openCaptureInEditor("capture-123");

    expect(invokeMock).toHaveBeenCalledWith("open_capture_in_editor", {
      captureId: "capture-123",
    });
  });

  it("sends edited images as raw bytes, not as JSON", async () => {
    invokeMock.mockResolvedValue(undefined);
    const { saveEditedImage } = await import("./tauri");
    const png = new Uint8Array([1, 2, 3]);

    await saveEditedImage("capture-123", png);

    expect(invokeMock).toHaveBeenCalledWith("save_edited_image", png, {
      headers: { "x-capture-id": "capture-123" },
    });
  });

  it("saves as a new capture by sending no capture id", async () => {
    invokeMock.mockResolvedValue(undefined);
    const { saveAsNewCapture } = await import("./tauri");
    const png = new Uint8Array([1, 2, 3]);

    await saveAsNewCapture(png);

    expect(invokeMock).toHaveBeenCalledWith("save_edited_image", png);
  });

  it("gives an edited file a different URL, so the old one is not shown", async () => {
    const { captureFileSrc } = await import("./tauri");

    expect(captureFileSrc("/tmp/a.png")).toBe("/tmp/a.png");
    expect(captureFileSrc("/tmp/a.png", 5)).not.toBe(captureFileSrc("/tmp/a.png", 6));
  });

  it("discardCapture invokes backend command", async () => {
    invokeMock.mockResolvedValue(undefined);
    const { discardCapture } = await import("./tauri");

    await discardCapture("capture-123", "/tmp/capture.png");

    expect(invokeMock).toHaveBeenCalledWith("discard_capture", {
      captureId: "capture-123",
      filePath: "/tmp/capture.png",
    });
  });

  it("getSystemCaptureStatus invokes backend command", async () => {
    invokeMock.mockResolvedValue({ mode: "independent" });
    const { getSystemCaptureStatus } = await import("./tauri");

    await getSystemCaptureStatus();

    expect(invokeMock).toHaveBeenCalledWith("get_system_capture_status");
  });

  it("resetScreenCapturePermission invokes backend command", async () => {
    invokeMock.mockResolvedValue(undefined);
    const { resetScreenCapturePermission } = await import("./tauri");

    await resetScreenCapturePermission();

    expect(invokeMock).toHaveBeenCalledWith("reset_screen_capture_permission");
  });

  it("setSystemCaptureMode invokes backend command", async () => {
    invokeMock.mockResolvedValue({
      message: "ok",
      status: { mode: "replace_system" },
      settings: {},
    });
    const { setSystemCaptureMode } = await import("./tauri");

    await setSystemCaptureMode("replace_system");

    expect(invokeMock).toHaveBeenCalledWith("set_system_capture_mode", {
      mode: "replace_system",
    });
  });
});
