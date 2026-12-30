export interface DisplayInfo {
  id: number;
  name: string;
  width: number;
  height: number;
  scale_factor: number;
  is_primary: boolean;
  x: number;
  y: number;
}

export interface Region {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface CaptureRecord {
  id: string;
  file_path: string;
  width: number;
  height: number;
  created_at: string;
  tags: string[];
  favorite: boolean;
}

export type SystemCaptureMode = "independent" | "replace_system";

/** Where a capture is shown once it is taken. With `nothing` it is only copied and saved. */
export type AfterCapture = "editor" | "thumbnail" | "nothing";

/** Who lets the user pick a region: macOS, or the app, which can repeat it. */
export type RegionSelector = "system" | "app";

export interface AppSettings {
  save_directory: string;
  auto_copy: boolean;
  auto_save: boolean;
  allow_external_control: boolean;
  system_capture_mode: SystemCaptureMode;
  hotkeys: HotkeyConfig;
  /** Only the editor shortcuts the user changed. The rest come from DEFAULT_EDITOR_SHORTCUTS. */
  editor_shortcuts: Partial<EditorShortcuts>;
  locale: AppLocale;
  onboarding_completed: boolean;
  appearance: AppAppearance;
  capture_delay_secs: number;
  hide_desktop_icons: boolean;
  /** Look for a new version on GitHub at start and once a day. Never installs by itself. */
  check_updates_automatically: boolean;
  /** Open each capture in the editor, show it as a floating thumbnail, or neither. */
  after_capture: AfterCapture;
  region_selector: RegionSelector;
}

export interface HotkeyConfig {
  capture_area: string;
  /** Captures the last region again. */
  capture_repeat: string;
  capture_screen: string;
  capture_window: string;
  capture_scroll: string;
  capture_gif: string;
  /** Copies the text or the QR code of a region. Not the editor's `copy_text`. */
  capture_text: string;
  open_history: string;
}

/** Shortcuts that only work inside the editor. An empty one is turned off. */
export interface EditorShortcuts {
  tool_select: string;
  tool_arrow: string;
  tool_rect: string;
  tool_step: string;
  tool_text: string;
  tool_highlight: string;
  tool_pen: string;
  tool_blur: string;
  tool_crop: string;
  undo: string;
  redo: string;
  delete_selected: string;
  copy: string;
  save: string;
  save_as: string;
  copy_text: string;
  pin: string;
  delete_capture: string;
  zoom_in: string;
  zoom_out: string;
  zoom_reset: string;
}

export type AppAppearance = "auto" | "light" | "dark";

export type AppLocale = "en" | "es" | "fr" | "de" | "pt" | "it";

export const DEFAULT_HOTKEYS: HotkeyConfig = {
  capture_area: "CommandOrControl+Shift+X",
  /** Off until the user sets one. */
  capture_repeat: "",
  capture_screen: "CommandOrControl+Shift+Option+S",
  capture_window: "CommandOrControl+Shift+Option+W",
  capture_scroll: "CommandOrControl+Shift+Option+L",
  capture_gif: "CommandOrControl+Shift+Option+G",
  capture_text: "CommandOrControl+Shift+Option+T",
  open_history: "CommandOrControl+Shift+H",
};

export const DEFAULT_EDITOR_SHORTCUTS: EditorShortcuts = {
  tool_select: "V",
  tool_arrow: "A",
  tool_rect: "R",
  tool_step: "N",
  tool_text: "T",
  tool_highlight: "H",
  tool_pen: "P",
  tool_blur: "B",
  tool_crop: "C",
  undo: "CommandOrControl+Z",
  redo: "CommandOrControl+Shift+Z",
  delete_selected: "Backspace",
  copy: "CommandOrControl+C",
  save: "CommandOrControl+S",
  save_as: "CommandOrControl+Shift+S",
  copy_text: "",
  pin: "",
  delete_capture: "",
  zoom_in: "CommandOrControl+Plus",
  zoom_out: "CommandOrControl+-",
  zoom_reset: "CommandOrControl+0",
};

/** Shortcuts that replace native macOS captures. */
export const SYSTEM_REPLACEMENT_HOTKEYS = {
  capture_screen: "Command+Shift+3",
  capture_area: "Command+Shift+4",
} as const satisfies Pick<HotkeyConfig, "capture_screen" | "capture_area">;

export const DEFAULT_SETTINGS: AppSettings = {
  save_directory: "",
  auto_copy: true,
  auto_save: true,
  allow_external_control: true,
  system_capture_mode: "independent",
  hotkeys: DEFAULT_HOTKEYS,
  editor_shortcuts: {},
  locale: "en",
  onboarding_completed: false,
  appearance: "auto",
  capture_delay_secs: 0,
  hide_desktop_icons: false,
  check_updates_automatically: true,
  after_capture: "thumbnail",
  region_selector: "system",
};
