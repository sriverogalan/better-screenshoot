import type { HotkeyConfig } from "@better-screenshoot/shared-types";
import { isFunctionKey } from "./parse-hotkey-event";

/** Names macOS treats as the same modifier. */
const MODIFIER_ALIASES: Record<string, string> = {
  COMMANDORCONTROL: "Command",
  COMMANDORCTRL: "Command",
  CMDORCTRL: "Command",
  CMDORCONTROL: "Command",
  COMMAND: "Command",
  CMD: "Command",
  SUPER: "Command",
  CONTROL: "Control",
  CTRL: "Control",
  OPTION: "Option",
  ALT: "Option",
  SHIFT: "Shift",
};

const MODIFIER_ORDER = ["Command", "Control", "Option", "Shift"];

/**
 * Writes a shortcut in one fixed form, so "Shift+CommandOrControl+x" and
 * "Command+Shift+X" compare as equal.
 */
export function normalizeHotkey(shortcut: string): string {
  const modifiers = new Set<string>();
  let key = "";
  for (const raw of shortcut.split("+")) {
    const part = raw.trim();
    if (!part) continue;
    const modifier = MODIFIER_ALIASES[part.toUpperCase()];
    if (modifier) modifiers.add(modifier);
    else key = part.toUpperCase();
  }
  const ordered = MODIFIER_ORDER.filter((modifier) => modifiers.has(modifier));
  return [...ordered, key].join("+");
}

/**
 * `true` when a shortcut is safe to use everywhere: it has ⌘, ⌃ or ⌥, or it is F1-F20.
 * ⇧ alone does not count, because ⇧A is just a capital A. An empty shortcut is fine.
 */
export function hotkeyHasModifier(shortcut: string): boolean {
  if (!shortcut.trim()) return true;
  const normalized = normalizeHotkey(shortcut);
  const parts = normalized.split("+");
  const key = parts[parts.length - 1] ?? "";
  if (isFunctionKey(key)) return true;
  return parts.some((part) => part === "Command" || part === "Control" || part === "Option");
}

/** The other action that already uses this shortcut, if any. */
export function findHotkeyConflict<Shortcuts extends object>(
  hotkeys: Shortcuts,
  action: keyof Shortcuts,
  shortcut: string,
): keyof Shortcuts | null {
  if (!shortcut.trim()) return null;
  const wanted = normalizeHotkey(shortcut);
  for (const [other, value] of Object.entries(hotkeys) as Array<[keyof Shortcuts, string]>) {
    if (other === action || !value.trim()) continue;
    if (normalizeHotkey(value) === wanted) return other;
  }
  return null;
}

/**
 * The original shortcuts. The ones locked by «Replace system captures» stay as they are,
 * because macOS still sends ⌘⇧3 and ⌘⇧4 to the app.
 */
export function restoredHotkeys(
  current: HotkeyConfig,
  defaults: HotkeyConfig,
  locked: Array<keyof HotkeyConfig>,
): HotkeyConfig {
  const next = { ...defaults };
  for (const key of locked) next[key] = current[key];
  return next;
}
