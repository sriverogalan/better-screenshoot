import { readonly, ref } from "vue";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  getCaptureStatus,
  requestScreenCapturePermission,
  resetScreenCapturePermission,
} from "../lib/tauri";

/** `waiting`: the old entry is gone and macOS is asking the user for a new one. */
export type CapturePermissionRepairState = "idle" | "working" | "waiting";

const POLL_MS = 2000;

// Shared by every view, so leaving the one that started the repair does not lose it.
const state = ref<CapturePermissionRepairState>("idle");
let poll: ReturnType<typeof setInterval> | null = null;

function stopPolling() {
  if (poll !== null) clearInterval(poll);
  poll = null;
}

/** macOS applies a new grant to the app once it restarts. */
async function relaunchOnceGranted() {
  const status = await getCaptureStatus().catch(() => null);
  if (!status?.screen_capture_granted || poll === null) return;
  stopPolling();
  await relaunch();
}

/**
 * Drops the entry macOS kept for the previous version, asks for access again and restarts
 * the app when the user allows it. Only ever called from a button.
 *
 * Restarting before the user answers would leave them with a prompt for an app that closed.
 */
async function repair() {
  if (state.value !== "idle") return;
  state.value = "working";
  try {
    await resetScreenCapturePermission();
  } catch (error) {
    state.value = "idle";
    throw error;
  }
  state.value = "waiting";
  poll = setInterval(() => void relaunchOnceGranted(), POLL_MS);
  // If the prompt does not appear, the waiting notice still leads to System Settings.
  await requestScreenCapturePermission().catch(() => false);
}

export function useCapturePermissionRepair() {
  return { repairState: readonly(state), repair, restartApp: relaunch };
}

/** Tests only: the state outlives the components. */
export function resetCapturePermissionRepair() {
  stopPolling();
  state.value = "idle";
}
