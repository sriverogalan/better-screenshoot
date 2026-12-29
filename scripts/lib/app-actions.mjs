import { readFileSync } from "node:fs";

/** The actions a `betterscreenshoot://` link can ask for, read from the app. Sorted. */
export function appActions() {
  const app = readFileSync(new URL("../../apps/desktop/src-tauri/src/deep_link.rs", import.meta.url), "utf8");
  const dispatch = app.slice(app.indexOf("fn dispatch_action"), app.indexOf("fn notify_external_blocked"));
  const actions = [...dispatch.matchAll(/"((?:capture|open)-[a-z]+)"/g)].map((match) => match[1]);
  return [...new Set(actions)].sort();
}
