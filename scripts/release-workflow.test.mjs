import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";

const workflow = readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8");

test("every action is pinned to a commit, with its version in a comment", () => {
  const uses = workflow.split("\n").filter((line) => /^\s*-?\s*uses:/.test(line));
  assert.ok(uses.length > 0);
  for (const line of uses) {
    assert.match(line, /uses: [\w.-]+\/[\w.-]+@[0-9a-f]{40} # \S+$/, line.trim());
  }
});

test("the workflow is read only unless a job asks for more", () => {
  assert.match(workflow, /^permissions:\n {2}contents: read$/m);
  assert.doesNotMatch(workflow, /pull-requests: write/);
});

test("only a tag on main is built", () => {
  assert.match(workflow, /git merge-base --is-ancestor "\$GITHUB_SHA" origin\/main/);
});

test("the release gets the notes, and latest.json what changed", () => {
  assert.match(workflow, /releaseBody: \$\{\{ steps\.notes\.outputs\.body \}\}/);
  assert.match(workflow, /release-notes\.mjs set-latest/);
});

test("the release opens no pull requests and there is no copy of the cask here", () => {
  assert.doesNotMatch(workflow, /gh pr create|sync-homebrew-cask/);
  assert.ok(!existsSync(new URL("../homebrew-tap", import.meta.url)));
});
