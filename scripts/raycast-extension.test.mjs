import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";

const root = new URL("../", import.meta.url);
const extension = new URL("packages/better-screenshoot/", root);
const read = (path, base = root) => readFileSync(new URL(path, base), "utf8");
const { commands, icon } = JSON.parse(read("package.json", extension));

// The extension has its own npm install, which these tests do not need: they replace Raycast.
const raycast = `
  const call = (name) => (...args) => globalThis.raycast[name](...args);
  export const closeMainWindow = call("closeMainWindow");
  export const confirmAlert = call("confirmAlert");
  export const getApplications = call("getApplications");
  export const open = call("open");
  export const showFailureToast = call("showFailureToast");
  export const Clipboard = { copy: call("copy") };
`;
registerHooks({
  resolve: (specifier, context, next) =>
    specifier === "@raycast/api" || specifier === "@raycast/utils"
      ? { url: `data:text/javascript,${encodeURIComponent(raycast)}`, shortCircuit: true }
      : next(specifier, context),
});
const { runInApp } = await import(new URL("src/utils.ts", extension));

const APP = { name: "Zashot", bundleId: "com.betterscreenshoot.app" };
const GUIDE = "https://github.com/sriverogalan/zashot#install";
let calls;

beforeEach(() => {
  calls = [];
  const record = (name, result) => async (value) => {
    calls.push(value === undefined ? [name] : [name, value]);
    return result;
  };
  globalThis.raycast = {
    getApplications: async () => [APP],
    closeMainWindow: record("closeMainWindow"),
    confirmAlert: record("confirmAlert", true),
    open: record("open"),
    showFailureToast: async (error, options) => calls.push(["showFailureToast", error.message, options]),
    copy: record("copy"),
  };
});

test("every command has its file and icon, and the app knows its action", () => {
  const app = read("apps/desktop/src-tauri/src/deep_link.rs");
  const dispatch = app.slice(app.indexOf("fn dispatch_action"), app.indexOf("fn notify_external_blocked"));
  const actions = [...dispatch.matchAll(/"((?:capture|open)-[a-z]+)"/g)].map((match) => match[1]);

  // Only a shortcut the user sets in the app. Its link stays for whoever already uses it.
  assert.ok(actions.includes("capture-repeat"));
  const offered = new Set(actions.filter((action) => action !== "capture-repeat"));
  assert.deepEqual(commands.map((command) => command.name).sort(), [...offered].sort());
  for (const { name, icon } of commands) {
    assert.match(read(`src/${name}.tsx`, extension), new RegExp(`runInApp\\("${name}"\\)`));
    assert.ok(existsSync(new URL(`assets/${icon}`, extension)), icon);
  }
  assert.equal(readdirSync(new URL("src/", extension)).length, commands.length + 1);
});

test("the extension looks for the app by its real identifier and shows its own icon", () => {
  const { identifier } = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json"));
  assert.equal(identifier, APP.bundleId);
  assert.ok(existsSync(new URL(`assets/${icon}`, extension)));
});

test("with the app installed, Raycast closes before the capture and shows nothing over it", async () => {
  await runInApp("capture-screen");
  assert.deepEqual(calls, [["closeMainWindow"], ["open", "betterscreenshoot://capture-screen"]]);
});

test("without the app, a command leads to the install guide", async () => {
  globalThis.raycast.getApplications = async () => [{ name: "Safari", bundleId: "com.apple.Safari" }];
  await runInApp("capture-area");
  assert.deepEqual(calls.map(([name]) => name), ["confirmAlert", "open"]);
  assert.equal(calls[1][1], GUIDE);
});

test("saying no to the install guide opens nothing", async () => {
  globalThis.raycast.getApplications = async () => [];
  globalThis.raycast.confirmAlert = async () => false;
  await runInApp("capture-area");
  assert.deepEqual(calls, []);
});

test("if the list of apps fails, the command still tries the app", async () => {
  globalThis.raycast.getApplications = async () => {
    throw new Error("no list");
  };
  await runInApp("open-history");
  assert.deepEqual(calls.at(-1), ["open", "betterscreenshoot://open-history"]);
});

test("if the app cannot be opened, the message says why and offers the install guide", async () => {
  const open = globalThis.raycast.open;
  globalThis.raycast.open = async () => {
    throw new Error("no handler");
  };
  await runInApp("capture-gif");
  const [name, reason, { primaryAction }] = calls.at(-1);
  assert.deepEqual([name, reason], ["showFailureToast", "no handler"]);
  globalThis.raycast.open = open;
  await primaryAction.onAction();
  assert.deepEqual(calls.at(-1), ["open", GUIDE]);
});

test("if the install guide cannot be opened, its link can be copied", async () => {
  globalThis.raycast.getApplications = async () => [];
  globalThis.raycast.open = async () => {
    throw new Error("no browser");
  };
  await runInApp("capture-area");
  const [name, reason, { primaryAction }] = calls.at(-1);
  assert.deepEqual([name, reason], ["showFailureToast", "no browser"]);
  await primaryAction.onAction();
  assert.deepEqual(calls.at(-1), ["copy", GUIDE]);
});

test("the images of the README are in the media folder", () => {
  const images = [...read("README.md", extension).matchAll(/!\[[^\]]+\]\(([^)]+)\)/g)].map((match) => match[1]);
  assert.ok(images.length > 0);
  for (const image of images) {
    assert.match(image, /^media\//);
    assert.ok(existsSync(new URL(image, extension)), image);
  }
});
