import { getCurrentScope, onScopeDispose, ref, watch } from "vue";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useAppUpdater } from "./useAppUpdater";

/** Carries the version on offer, or null when there is none. */
const STATUS_EVENT = "app-update-status";
/** A window that opened later asks for the current state. */
const REQUEST_EVENT = "app-update-status-request";

function disposeWithScope(unlisten: Promise<UnlistenFn>) {
  if (getCurrentScope()) {
    onScopeDispose(() => void unlisten.then((stop) => stop()));
  }
}

/**
 * Runs in the window that checks for updates. Every webview has its own copy of the
 * updater state, so the menu bar panel only learns about a new version from here.
 */
export function useUpdateAnnouncer() {
  const { updateAvailable, updateSummary } = useAppUpdater();
  const offered = () => (updateAvailable.value ? (updateSummary.value?.version ?? null) : null);
  const announce = () => void emit(STATUS_EVENT, offered()).catch(() => undefined);

  watch(offered, announce);
  disposeWithScope(listen(REQUEST_EVENT, announce));
}

/** The version another window found, for places that do not check themselves. */
export function useAnnouncedUpdate() {
  const version = ref<string | null>(null);
  const unlisten = listen<string | null>(STATUS_EVENT, (event) => {
    version.value = event.payload ?? null;
  });
  disposeWithScope(unlisten);
  void unlisten.then(() => emit(REQUEST_EVENT)).catch(() => undefined);
  return version;
}
