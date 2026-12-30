import { describe, expect, it } from "vitest";
import { DEFAULT_HOTKEYS, type HotkeyConfig } from "@better-screenshoot/shared-types";
import {
  findHotkeyConflict,
  hotkeyHasModifier,
  normalizeHotkey,
  restoredHotkeys,
} from "./hotkey-rules";

describe("hotkeyHasModifier", () => {
  it("accepts shortcuts with ⌘, ⌃ or ⌥", () => {
    expect(hotkeyHasModifier("CommandOrControl+Shift+X")).toBe(true);
    expect(hotkeyHasModifier("Control+Shift+4")).toBe(true);
    expect(hotkeyHasModifier("Option+Space")).toBe(true);
    expect(hotkeyHasModifier("Command+Shift+3")).toBe(true);
  });

  it("rejects a key alone or with only ⇧", () => {
    expect(hotkeyHasModifier("A")).toBe(false);
    expect(hotkeyHasModifier("Tab")).toBe(false);
    expect(hotkeyHasModifier("Enter")).toBe(false);
    expect(hotkeyHasModifier("Shift+X")).toBe(false);
  });

  it("lets F1-F20 work alone", () => {
    expect(hotkeyHasModifier("F5")).toBe(true);
    expect(hotkeyHasModifier("Shift+F13")).toBe(true);
  });

  it("treats no shortcut as fine", () => {
    expect(hotkeyHasModifier("")).toBe(true);
  });
});

describe("normalizeHotkey", () => {
  it("ignores aliases, order and case", () => {
    expect(normalizeHotkey("Shift+CommandOrControl+x")).toBe(normalizeHotkey("Command+Shift+X"));
    expect(normalizeHotkey("Alt+Cmd+S")).toBe(normalizeHotkey("CommandOrControl+Option+S"));
  });

  it("keeps ⌃ and ⌘ apart", () => {
    expect(normalizeHotkey("Control+Shift+4")).not.toBe(normalizeHotkey("Command+Shift+4"));
  });
});

describe("findHotkeyConflict", () => {
  const hotkeys: HotkeyConfig = { ...DEFAULT_HOTKEYS, capture_window: "" };

  it("names the action that already uses the shortcut", () => {
    expect(findHotkeyConflict(hotkeys, "capture_gif", "Shift+Command+X")).toBe("capture_area");
  });

  it("does not compare an action with itself", () => {
    expect(findHotkeyConflict(hotkeys, "capture_area", DEFAULT_HOTKEYS.capture_area)).toBeNull();
  });

  it("ignores empty shortcuts", () => {
    expect(findHotkeyConflict(hotkeys, "capture_gif", "")).toBeNull();
    expect(findHotkeyConflict({ ...hotkeys, capture_gif: "" }, "capture_scroll", "")).toBeNull();
  });

  it("does not mix up ⌃ and ⌘", () => {
    expect(findHotkeyConflict(hotkeys, "capture_gif", "Control+Shift+X")).toBeNull();
  });
});

describe("restoredHotkeys", () => {
  const current: HotkeyConfig = {
    capture_area: "Command+Shift+4",
    capture_screen: "Command+Shift+3",
    capture_window: "",
    capture_scroll: "F5",
    capture_gif: "A",
    capture_text: "T",
    capture_repeat: "R",
    open_history: "Control+H",
  };

  it("brings back every original shortcut", () => {
    expect(restoredHotkeys(current, DEFAULT_HOTKEYS, [])).toEqual(DEFAULT_HOTKEYS);
  });

  it("keeps the ones locked by «Replace system captures»", () => {
    expect(restoredHotkeys(current, DEFAULT_HOTKEYS, ["capture_area", "capture_screen"])).toEqual({
      ...DEFAULT_HOTKEYS,
      capture_area: "Command+Shift+4",
      capture_screen: "Command+Shift+3",
    });
  });
});
