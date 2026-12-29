import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { chosenFiles } from "./third-party-notices.mjs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("the app carries the third-party notices", () => {
  const { resources } = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json")).bundle;
  assert.equal(resources["../../../THIRD-PARTY-NOTICES.txt"], "THIRD-PARTY-NOTICES.txt");
});

test("the notices cover the font, the icons and the direct dependencies of the interface", () => {
  const notices = read("THIRD-PARTY-NOTICES.txt");
  const { dependencies } = JSON.parse(read("apps/desktop/package.json"));
  const names = Object.keys(dependencies).filter((name) => !name.startsWith("@better-screenshoot/"));
  for (const name of ["Libre Franklin", "Rust standard library", "tauri", ...names]) {
    assert.ok(notices.includes(`\n- ${name} `), `${name} is missing`);
  }
});

test("only a real choice of licences leaves texts out", () => {
  const files = ["LICENSE-APACHE", "LICENSE-MIT", "NOTICE"];
  assert.deepEqual(chosenFiles(files, "MIT OR Apache-2.0"), ["LICENSE-MIT", "NOTICE"]);
  assert.deepEqual(chosenFiles(files, "MIT/Apache-2.0"), ["LICENSE-MIT", "NOTICE"]);
  assert.deepEqual(chosenFiles(files, "Apache-2.0 AND MIT"), files);
  assert.deepEqual(chosenFiles(["LICENSE-APACHE"], "MIT OR Apache-2.0"), ["LICENSE-APACHE"]);
});
