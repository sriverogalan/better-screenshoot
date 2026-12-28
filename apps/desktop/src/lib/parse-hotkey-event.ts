export const MODIFIER_KEYS = new Set([
  "Meta",
  "Control",
  "Alt",
  "Shift",
  "OS",
  "Hyper",
  "Super",
]);

const CODE_TO_KEY: Record<string, string> = {
  Space: "Space",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backquote: "`",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Escape: "Esc",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Delete: "Delete",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
};

/**
 * Converts a KeyboardEvent into a tauri-plugin-global-shortcut accelerator string.
 * Returns null for incomplete chords (modifiers only) or Escape (cancel).
 *
 * ⌘ is saved as CommandOrControl and ⌃ as Control, so ⌃⇧4 never turns into ⌘⇧4.
 */
export function parseHotkeyEvent(event: KeyboardEvent): string | null {
  if (event.key === "Escape") return null;
  if (MODIFIER_KEYS.has(event.key)) return null;

  const parts: string[] = [];

  if (event.metaKey) {
    parts.push("CommandOrControl");
  }
  if (event.ctrlKey) {
    parts.push("Control");
  }
  if (event.shiftKey) {
    parts.push("Shift");
  }
  if (event.altKey) {
    parts.push("Option");
  }

  const key = keyFromEvent(event);
  if (!key) return null;

  parts.push(key);
  return parts.join("+");
}

/** The physical key, named as the shortcut plugin does. */
export function keyFromEvent(event: KeyboardEvent): string | null {
  if (isFunctionKey(event.key)) {
    return event.key;
  }

  if (event.code.startsWith("Digit")) {
    return event.code.slice(5);
  }

  if (event.code.startsWith("Key")) {
    return event.code.slice(3);
  }

  if (event.code.startsWith("Numpad")) {
    const suffix = event.code.slice(6);
    if (/^\d$/.test(suffix)) return `Numpad${suffix}`;
    return CODE_TO_KEY[event.code] ?? suffix;
  }

  return CODE_TO_KEY[event.code] ?? (event.key.length === 1 ? event.key.toUpperCase() : event.key);
}

/** F1 to F20, the keys that work as a shortcut without ⌘, ⌃ or ⌥. */
export function isFunctionKey(key: string): boolean {
  const match = /^F(\d{1,2})$/.exec(key);
  if (!match) return false;
  const number = Number(match[1]);
  return number >= 1 && number <= 20;
}
