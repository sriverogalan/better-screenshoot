import { beforeEach, describe, expect, it, vi } from "vitest";

const getVersionMock = vi.fn();
const checkMock = vi.fn();
const relaunchMock = vi.fn();
const invokeMock = vi.fn();
const downloadMock = vi.fn();
const installMock = vi.fn();

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: () => getVersionMock(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string) => invokeMock(command),
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: () => checkMock(),
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: () => relaunchMock(),
}));

describe("updater", () => {
  beforeEach(() => {
    getVersionMock.mockReset();
    checkMock.mockReset();
    relaunchMock.mockReset();
    for (const mock of [invokeMock, downloadMock, installMock]) {
      mock.mockReset();
      mock.mockResolvedValue(undefined);
    }
    vi.resetModules();
  });

  it("returns the app version", async () => {
    getVersionMock.mockResolvedValue("0.2.0");
    const { getAppVersion } = await import("./updater");

    await expect(getAppVersion()).resolves.toBe("0.2.0");
  });

  it("skips update checks outside production builds", async () => {
    const { checkForAppUpdate, isUpdaterSupported } = await import("./updater");

    expect(isUpdaterSupported()).toBe(false);
    await expect(checkForAppUpdate()).resolves.toBeNull();
    expect(checkMock).not.toHaveBeenCalled();
  });

  const update = {
    version: "0.3.0",
    body: "Bug fixes",
    date: "2026-06-12T10:00:00Z",
    download: downloadMock,
    install: installMock,
  };

  it("summarizes an update", async () => {
    const { summarizeUpdate } = await import("./updater");
    expect(summarizeUpdate(update as never)).toEqual({
      version: "0.3.0",
      notes: "Bug fixes",
      date: "2026-06-12T10:00:00Z",
    });
  });

  it("saves the data between downloading and installing", async () => {
    const steps: string[] = [];
    downloadMock.mockImplementation(async () => void steps.push("download"));
    invokeMock.mockImplementation(async (command) => void steps.push(command));
    installMock.mockImplementation(async () => void steps.push("install"));
    relaunchMock.mockImplementation(async () => void steps.push("relaunch"));

    const { downloadAndInstallAppUpdate } = await import("./updater");
    await downloadAndInstallAppUpdate(update as never, undefined, () =>
      steps.push("downloaded"),
    );

    expect(steps).toEqual([
      "download",
      "downloaded",
      "prepare_update",
      "install",
      "relaunch",
    ]);
  });

  it("installs nothing when the preparation is refused", async () => {
    const refusal = '{"code":"updateBackupFailed"}';
    invokeMock.mockRejectedValue(refusal);

    const { downloadAndInstallAppUpdate } = await import("./updater");
    await expect(downloadAndInstallAppUpdate(update as never)).rejects.toBe(refusal);

    expect(installMock).not.toHaveBeenCalled();
    expect(relaunchMock).not.toHaveBeenCalled();
  });
});
