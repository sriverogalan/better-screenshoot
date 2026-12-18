#!/usr/bin/env node
// Builds the text of a release from docs/release-notes/<version>.md (what changed) and
// docs/release-install-notes.md (how to install).
//
//   node scripts/release-notes.mjs body <version>                 Full release body, to stdout
//   node scripts/release-notes.mjs changes <version>              What changed only, to stdout
//   node scripts/release-notes.mjs set-latest <latest.json> <version>
//                                                                 Puts what changed in latest.json
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Path of the notes the maintainer writes for one version. */
export function changesPath(version, root = ROOT) {
  return join(root, "docs", "release-notes", `${version}.md`);
}

/**
 * The "What changed" text of a release, without HTML comments. Throws when it is empty or
 * still has TODO lines, so a release never goes out with a draft.
 */
export function cleanChanges(text, version) {
  const changes = text.replace(/<!--[\s\S]*?-->/g, "").trim();
  if (!changes) {
    throw new Error(`docs/release-notes/${version}.md is empty. Write what changed in ${version}.`);
  }
  const todo = changes.split("\n").filter((line) => /\bTODO\b/.test(line));
  if (todo.length > 0) {
    throw new Error(
      `docs/release-notes/${version}.md still has TODO lines. Finish them before releasing:\n${todo.join("\n")}`,
    );
  }
  return changes;
}

/** Full release body: what changed first, then the install guide. */
export function releaseBody(changes, installNotes) {
  return `## What changed\n\n${changes}\n\n${installNotes.trim()}\n`;
}

/** latest.json with `notes` set to what changed, which the app shows in its update prompt. */
export function withNotes(manifestText, changes) {
  const manifest = JSON.parse(manifestText);
  manifest.notes = changes;
  return `${JSON.stringify(manifest, null, 2)}\n`;
}

export function readChanges(version, root = ROOT) {
  let text;
  try {
    text = readFileSync(changesPath(version, root), "utf8");
  } catch {
    throw new Error(
      `Missing docs/release-notes/${version}.md. Write a short list of what changed in ${version}.`,
    );
  }
  return cleanChanges(text, version);
}

export function readInstallNotes(root = ROOT) {
  return readFileSync(join(root, "docs", "release-install-notes.md"), "utf8");
}

function main([command, ...args]) {
  const version = (value) => {
    if (!value) throw new Error("Missing version, for example 0.9.3.");
    return value.replace(/^v/, "");
  };
  switch (command) {
    case "body":
      process.stdout.write(releaseBody(readChanges(version(args[0])), readInstallNotes()));
      return;
    case "changes":
      process.stdout.write(`${readChanges(version(args[0]))}\n`);
      return;
    case "set-latest": {
      const [path, value] = args;
      if (!path) throw new Error("Missing path to latest.json.");
      writeFileSync(path, withNotes(readFileSync(path, "utf8"), readChanges(version(value))));
      return;
    }
    default:
      throw new Error("Usage: release-notes.mjs body|changes <version> | set-latest <latest.json> <version>");
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
