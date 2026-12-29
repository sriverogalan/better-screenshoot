import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const conf = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json"));

test("the app is called Zashot, and so is the DMG the tap gets", () => {
  assert.equal(conf.productName, "Zashot");
  const workflow = read(".github/workflows/release.yml");
  assert.match(workflow, /\/Zashot_\$\{VERSION\}_aarch64\.dmg"/);
  assert.match(workflow, /client_payload\[app\]=Zashot"/);
});

// Installed copies know the app by these. A new value loses the data, the permission, the
// updates, the login item or the links of everyone who installed it as Better Screenshoot.
test("what installed copies depend on keeps the old name", () => {
  assert.equal(conf.identifier, "com.betterscreenshoot.app");
  assert.equal(conf.mainBinaryName, undefined);
  assert.match(read("apps/desktop/src-tauri/Cargo.toml"), /^name = "better-screenshoot"$/m);
  assert.deepEqual(conf.plugins["deep-link"].desktop.schemes, ["betterscreenshoot"]);
  assert.deepEqual(conf.plugins.updater.endpoints, [
    "https://github.com/sriverogalan/better-screenshoot/releases/latest/download/latest.json",
  ]);
  const backup = read("apps/desktop/src-tauri/src/data_backup.rs");
  assert.match(backup, /FOLDER: &str = "Better Screenshoot Backups"/);
  assert.match(backup, /DATABASE: &str = "better-screenshoot\.db"/);
  assert.match(read("apps/desktop/src-tauri/src/startup_window.rs"), /LOGIN_ITEM: &str = "Better Screenshoot"/);
  assert.match(read("apps/desktop/src-tauri/src/lib.rs"), /\.app_name\(startup_window::LOGIN_ITEM\)/);
});

test("the texts say Zashot, except for the folder of the copies", () => {
  for (const folder of ["apps/desktop/src/locales", "apps/desktop/src-tauri/locales"]) {
    for (const file of readdirSync(new URL(`../${folder}`, import.meta.url)).filter((name) => name.endsWith(".json"))) {
      const text = read(`${folder}/${file}`);
      assert.doesNotMatch(text.replaceAll("Better Screenshoot Backups", ""), /Better ?Screenshoot/, `${folder}/${file}`);
      assert.match(text, /Zashot/, `${folder}/${file}`);
      if (folder.includes("src-tauri")) assert.match(text, /Better Screenshoot Backups/, file);
    }
  }
});
