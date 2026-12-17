import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "installing"
  | "error";

export interface UpdateSummary {
  version: string;
  notes: string | null;
  date: string | null;
}

export interface UpdateProgress {
  downloadedBytes: number;
  totalBytes: number | null;
}

export async function getAppVersion(): Promise<string> {
  return getVersion();
}

export function isUpdaterSupported(): boolean {
  return import.meta.env.PROD;
}

export function summarizeUpdate(update: Update): UpdateSummary {
  return {
    version: update.version,
    notes: update.body ?? null,
    date: update.date ?? null,
  };
}

export async function checkForAppUpdate(): Promise<Update | null> {
  if (!isUpdaterSupported()) {
    return null;
  }

  return check();
}

/**
 * Downloads, saves a copy of the user's data, installs and reopens the app.
 *
 * `prepare_update` also checks that the updater is going to replace the app and not
 * something else. If it rejects, nothing has been touched and nothing is installed.
 */
export async function downloadAndInstallAppUpdate(
  update: Update,
  onProgress?: (progress: UpdateProgress) => void,
  onDownloaded?: () => void,
): Promise<void> {
  await update.download((event: DownloadEvent) => {
    if (!onProgress) {
      return;
    }

    switch (event.event) {
      case "Started":
        onProgress({
          downloadedBytes: 0,
          totalBytes: event.data.contentLength ?? null,
        });
        break;
      case "Progress":
        onProgress({
          downloadedBytes: event.data.chunkLength,
          totalBytes: null,
        });
        break;
      case "Finished":
        break;
    }
  });

  onDownloaded?.();
  await invoke("prepare_update");
  await update.install();
  await relaunch();
}
