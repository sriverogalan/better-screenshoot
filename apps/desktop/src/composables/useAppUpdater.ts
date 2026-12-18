import { computed, ref } from "vue";
import type { Update } from "@tauri-apps/plugin-updater";
import { parseErrorPayload } from "../i18n/resolveError";
import {
  checkForAppUpdate,
  downloadAndInstallAppUpdate,
  getAppVersion,
  isUpdaterSupported,
  summarizeUpdate,
  type UpdatePhase,
  type UpdateSummary,
} from "../lib/updater";

const phase = ref<UpdatePhase>("idle");
const currentVersion = ref<string | null>(null);
const updateSummary = ref<UpdateSummary | null>(null);
const errorMessage = ref<string | null>(null);
const statusCode = ref<AppUpdaterStatusCode | null>(null);
const downloadedBytes = ref(0);
const totalBytes = ref<number | null>(null);
const promptDismissed = ref(false);
const captureSessionActive = ref(false);

export type AppUpdaterStatusCode =
  | "unsupported"
  | "latest"
  | "checkFailed"
  | "captureActive"
  | "installFailed"
  | "backupFailed"
  | "unsafeLocation";

/** Reasons `prepare_update` gives for not installing. */
const REFUSALS: Record<string, AppUpdaterStatusCode> = {
  updateBackupFailed: "backupFailed",
  updateUnsafeLocation: "unsafeLocation",
};

function refusalOf(error: unknown): AppUpdaterStatusCode | undefined {
  const payload = typeof error === "string" ? parseErrorPayload(error) : null;
  return payload ? REFUSALS[payload.code] : undefined;
}

let pendingUpdate: Update | null = null;
let startupCheckScheduled = false;
let accumulatedBytes = 0;
let lastAutomaticCheckAt: number | null = null;
let retryPending = false;

/** The app can stay open for weeks, so it looks again once a day. */
export const AUTOMATIC_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;
/**
 * Timers in a hidden webview are slowed down and stop while the Mac sleeps, so the clock
 * is read on each tick instead of trusting one long timer.
 */
const AUTOMATIC_CHECK_TICK_MS = 60 * 60 * 1000;
/** A check that falls during a capture waits for it to end. */
const AUTOMATIC_CHECK_RETRY_MS = 60 * 1000;

const updateAvailable = computed(
  () => phase.value === "available" && updateSummary.value !== null,
);

/** Downloading or installing: the moment the app must not start anything else. */
const updating = computed(
  () => phase.value === "downloading" || phase.value === "installing",
);

const showPrompt = computed(
  () =>
    updateAvailable.value &&
    !promptDismissed.value &&
    !captureSessionActive.value,
);

function resetProgress() {
  downloadedBytes.value = 0;
  totalBytes.value = null;
  accumulatedBytes = 0;
}

function setPhase(next: UpdatePhase) {
  phase.value = next;
}

export function useAppUpdater() {
  async function loadCurrentVersion() {
    try {
      currentVersion.value = await getAppVersion();
    } catch {
      currentVersion.value = null;
    }
  }

  async function checkForUpdates(options: { silent?: boolean } = {}) {
    if (!isUpdaterSupported()) {
      if (!options.silent) {
        statusCode.value = "unsupported";
        errorMessage.value = null;
      }
      return false;
    }

    if (phase.value === "checking" || updating.value) {
      return false;
    }

    errorMessage.value = null;
    statusCode.value = null;
    setPhase("checking");

    try {
      const update = await checkForAppUpdate();
      pendingUpdate = update;

      if (!update) {
        setPhase("idle");
        updateSummary.value = null;
        if (!options.silent) {
          statusCode.value = "latest";
        }
        return false;
      }

      updateSummary.value = summarizeUpdate(update);
      promptDismissed.value = false;
      setPhase("available");
      return true;
    } catch (error) {
      pendingUpdate = null;
      updateSummary.value = null;
      // Nobody asked for this check, so there is no one to show the failure to.
      if (options.silent) {
        setPhase("idle");
        return false;
      }
      setPhase("error");
      statusCode.value = error instanceof Error ? null : "checkFailed";
      errorMessage.value = error instanceof Error ? error.message : null;
      return false;
    }
  }

  async function installAvailableUpdate() {
    if (!pendingUpdate || updating.value) {
      return;
    }

    if (captureSessionActive.value) {
      statusCode.value = "captureActive";
      errorMessage.value = null;
      return;
    }

    errorMessage.value = null;
    statusCode.value = null;
    resetProgress();
    setPhase("downloading");

    try {
      await downloadAndInstallAppUpdate(
        pendingUpdate,
        (progress) => {
          if (progress.totalBytes !== null) {
            totalBytes.value = progress.totalBytes;
            downloadedBytes.value = 0;
            accumulatedBytes = 0;
            return;
          }

          accumulatedBytes += progress.downloadedBytes;
          downloadedBytes.value = accumulatedBytes;
        },
        () => setPhase("installing"),
      );
    } catch (error) {
      setPhase("error");
      statusCode.value =
        refusalOf(error) ?? (error instanceof Error ? null : "installFailed");
      errorMessage.value = error instanceof Error ? error.message : null;
    }
  }

  function dismissPrompt() {
    promptDismissed.value = true;
  }

  function setCaptureSessionActive(active: boolean) {
    captureSessionActive.value = active;
  }

  /**
   * Looks for a new version a few seconds after start and then once a day, while
   * `isEnabled` says so. It only looks: installing always waits for the user's click.
   */
  function scheduleStartupCheck(delayMs = 5000, isEnabled: () => boolean = () => true) {
    if (startupCheckScheduled || !isUpdaterSupported()) {
      return;
    }

    startupCheckScheduled = true;

    const due = () =>
      lastAutomaticCheckAt === null ||
      Date.now() - lastAutomaticCheckAt >= AUTOMATIC_CHECK_INTERVAL_MS;

    const tick = () => {
      if (!isEnabled() || !due()) return;
      if (captureSessionActive.value || updating.value) {
        if (!retryPending) {
          retryPending = true;
          window.setTimeout(() => {
            retryPending = false;
            tick();
          }, AUTOMATIC_CHECK_RETRY_MS);
        }
        return;
      }
      lastAutomaticCheckAt = Date.now();
      void checkForUpdates({ silent: true });
    };

    window.setTimeout(() => {
      tick();
      window.setInterval(tick, AUTOMATIC_CHECK_TICK_MS);
    }, delayMs);
  }

  return {
    phase,
    currentVersion,
    updateSummary,
    errorMessage,
    statusCode,
    downloadedBytes,
    totalBytes,
    updateAvailable,
    updating,
    showPrompt,
    loadCurrentVersion,
    checkForUpdates,
    installAvailableUpdate,
    dismissPrompt,
    setCaptureSessionActive,
    scheduleStartupCheck,
  };
}
