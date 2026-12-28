import { DEFAULT_EDITOR_SHORTCUTS, type EditorShortcuts } from "@better-screenshoot/shared-types";
import { normalizeHotkey } from "../hotkey-rules";
import { keyFromEvent, MODIFIER_KEYS } from "../parse-hotkey-event";

export type EditorAction = keyof EditorShortcuts;

/** Keys that do the same as another one, unless the user gave them their own action. */
const KEY_TWINS: Record<string, string> = { "=": "Plus", Delete: "Backspace" };

/** ⌘Q, ⌘W, ⌘H, ⌘M and ⌘, mean the same in every Mac app. */
const RESERVED = ["Q", "W", "H", "M", ","].map((key) => `Command+${key}`);

/** What ⌘ does to the text being typed. */
const TEXT_EDITING = ["A", "C", "V", "X", "Z", "Shift+Z"].map((keys) =>
  normalizeHotkey(`Command+${keys}`),
);

export function resolveEditorShortcuts(saved?: Partial<EditorShortcuts>): EditorShortcuts {
  return { ...DEFAULT_EDITOR_SHORTCUTS, ...saved };
}

export function isReservedShortcut(shortcut: string): boolean {
  return RESERVED.includes(normalizeHotkey(shortcut));
}

/**
 * Writes the keys pressed as a shortcut, by what the key types and not by where it is, so
 * "A" is the A of any keyboard. Global shortcuts go by position: macOS asks for that.
 */
export function parseEditorShortcut(event: KeyboardEvent): string | null {
  if (event.key === "Escape" || MODIFIER_KEYS.has(event.key)) return null;
  const { key, shift } = typedKey(event);
  if (!key) return null;
  return [
    event.metaKey && "CommandOrControl",
    event.ctrlKey && "Control",
    shift && "Shift",
    event.altKey && "Option",
    key,
  ]
    .filter(Boolean)
    .join("+");
}

function typedKey(event: KeyboardEvent): { key: string | null; shift: boolean } {
  const { key, code = "", shiftKey } = event;
  // ⌥ turns letters into symbols, and other alphabets have no A to Z: use the position.
  if (/^[a-z]$/i.test(key) && !event.altKey) return { key: key.toUpperCase(), shift: shiftKey };
  if (/^\d$/.test(key)) return { key, shift: shiftKey && code.startsWith("Numpad") };
  if (/^(Key|Digit)/.test(code) || event.altKey || key.length !== 1 || key === " ") {
    return { key: keyFromEvent(event), shift: shiftKey };
  }
  // ⇧ is already part of the symbol: "+" is one key on some keyboards and two on others.
  return { key: key === "+" ? "Plus" : key.toUpperCase(), shift: false };
}

/** The action for the keys pressed, if any. */
export function findEditorAction(
  event: KeyboardEvent,
  shortcuts: EditorShortcuts,
): EditorAction | null {
  const pressed = parseEditorShortcut(event);
  if (!pressed) return null;

  const parts = pressed.split("+");
  const twin = KEY_TWINS[parts[parts.length - 1]!];
  const attempts = [pressed];
  if (twin) attempts.push([...parts.slice(0, -1), twin].join("+"));
  // ⌃ does what ⌘ does, as it always has here, unless it has its own action.
  if (event.ctrlKey && !event.metaKey) {
    attempts.push(...attempts.map((keys) => keys.replace("Control", "Command")));
  }

  for (const attempt of attempts.map(normalizeHotkey)) {
    for (const [action, shortcut] of Object.entries(shortcuts) as Array<[EditorAction, string]>) {
      if (shortcut && normalizeHotkey(shortcut) === attempt) return action;
    }
  }
  return null;
}

/** `true` when the keys pressed write or edit text, so a text field must get them. */
export function belongsToTextField(event: KeyboardEvent): boolean {
  if (!event.metaKey && !event.ctrlKey) return true;
  const pressed = parseEditorShortcut(event);
  return !pressed || TEXT_EDITING.includes(normalizeHotkey(pressed).replace("Control", "Command"));
}
