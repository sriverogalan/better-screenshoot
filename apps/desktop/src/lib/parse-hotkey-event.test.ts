import { describe, expect, it } from "vitest";
import { isFunctionKey, parseHotkeyEvent } from "./parse-hotkey-event";

function keyEvent(partial: Partial<KeyboardEvent> & { key: string; code: string }): KeyboardEvent {
  return {
    key: partial.key,
    code: partial.code,
    metaKey: partial.metaKey ?? false,
    ctrlKey: partial.ctrlKey ?? false,
    shiftKey: partial.shiftKey ?? false,
    altKey: partial.altKey ?? false,
  } as KeyboardEvent;
}

describe("parseHotkeyEvent", () => {
  it("saves ⌘ as CommandOrControl", () => {
    expect(
      parseHotkeyEvent(
        keyEvent({ key: "x", code: "KeyX", metaKey: true, shiftKey: true }),
      ),
    ).toBe("CommandOrControl+Shift+X");
  });

  it("keeps ⌃ apart from ⌘", () => {
    expect(
      parseHotkeyEvent(keyEvent({ key: "4", code: "Digit4", ctrlKey: true, shiftKey: true })),
    ).toBe("Control+Shift+4");
    expect(
      parseHotkeyEvent(
        keyEvent({ key: "s", code: "KeyS", ctrlKey: true, shiftKey: true, altKey: true }),
      ),
    ).toBe("Control+Shift+Option+S");
    expect(
      parseHotkeyEvent(keyEvent({ key: "k", code: "KeyK", metaKey: true, ctrlKey: true })),
    ).toBe("CommandOrControl+Control+K");
  });

  it("returns null for Escape and modifier-only presses", () => {
    expect(parseHotkeyEvent(keyEvent({ key: "Escape", code: "Escape" }))).toBeNull();
    expect(parseHotkeyEvent(keyEvent({ key: "Shift", code: "ShiftLeft", shiftKey: true }))).toBeNull();
    expect(parseHotkeyEvent(keyEvent({ key: "Meta", code: "MetaLeft", metaKey: true }))).toBeNull();
  });

  it("supports function and digit keys", () => {
    expect(parseHotkeyEvent(keyEvent({ key: "F12", code: "F12", metaKey: true }))).toBe(
      "CommandOrControl+F12",
    );
    expect(parseHotkeyEvent(keyEvent({ key: "3", code: "Digit3", metaKey: true, shiftKey: true }))).toBe(
      "CommandOrControl+Shift+3",
    );
  });

  it("knows which function keys exist", () => {
    expect(isFunctionKey("F1")).toBe(true);
    expect(isFunctionKey("F20")).toBe(true);
    expect(isFunctionKey("F0")).toBe(false);
    expect(isFunctionKey("F21")).toBe(false);
    expect(isFunctionKey("F99")).toBe(false);
    expect(isFunctionKey("Fn")).toBe(false);
  });
});
