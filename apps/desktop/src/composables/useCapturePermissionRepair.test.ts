import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CaptureStatus } from "../lib/tauri";

const calls: string[] = [];
const relaunch = vi.fn(async () => void calls.push("relaunch"));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: () => relaunch() }));
vi.mock("../lib/tauri", () => ({
  getCaptureStatus: vi.fn(),
  requestScreenCapturePermission: vi.fn(),
  resetScreenCapturePermission: vi.fn(),
}));

import {
  getCaptureStatus,
  requestScreenCapturePermission,
  resetScreenCapturePermission,
} from "../lib/tauri";
import {
  resetCapturePermissionRepair,
  useCapturePermissionRepair,
} from "./useCapturePermissionRepair";

const status = (granted: boolean): CaptureStatus => ({
  displays_found: 1,
  screen_capture_granted: granted,
  messageCode: granted ? "displaysDetected" : "macosPermissionRequired",
  dev_binary_path: null,
});

describe("useCapturePermissionRepair", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    calls.length = 0;
    vi.mocked(resetScreenCapturePermission).mockImplementation(async () => void calls.push("reset"));
    vi.mocked(requestScreenCapturePermission).mockImplementation(async () => {
      calls.push("request");
      return false;
    });
    vi.mocked(getCaptureStatus).mockResolvedValue(status(false));
  });

  afterEach(() => {
    resetCapturePermissionRepair();
    vi.useRealTimers();
  });

  it("does nothing until it is called", async () => {
    useCapturePermissionRepair();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(calls).toEqual([]);
  });

  it("resets, asks, and restarts once the user allows it", async () => {
    const { repair, repairState } = useCapturePermissionRepair();
    await repair();
    expect(calls).toEqual(["reset", "request"]);
    expect(repairState.value).toBe("waiting");

    await vi.advanceTimersByTimeAsync(10_000);
    expect(relaunch).not.toHaveBeenCalled();

    vi.mocked(getCaptureStatus).mockResolvedValue(status(true));
    await vi.advanceTimersByTimeAsync(10_000);
    expect(calls).toEqual(["reset", "request", "relaunch"]);
  });

  it("asks only once however often it is pressed, from any view", async () => {
    await Promise.all([
      useCapturePermissionRepair().repair(),
      useCapturePermissionRepair().repair(),
    ]);
    await useCapturePermissionRepair().repair();
    expect(calls).toEqual(["reset", "request"]);
  });

  it("does not ask when the old entry could not be removed, and can be retried", async () => {
    vi.mocked(resetScreenCapturePermission).mockRejectedValueOnce("nope");
    const { repair, repairState } = useCapturePermissionRepair();
    await expect(repair()).rejects.toBe("nope");
    expect(calls).toEqual([]);
    expect(repairState.value).toBe("idle");

    await repair();
    expect(calls).toEqual(["reset", "request"]);
  });
});
