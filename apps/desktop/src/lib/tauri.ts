import type {
  AppSettings,
  CaptureRecord,
  DisplayInfo,
  HotkeyConfig,
  Region,
  SystemCaptureMode,
} from "@better-screenshoot/shared-types";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export interface SavedCapture {
  id: string;
  file_path: string;
  width: number;
  height: number;
  created_at: string;
  /** It has an entry in the history. Otherwise it only exists as a working file. */
  in_library: boolean;
  /** Just taken, as opposed to opened from the history. */
  fresh: boolean;
}

export interface CaptureStatus {
  displays_found: number;
  screen_capture_granted: boolean;
  messageCode: string;
  messageParams?: Record<string, string | number> | null;
  dev_binary_path: string | null;
}

export async function getCaptureStatus(): Promise<CaptureStatus> {
  return invoke("get_capture_status");
}

export async function requestScreenCapturePermission(): Promise<boolean> {
  return invoke("request_screen_capture_permission");
}

export async function resetScreenCapturePermission(): Promise<void> {
  return invoke("reset_screen_capture_permission");
}

export async function openScreenRecordingSettings(): Promise<void> {
  return invoke("open_screen_recording_settings");
}

export interface SystemScreenshotShortcut {
  id: number;
  label: string;
  enabled: boolean;
}

export interface SystemCaptureStatus {
  mode: SystemCaptureMode;
  effective_mode: SystemCaptureMode;
  drift_detected: boolean;
  can_restore: boolean;
  system_shortcuts: SystemScreenshotShortcut[];
  app_hotkeys: HotkeyConfig;
  messageCode?: string | null;
}

export interface SystemCaptureModeResult {
  messageCode: string;
  status: SystemCaptureStatus;
  settings: AppSettings;
}

export async function getSystemCaptureStatus(): Promise<SystemCaptureStatus> {
  return invoke("get_system_capture_status");
}

export async function setSystemCaptureMode(
  mode: SystemCaptureMode,
): Promise<SystemCaptureModeResult> {
  return invoke("set_system_capture_mode", { mode });
}

/** What the region overlay is being used for, and on which screen. */
export interface RegionSelectorState {
  tool: "area" | "scroll" | "gif";
  display: DisplayInfo;
  /** Windows that a click picks, front to back. */
  windows: PickableWindow[];
}

export interface PickableWindow extends Region {
  pid: number;
}

export async function regionSelectorState(): Promise<RegionSelectorState | null> {
  return invoke("region_selector_state");
}

export async function cancelRegionSelector(): Promise<void> {
  return invoke("cancel_region_selector");
}

export async function completeRegionSelection(
  tool: RegionSelectorState["tool"],
  displayId: number,
  region: Region,
  windowPid: number | null = null,
): Promise<void> {
  return invoke("complete_region_selection", { tool, displayId, region, windowPid });
}

export interface RecorderProgress {
  kind: "gif" | "scroll";
  phase: "ready" | "recording" | "finishing";
  elapsedMs: number;
  maxMs: number;
  height: number;
  lost: boolean;
}

export async function recorderState(): Promise<RecorderProgress | null> {
  return invoke("recorder_state");
}

export async function recorderAdvance(): Promise<void> {
  return invoke("recorder_advance");
}

export async function recorderCancel(): Promise<void> {
  return invoke("recorder_cancel");
}

export async function takePendingCapture(): Promise<SavedCapture | null> {
  return invoke("take_pending_capture");
}

/** The page asked for while the library was still loading, if any. */
export async function takeStartRoute(): Promise<string | null> {
  return invoke("take_start_route");
}

/** The version that ran before this one, only the first time it is asked after an update. */
export async function takeUpdatedFrom(): Promise<string | null> {
  return invoke("take_updated_from");
}

export async function openCaptureInEditor(captureId: string): Promise<void> {
  return invoke("open_capture_in_editor", { captureId });
}

export async function closeEditorWindow(): Promise<void> {
  return invoke("close_editor");
}

/** The capture in the floating thumbnail, and the small image that follows a drag. */
export interface ThumbnailState {
  capture: SavedCapture;
  drag_icon: string;
}

/** `null` once another capture has taken the thumbnail's place. */
export async function thumbnailState(): Promise<ThumbnailState | null> {
  return invoke("thumbnail_state");
}

export async function thumbnailReady(): Promise<void> {
  return invoke("thumbnail_ready");
}

export async function closeThumbnail(): Promise<void> {
  return invoke("close_thumbnail");
}

/** Opens the capture in the editor, which closes the thumbnail. */
export async function editThumbnail(): Promise<void> {
  return invoke("edit_thumbnail");
}

/** Adds the capture to the library. */
export async function saveThumbnail(): Promise<ThumbnailState | null> {
  return invoke("save_thumbnail");
}

/** The short message near the bottom of the screen. */
export type Notice =
  | { kind: "reading" }
  | { kind: "text"; preview: string }
  | { kind: "code"; preview: string }
  | { kind: "nothing" }
  | { kind: "captured" }
  | { kind: "copied" }
  | { kind: "saved" };

export async function noticeState(): Promise<Notice | null> {
  return invoke("notice_state");
}

export async function noticeReady(): Promise<void> {
  return invoke("notice_ready");
}

export function isGifPath(filePath: string): boolean {
  return filePath.toLowerCase().endsWith(".gif");
}

/**
 * URL of a capture on disk. `version` changes when the file does, so an edited capture is
 * not served from the webview's cache.
 */
