#!/usr/bin/env node
// Checks that a release is signed with the updater key the app trusts.
//
//   node scripts/updater-key.mjs expected <tauri.conf.json>
//   node scripts/updater-key.mjs check <tauri.conf.json> <file.sig>
//
// It never sees the private key: it compares the key ID inside a signature made with it
// against the key ID of the public key in tauri.conf.json.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** Key ID as minisign shows it: the 8 bytes after the algorithm, read as a little-endian number. */
function keyIdFrom(bytes) {
  if (bytes.length < 10) throw new Error("too short");
  return Buffer.from(bytes.subarray(2, 10)).reverse().toString("hex").toUpperCase();
}

/** Second line of a minisign text file: the base64 key or signature. */
function payloadLine(text) {
  const line = text
    .split("\n")
    .map((value) => value.trim())
    .find((value) => value && !value.startsWith("untrusted comment:"));
  if (!line) throw new Error("no key or signature line");
  return Buffer.from(line, "base64");
}

/** Key ID of the `pubkey` value in tauri.conf.json (base64 of a minisign public key file). */
export function publicKeyId(pubkey) {
  const text = Buffer.from(pubkey, "base64").toString("utf8");
  return keyIdFrom(payloadLine(text));
}

/** Key ID of the key that made a Tauri `.sig` file (base64 of a minisign signature file). */
export function signatureKeyId(sig) {
  const text = Buffer.from(sig.trim(), "base64").toString("utf8");
  return keyIdFrom(payloadLine(text));
}

export function expectedKeyId(configText) {
  const pubkey = JSON.parse(configText)?.plugins?.updater?.pubkey;
  if (!pubkey) throw new Error("tauri.conf.json has no plugins.updater.pubkey.");
  return publicKeyId(pubkey);
}

/** Error text when the signing key is not the one the app trusts, or null when it is. */
export function keyMismatch(expected, actual, keyPath) {
  if (expected === actual) return null;
  return [
    `The key at ${keyPath} is not the updater key the app trusts.`,
    `  It signs with key ID ${actual}.`,
    `  Installed apps only accept updates signed with key ID ${expected}, the public key in apps/desktop/src-tauri/tauri.conf.json.`,
    "A release signed with it would be refused by every installed copy.",
    "Point TAURI_SIGNING_PRIVATE_KEY_PATH at the key with that ID (see docs/signing.md). Do not generate a new one.",
  ].join("\n");
}

function main([command, configPath, sigPath, keyPath = "the signing key"]) {
  if (!configPath) throw new Error("Usage: updater-key.mjs expected|check <tauri.conf.json> [file.sig] [key path]");
  const expected = expectedKeyId(readFileSync(configPath, "utf8"));
  if (command === "expected") {
    console.log(expected);
    return;
  }
  if (command !== "check" || !sigPath) throw new Error("Usage: updater-key.mjs check <tauri.conf.json> <file.sig> [key path]");
  const problem = keyMismatch(expected, signatureKeyId(readFileSync(sigPath, "utf8")), keyPath);
  if (problem) throw new Error(problem);
  console.log(`Updater key ${expected} matches tauri.conf.json.`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
