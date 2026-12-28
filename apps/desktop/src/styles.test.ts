import { describe, expect, it } from "vitest";
import styles from "./styles.css?raw";

/** The cursor each selector gets, in the order of the file. */
function cursorOf(selector: string): string | undefined {
  let cursor: string | undefined;
  for (const [, selectors, body] of styles.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const names = selectors.replace(/\/\*[\s\S]*?\*\//g, "").split(",").map((name) => name.trim());
    if (names.includes(selector)) cursor = body.match(/cursor:\s*([\w-]+)/)?.[1] ?? cursor;
  }
  return cursor;
}

describe("cursors", () => {
  it.each(["button", "select", "a[href]", '[role="menuitem"]'])("shows the hand on %s", (name) => {
    expect(cursorOf(name)).toBe("pointer");
  });

  it.each(["button:disabled", "select:disabled"])("shows the arrow on %s", (name) => {
    expect(cursorOf(name)).toBe("default");
  });
});