export function captureFileSrc(filePath: string, version: number | string = 0): string {
  const src = convertFileSrc(filePath);
  return version ? `${src}?v=${version}` : src;
}

/** A capture in the history. `version` is 0 when its file no longer exists. */
export interface HistoryItem extends CaptureRecord {
  version: number;
}

export async function getHistory(
  limit = 500,
  options: { query?: string; favoritesOnly?: boolean } = {},
): Promise<HistoryItem[]> {
  const rows = await invoke<
    Array<{
      id: string;
      file_path: string;
      width: number;
      height: number;
      created_at: string;
      tags: string;
      favorite: boolean;
      version: number;
    }>
  >("get_history", {
    limit,
    query: options.query?.trim() || null,
    favoritesOnly: options.favoritesOnly ?? false,
  });

  return rows.map((row) => ({
    id: row.id,
    file_path: row.file_path,
    width: row.width,
    height: row.height,
    created_at: row.created_at,
    tags: JSON.parse(row.tags || "[]") as string[],
    favorite: row.favorite,
    version: row.version,
  }));
}

export async function setCaptureFavorite(id: string, favorite: boolean): Promise<void> {
  return invoke("set_capture_favorite", { id, favorite });
}

export async function setCaptureTags(id: string, tags: string[]): Promise<void> {
  return invoke("set_capture_tags", { id, tags });
}

export async function listTags(): Promise<string[]> {
  return invoke("list_tags");
}

export async function deleteHistoryItem(id: string): Promise<void> {
  return invoke("delete_history_item", { id });
}

export async function readCaptureDataUrl(filePath: string): Promise<string> {
  return invoke("read_capture_data_url", { filePath });
}

export async function discardCapture(
  captureId: string,
  filePath: string,
): Promise<void> {
  return invoke("discard_capture", { captureId, filePath });
}

export async function getSettings(): Promise<AppSettings> {
  return invoke("get_settings");
}

export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke("update_settings", { settings });
}

/** Settings keys of the global shortcuts macOS refused, usually taken by another app. */
export async function getHotkeyFailures(): Promise<Array<keyof HotkeyConfig>> {
  return invoke("get_hotkey_failures");
}

// Edited images go to the backend as raw PNG bytes: a full-screen capture as base64 inside
// JSON took seconds.

export async function copyEditedImage(png: Uint8Array): Promise<void> {
  return invoke("copy_edited_image", png);
}

/** Copies a capture of the history: images as images, GIFs as files. */
export async function copyCaptureFile(filePath: string): Promise<void> {
  return invoke("copy_capture_file", { filePath });
}

/** Saves over the capture being edited, or adds it to the history if it was not there. */
export async function saveEditedImage(
  captureId: string,
  png: Uint8Array,
): Promise<SavedCapture> {
  return invoke("save_edited_image", png, { headers: { "x-capture-id": captureId } });
}

/**
 * Adds the edited image to the history as a capture of its own, and leaves the file it
 * came from as it was. With no capture id, the backend has no file to replace.
 */
export async function saveAsNewCapture(png: Uint8Array): Promise<SavedCapture> {
  return invoke("save_edited_image", png);
}

/** "Save as…" with the system dialog. `false` if the user cancelled. */
export async function exportEditedImage(png: Uint8Array): Promise<boolean> {
  return invoke("export_edited_image", png);
}

export async function pickDirectory(
  current?: string | null,
): Promise<string | null> {
  return invoke("pick_directory", { current: current ?? null });
}

export async function setLaunchAtLogin(enabled: boolean): Promise<void> {
  return invoke("set_launch_at_login", { enabled });
}

export async function launchesAtLogin(): Promise<boolean> {
  return invoke("launches_at_login");
}

/** Its box goes from 0 to 1 over the size of the image, from the top left. */
export interface ExtractedWord {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ExtractedLine {
  /** There is a blank line before it in the text. */
  paragraph_start: boolean;
  words: ExtractedWord[];
}

export interface ExtractedText {
  text: string;
  lines: ExtractedLine[];
}

export async function extractText(png: Uint8Array): Promise<ExtractedText> {
  return invoke("extract_text", png);
}

/** Closes the menu bar panel and returns to the app the user was in. */
export async function dismissMenubarPanel(): Promise<void> {
  await invoke("dismiss_menubar_panel");
}

export async function copyTextToClipboard(text: string): Promise<void> {
  return invoke("copy_text_to_clipboard", { text });
}

export async function pinCaptureData(png: Uint8Array): Promise<void> {
  return invoke("pin_capture_data", png);
}

export async function pinCapture(filePath: string): Promise<void> {
  return invoke("pin_capture", { filePath });
}

/** A floating window was clicked: Esc should reach it from now on. */
export async function takeKeyboard(): Promise<void> {
  return invoke("take_keyboard");
}

/**
 * `width` and `height` are the size it was pinned at. Returns the scale it has now, which is
 * another one when it did not fit. `hold` is the point that stays still, as a share of the size from the top left corner.
 * With `keepOnScreen`, the pin moves if it has to for all of it to be seen.
 */
export async function resizePin(
  width: number,
  height: number,
  scale: number,
  hold: readonly [number, number],
  keepOnScreen: boolean,
): Promise<number> {
  return invoke("resize_pin", { width, height, scale, hold, keepOnScreen });
}

/** Which CSS cursor goes under the pointer, for a window that is not in front. */
export async function setPointerShape(cursor: string): Promise<void> {
  return invoke("set_pointer_shape", { cursor });
}

export async function closePinWindow(label: string): Promise<void> {
  return invoke("close_pin_window", { label });
}
