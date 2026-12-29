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
  export const showToast = call("showToast");
  export const Toast = { Style: { Failure: "failure" } };
`;
registerHooks({
  resolve: (specifier, context, next) =>
    specifier === "@raycast/api"
      ? { url: `data:text/javascript,${encodeURIComponent(raycast)}`, shortCircuit: true }
      : next(specifier, context),
});
const { runInApp } = await import(new URL("src/utils.ts", extension));

const APP = { name: "Better Screenshoot", bundleId: "com.betterscreenshoot.app" };
const GUIDE = "https://github.com/sriverogalan/better-screenshoot#install";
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
    showToast: record("showToast"),
  };
});

test("every command has its file and icon, and the app knows its action", () => {
  const app = read("apps/desktop/src-tauri/src/deep_link.rs");
  const dispatch = app.slice(app.indexOf("fn dispatch_action"), app.indexOf("fn notify_external_blocked"));
  const actions = [...dispatch.matchAll(/"((?:capture|open)-[a-z]+)"/g)].map((match) => match[1]);

  assert.deepEqual(commands.map((command) => command.name).sort(), [...new Set(actions)].sort());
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

test("if the app cannot be opened, the message offers the install guide", async () => {
  const open = globalThis.raycast.open;
  globalThis.raycast.open = async () => {
    throw new Error("no handler");
  };
  await runInApp("capture-gif");
  const [name, toast] = calls.at(-1);
  assert.equal(name, "showToast");
  globalThis.raycast.open = open;
  await toast.primaryAction.onAction();
  assert.deepEqual(calls.at(-1), ["open", GUIDE]);
});
