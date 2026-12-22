import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { expectedKeyId, keyMismatch, publicKeyId, signatureKeyId } from "./updater-key.mjs";

// A throwaway key pair made for this test with `tauri signer generate`: its public key and a
// signature of a small file. The private key was deleted.
const TEST_PUBKEY = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDU4QzM3OTVCMTM1NzBCM0YKUldRL0MxY1RXM25EV0JHNGozSWJqdkdWYVVGemIxSmZuQlM2aDdPdGFVaEI0N2J1eWw2dXRSU1oK";
const TEST_SIGNATURE = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRL0MxY1RXM25EV0UvSEFDRUZwZ2hSay9QV2NVL0pTdjB3aWVScHczV1NpWUhCL21mZDVHcDhIWnQyN21pM0Fkem9HZ3ZrN0ViVmxsVU5hM2E5c0dydE5WTHd4S0VXL0FRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NTgzNDg2CWZpbGU6cHJvYmUKaUgxSXJQbFNtcjlvUXNCeU5WdGk2VWhtbFNWYW1PbDRkMVY3L3orNDRiS1R0RlM4UUYyWnBWMWtFV0QzVDNZQ2FUVS9Idi9jS0lHVWgwNi9hd0VzQkE9PQo=";

test("reads the key ID of a public key", () => {
  assert.equal(publicKeyId(TEST_PUBKEY), "58C3795B13570B3F");
});

test("reads the key ID of the key that made a signature", () => {
  assert.equal(signatureKeyId(TEST_SIGNATURE), "58C3795B13570B3F");
});

test("the app trusts the key that signs the published releases", () => {
  const config = readFileSync(new URL("../apps/desktop/src-tauri/tauri.conf.json", import.meta.url), "utf8");
  assert.equal(expectedKeyId(config), "8E28BF6987E5F9CD");
});

test("a matching key passes", () => {
  assert.equal(keyMismatch("8E28BF6987E5F9CD", "8E28BF6987E5F9CD", "key"), null);
});

test("another key is refused, naming the key the app expects", () => {
  const problem = keyMismatch("8E28BF6987E5F9CD", "C1BCC38CE171B37", "/tmp/old.key");
  assert.match(problem, /\/tmp\/old\.key is not the updater key/);
  assert.match(problem, /key ID 8E28BF6987E5F9CD/);
  assert.match(problem, /key ID C1BCC38CE171B37/);
});
