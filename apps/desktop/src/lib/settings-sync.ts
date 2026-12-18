import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppSettings } from "@better-screenshoot/shared-types";
import { useSettingsStore } from "../stores/settings";

/**
 * Keeps this window's settings in step with what any window saves. The backend sends
 * `settings-changed` after each save; the store takes the new values without saving them.
 */
export function listenForSettingsChanges(): Promise<UnlistenFn> {
  const store = useSettingsStore();
  return listen<AppSettings>("settings-changed", (event) => {
    if (event.payload) store.apply(event.payload);
  });
}
