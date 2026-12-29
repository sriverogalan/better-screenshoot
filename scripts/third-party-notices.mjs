#!/usr/bin/env node
// Writes THIRD-PARTY-NOTICES.txt: the licences of everything that ships inside the app.
// Run it after changing dependencies. With --check it only says whether the file is up to date.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUTPUT = join(ROOT, "THIRD-PARTY-NOTICES.txt");
const TEXTS = join(ROOT, "scripts/third-party-licenses");
const REGENERATE = "pnpm notices";

const run = (command, args) =>
  execFileSync(command, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 });
const byText = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

// Packages published without their licence text. The texts come from their repositories.
const MISSING = [
  [/^(objc2(-.+)?|block2|dispatch2)$/, "objc2.txt"],
  [/^unic-/, "unic.txt"],
  [/^profiling(-procmacros)?$/, "profiling.txt"],
  [/^mac-notification-sys$/, "mac-notification-sys.txt"],
  [/^alloc-stdlib$/, "alloc-stdlib.txt"],
  [/^simd_helpers$/, "simd_helpers.txt"],
  [/^zune-inflate$/, "zune-inflate.txt"],
  [/^selectors$/, "MPL-2.0.txt"],
  [/^@vue\/devtools-api$/, "vue-devtools-api.txt"],
  [/^@tauri-apps\/plugin-/, "tauri.txt"],
  [/^@crabnebula\/tauri-plugin-drag$/, "tauri-plugin-drag.txt"],
];

function licenceFiles(dir) {
  const found = [];
  for (const name of readdirSync(dir).sort(byText)) {
    if (!/^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(name) || name.endsWith(".spdx")) continue;
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      found.push(...readdirSync(path).sort(byText).map((file) => join(path, file)));
    } else {
      found.push(path);
    }
  }
  return found;
}

/** With a choice of licences the app takes MIT, so the text of the others is left out. */
export function chosenFiles(files, licence) {
  const choice = /\bOR\b|\//.test(licence) && !/\bAND\b/.test(licence) && /\bMIT\b/.test(licence);
  const mit = files.filter((file) => /[-_.]MIT|MIT\.txt$/i.test(file));
  if (!choice || !mit.length) return files;
  return files.filter((file) => mit.includes(file) || /(notice|copyright|third-party)[^/]*$/i.test(file));
}

function texts({ name, version, licence, dir }) {
  const files = chosenFiles(licenceFiles(dir), licence);
  if (!files.length) {
    const fallback = MISSING.find(([pattern]) => pattern.test(name));
    if (!fallback) {
      throw new Error(`${name} ${version} (${licence}) has no licence text. Add it to scripts/third-party-licenses.`);
    }
    files.push(join(TEXTS, fallback[1]));
  }
  return files.map((file) => readFileSync(file, "utf8"));
}

function rustPackages() {
  const metadata = JSON.parse(
    run("cargo", ["metadata", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"]),
  );
  const packages = new Map(metadata.packages.map((item) => [item.id, item]));
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const pending = metadata.packages.filter((item) => item.name === "better-screenshoot" && !item.source).map((item) => item.id);
  const seen = new Set();
  while (pending.length) {
    const id = pending.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some(({ kind }) => kind === null)) pending.push(dep.pkg);
    }
  }
  return [...seen]
    .map((id) => packages.get(id))
    .filter((item) => item.source)
    .map((item) => ({
      name: item.name,
      version: item.version,
      licence: item.license ?? "see its text",
      url: item.repository ?? `https://crates.io/crates/${item.name}`,
      dir: dirname(item.manifest_path),
    }));
}

function npmPackages() {
  const list = (...args) =>
    Object.values(JSON.parse(run("pnpm", ["--filter", "@better-screenshoot/desktop", "licenses", "list", "--json", ...args]))).flat();
  // Tailwind is a build tool, but its base styles end up in the app's CSS.
  const shipped = [...list("--prod"), ...list("--dev").filter(({ name }) => name === "tailwindcss")];
  return shipped.flatMap(({ name, paths }) =>
    paths.map((dir) => {
      const { version, license } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
      return { name, version, licence: license ?? "MIT OR Apache-2.0", url: `https://www.npmjs.com/package/${name}`, dir };
    }),
  );
}

const line = ({ name, version, licence, url }) => `- ${name}${version ? ` ${version}` : ""} (${licence}) ${url}`;

function notices() {
  const own = (file) => [readFileSync(join(TEXTS, file), "utf8")];
  const fixed = [
    { name: "Libre Franklin", licence: "OFL-1.1", url: "https://github.com/googlefonts/Libre-Franklin", texts: own("libre-franklin.txt") },
    { name: "Rust standard library", licence: "MIT OR Apache-2.0", url: "https://github.com/rust-lang/rust", texts: own("rust-std.txt") },
  ];
  const load = (items) =>
    items
      .map((item) => ({ ...item, texts: texts(item) }))
      .sort((a, b) => byText(a.name, b.name) || byText(a.version, b.version));
  const npm = load(npmPackages());
  const rust = load(rustPackages());

  // Many packages share the same text, so each one is printed once with everything it covers.
  const groups = new Map();
  for (const item of [...fixed, ...npm, ...rust]) {
    for (const raw of item.texts) {
      const text = raw.replace(/\r\n/g, "\n").replace(/[ \t]+$/gm, "").replace(/^\n+/, "").trimEnd();
      const key = text.replace(/\s+/g, " ");
      if (!groups.has(key)) groups.set(key, { text, names: new Set() });
      groups.get(key).names.add(item.version ? `${item.name} ${item.version}` : item.name);
    }
  }
  const rule = "=".repeat(80);
  return `${[
    "THIRD-PARTY NOTICES",
    "",
    "Better Screenshoot includes the work below. Each one keeps its own licence, and the",
    "licence of Better Screenshoot does not change it. The texts follow the lists. The source",
    "of every package, also those under MPL-2.0, is at the address next to it.",
    "",
    `This file is generated: ${REGENERATE}`,
    "",
    "FONT AND LANGUAGE",
    ...fixed.map(line),
    "",
    "INTERFACE (npm)",
    ...npm.map(line),
    "",
    "APP (Rust)",
    ...rust.map(line),
    ...[...groups.values()].flatMap(({ text, names }) => ["", rule, [...names].join(", "), rule, "", text]),
  ].join("\n")}\n`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const content = notices();
  if (!process.argv.includes("--check")) {
    writeFileSync(OUTPUT, content);
    console.log(`Wrote THIRD-PARTY-NOTICES.txt (${Math.round(content.length / 1024)} KB)`);
  } else if (!existsSync(OUTPUT) || readFileSync(OUTPUT, "utf8") !== content) {
    console.error(`THIRD-PARTY-NOTICES.txt is out of date. Run: ${REGENERATE}`);
    process.exit(1);
  } else {
    console.log("THIRD-PARTY-NOTICES.txt is up to date.");
  }
}
