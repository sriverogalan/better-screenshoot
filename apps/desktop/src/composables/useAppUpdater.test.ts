import { beforeEach, describe, expect, it, vi } from "vitest";

const installMock = vi.fn();
const checkMock = vi.fn(async () => ({ version: "0.9.3" }) as unknown);

vi.mock("../lib/updater", () => ({
  isUpdaterSupported: () => true,
  getAppVersion: async () => "0.9.2",
  checkForAppUpdate: () => checkMock(),
  summarizeUpdate: () => ({ version: "0.9.3", notes: null, date: null }),
  downloadAndInstallAppUpdate: (...args: unknown[]) => installMock(...args),
}));

async function withUpdateAvailable() {
  const { useAppUpdater } = await import("./useAppUpdater");
  const updater = useAppUpdater();
  await updater.checkForUpdates();
  return updater;
}

describe("useAppUpdater", () => {
  beforeEach(() => {
    installMock.mockReset();
    checkMock.mockReset();
    checkMock.mockImplementation(async () => ({ version: "0.9.3" }));
    vi.resetModules();
  });

  it.each([
    ['{"code":"updateBackupFailed"}', "backupFailed"],
    ['{"code":"updateUnsafeLocation"}', "unsafeLocation"],
    ["Cross-device link (os error 18)", "installFailed"],
  ])("explains why %s stopped the update", async (error, code) => {
    installMock.mockRejectedValue(error);
    const updater = await withUpdateAvailable();

    await updater.installAvailableUpdate();

    expect(updater.phase.value).toBe("error");
    expect(updater.statusCode.value).toBe(code);
  });

  it("does not start a second update while one is being installed", async () => {
    installMock.mockImplementation(
      (_update, _progress, onDownloaded: () => void) =>
        new Promise(() => onDownloaded()),
    );
    const updater = await withUpdateAvailable();

    void updater.installAvailableUpdate();
    expect(updater.phase.value).toBe("installing");
    void updater.installAvailableUpdate();
    await updater.checkForUpdates();

    expect(installMock).toHaveBeenCalledOnce();
    expect(updater.phase.value).toBe("installing");
  });

  it("keeps a failed automatic check to itself", async () => {
    checkMock.mockRejectedValue("offline");
    const { useAppUpdater } = await import("./useAppUpdater");
    const updater = useAppUpdater();

    await updater.checkForUpdates({ silent: true });

    expect(updater.phase.value).toBe("idle");
    expect(updater.statusCode.value).toBeNull();
  });

  it("hides the prompt while a capture is running", async () => {
    const updater = await withUpdateAvailable();
    expect(updater.showPrompt.value).toBe(true);

    updater.setCaptureSessionActive(true);
    expect(updater.showPrompt.value).toBe(false);

    updater.setCaptureSessionActive(false);
    expect(updater.showPrompt.value).toBe(true);
  });
});
