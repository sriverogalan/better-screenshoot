import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { appActions } from "./lib/app-actions.mjs";

const root = new URL("../", import.meta.url);
const workflow = new URL("packages/alfred/workflow/", root);
const read = (path, base = workflow) => readFileSync(new URL(path, base), "utf8");
const actions = JSON.parse(read("actions.json"));
const plist = read("info.plist");

/** Runs list-actions with macOS replaced, so it also works on Linux. */
function listItems({ installed }) {
  let askedFor;
  const $ = {
    NSWorkspace: {
      sharedWorkspace: {
        URLForApplicationWithBundleIdentifier: (id) => {
          askedFor = id;
          return { isNil: () => !installed };
        },
      },
    },
    NSString: { stringWithContentsOfFileEncodingError: (path) => ({ js: read(path) }) },
  };
  const context = vm.createContext({ $, ObjC: { import() {} } });
  const source = read("list-actions").replace(/^#!.*/, "");
  const { items } = JSON.parse(vm.runInContext(`${source}\nrun();`, context));
  return { items, askedFor };
}

/** Runs run-action with `open` replaced, and returns what it would open. */
function runAction(action) {
  const bin = mkdtempSync(join(tmpdir(), "alfred-"));
  try {
    writeFileSync(join(bin, "open"), '#!/bin/sh\nprintf "%s" "$*"\n');
    chmodSync(join(bin, "open"), 0o755);
    const script = fileURLToPath(new URL("run-action", workflow));
    return spawnSync(script, [action], { encoding: "utf8", env: { PATH: `${bin}:/usr/bin:/bin` } });
  } finally {
    rmSync(bin, { recursive: true });
  }
}

test("the workflow offers exactly the actions the app knows, each with its icon", () => {
  const { items } = listItems({ installed: true });
  assert.deepEqual(items.map((item) => item.arg).sort(), appActions());
  for (const { arg, title, subtitle, match, icon } of items) {
    assert.ok(title && subtitle && match, arg);
    assert.equal(icon.path, `icons/${arg}.png`);
    assert.ok(existsSync(new URL(`packages/better-screenshoot/assets/${arg}.png`, root)), arg);
  }
});

test("without the app, the only row leads to the install guide", () => {
  const { items, askedFor } = listItems({ installed: false });
  const { identifier } = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json", root));
  assert.equal(askedFor, identifier);
  assert.deepEqual(items.map((item) => item.arg), ["install"]);
  for (const { match } of actions) assert.ok(items[0].match.includes(match));
  assert.equal(runAction("install").stdout, "https://github.com/sriverogalan/better-screenshoot#install");
});

test("each action opens its link, and anything else opens nothing", () => {
  for (const { action } of actions) {
    assert.equal(runAction(action).stdout, `betterscreenshoot://${action}`);
  }
  const unknown = runAction("https://example.com");
  assert.equal(unknown.status, 1);
  assert.equal(unknown.stdout, "");
});

test("Alfred can run both scripts, and the instructions name the default keyword", () => {
  for (const name of ["list-actions", "run-action"]) {
    assert.ok(plist.includes(`<string>${name}</string>`), name);
    assert.ok(statSync(new URL(name, workflow)).mode & 0o100, `${name} is not executable`);
  }
  const keyword = plist.match(/<key>default<\/key>\s*<string>([^<]+)</)[1];
  assert.ok(keyword.length >= 3);
  assert.ok(plist.includes(`via the \`${keyword}\` keyword`));
});

test("on a Mac, the built file has everything and the list runs", { skip: process.platform !== "darwin" }, () => {
  const file = execFileSync(fileURLToPath(new URL("scripts/build-alfred.sh", root)), { encoding: "utf8" }).trim();
  const folder = mkdtempSync(join(tmpdir(), "alfred-"));
  try {
    execFileSync("unzip", ["-q", file, "-d", folder]);
    execFileSync("plutil", ["-lint", join(folder, "info.plist")]);
    assert.ok(existsSync(join(folder, "icon.png")));
    const { items } = JSON.parse(execFileSync(join(folder, "list-actions"), { cwd: folder, encoding: "utf8" }));
    assert.ok(items.length > 0);
    for (const { icon } of items) if (icon) assert.ok(existsSync(join(folder, icon.path)), icon.path);
  } finally {
    rmSync(folder, { recursive: true });
  }
});
