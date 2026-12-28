import { describe, expect, it } from "vitest";
import { DEFAULT_EDITOR_SHORTCUTS } from "@better-screenshoot/shared-types";
import {
  findEditorAction,
  isReservedShortcut,
  parseEditorShortcut,
  resolveEditorShortcuts,
} from "./shortcuts";

const key = (key: string, init: KeyboardEventInit = {}) => new KeyboardEvent("keydown", { key, ...init });
const action = (event: KeyboardEvent, saved = {}) =>
  findEditorAction(event, resolveEditorShortcuts(saved));

describe("editor shortcuts", () => {
  it("keeps every original shortcut working", () => {
    expect(action(key("v"))).toBe("tool_select");
    expect(action(key("c"))).toBe("tool_crop");
    expect(action(key("c", { metaKey: true }))).toBe("copy");
    expect(action(key("z", { metaKey: true }))).toBe("undo");
    expect(action(key("Z", { metaKey: true, shiftKey: true }))).toBe("redo");
    expect(action(key("s", { metaKey: true, shiftKey: true }))).toBe("save_as");
    expect(action(key("Backspace"))).toBe("delete_selected");
    expect(action(key("Delete"))).toBe("delete_selected");
    expect(action(key("0", { metaKey: true, code: "Digit0" }))).toBe("zoom_reset");
    expect(action(key("-", { metaKey: true, code: "Minus" }))).toBe("zoom_out");
    expect(action(key("s", { ctrlKey: true }))).toBe("save");
  });

  it("zooms in with + on any keyboard, and with =", () => {
    expect(action(key("+", { metaKey: true, code: "BracketRight" }))).toBe("zoom_in");
    expect(action(key("+", { metaKey: true, shiftKey: true, code: "Equal" }))).toBe("zoom_in");
    expect(action(key("=", { metaKey: true, code: "Equal" }))).toBe("zoom_in");
  });

  it("gives = and Delete to the action the user chose", () => {
    expect(action(key("=", { metaKey: true }), { pin: "CommandOrControl+=" })).toBe("pin");
    expect(action(key("Delete"), { delete_capture: "Delete" })).toBe("delete_capture");
  });

  it("uses the changed shortcut and frees the old one", () => {
    const saved = { tool_pen: "D", tool_arrow: "" };
    expect(action(key("d"), saved)).toBe("tool_pen");
    expect(action(key("p"), saved)).toBeNull();
    expect(action(key("a"), saved)).toBeNull();
  });

  it("goes by the letter typed, not by its place on the keyboard", () => {
    expect(parseEditorShortcut(key("a", { code: "KeyQ" }))).toBe("A");
    expect(parseEditorShortcut(key("å", { code: "KeyA", altKey: true }))).toBe("Option+A");
    expect(parseEditorShortcut(key("!", { code: "Digit1", shiftKey: true }))).toBe("Shift+1");
    expect(parseEditorShortcut(key("Meta", { metaKey: true }))).toBeNull();
  });

  it("records what it later recognises, for every default", () => {
    for (const [name, shortcut] of Object.entries(DEFAULT_EDITOR_SHORTCUTS)) {
      if (!shortcut) continue;
      const parts = shortcut.split("+");
      const last = parts[parts.length - 1]!;
      const event = key(last === "Plus" ? "+" : last, {
        metaKey: parts.includes("CommandOrControl"),
        shiftKey: parts.includes("Shift"),
      });
      expect(parseEditorShortcut(event)).toBe(shortcut);
      expect(action(event)).toBe(name);
    }
  });

  it("knows the combinations macOS keeps", () => {
    expect(isReservedShortcut("CommandOrControl+Q")).toBe(true);
    expect(isReservedShortcut("CommandOrControl+Shift+Q")).toBe(false);
  });
});
