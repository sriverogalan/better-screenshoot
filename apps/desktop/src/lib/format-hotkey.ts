const KEY_SYMBOLS: Record<string, string> = {
  CommandOrControl: "⌘",
  Command: "⌘",
  Control: "⌃",
  Shift: "⇧",
  Option: "⌥",
  Alt: "⌥",
  Plus: "+",
  Backspace: "⌫",
  Delete: "⌦",
  Enter: "↩",
  Up: "↑",
  Down: "↓",
  Left: "←",
  Right: "→",
};

export function formatHotkey(shortcut: string): string {
  return shortcut
    .split("+")
    .map((part) => KEY_SYMBOLS[part] ?? part)
    .join("");
}
