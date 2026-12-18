import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { cleanChanges, readChanges, releaseBody, withNotes } from "./release-notes.mjs";

test("keeps the list and drops the comments", () => {
  const text = "<!--\nhow to write this\n-->\n- Fixed pins\n- Fixed full screen\n";
  assert.equal(cleanChanges(text, "1.0.0"), "- Fixed pins\n- Fixed full screen");
});

test("refuses notes that still have TODO lines", () => {
  assert.throws(() => cleanChanges("- Fixed pins\n- TODO: editor\n", "1.0.0"), /TODO: editor/);
});

test("refuses empty notes", () => {
  assert.throws(() => cleanChanges("<!-- only a comment -->\n", "1.0.0"), /is empty/);
});

test("explains which file is missing", () => {
  const root = mkdtempSync(join(tmpdir(), "release-notes-"));
  assert.throws(() => readChanges("1.0.0", root), /docs\/release-notes\/1\.0\.0\.md/);
  mkdirSync(join(root, "docs", "release-notes"), { recursive: true });
  writeFileSync(join(root, "docs", "release-notes", "1.0.0.md"), "- Fixed pins\n");
  assert.equal(readChanges("1.0.0", root), "- Fixed pins");
});

test("the release body starts with what changed and ends with the install guide", () => {
  const body = releaseBody("- Fixed pins", "## Get started (macOS)\n\nbrew install\n");
  assert.equal(body, "## What changed\n\n- Fixed pins\n\n## Get started (macOS)\n\nbrew install\n");
});

test("latest.json gets what changed and keeps everything else", () => {
  const manifest = JSON.stringify({ version: "1.0.0", notes: "Better Screenshoot 1.0.0", platforms: { a: 1 } });
  const result = JSON.parse(withNotes(manifest, "- Fixed pins"));
  assert.deepEqual(result, { version: "1.0.0", notes: "- Fixed pins", platforms: { a: 1 } });
});
