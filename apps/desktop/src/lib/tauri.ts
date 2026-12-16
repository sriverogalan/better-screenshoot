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
  data_url: string;
}

export function frontendLog(_scope: string, _message: string): void { }

export async function listDisplays(): Promise<DisplayInfo[]> {
  return invoke("list_displays");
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
  platform_supported: boolean;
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

export async function openSystemScreenshotShortcutsSettings(): Promise<void> {
  return invoke("open_system_screenshot_shortcuts_settings");
}

export async function getSystemCaptureStatus(): Promise<SystemCaptureStatus> {
  return invoke("get_system_capture_status");
}

export async function setSystemCaptureMode(
  mode: SystemCaptureMode,
): Promise<SystemCaptureModeResult> {
  return invoke("set_system_capture_mode", { mode });
}

export async function captureScreen(displayId?: number): Promise<SavedCapture> {
  return invoke("capture_screen", { displayId });
}

export async function captureRegion(
  displayId: number,
  region: Region,
): Promise<SavedCapture> {
  return invoke("capture_region", { displayId, region });
}

export interface OverlayPreview {
  preview_path: string;
  width: number;
  height: number;
  source_width: number;
  source_height: number;
  display_id: number;
  scale_factor: number;
}

export async function getOverlayPreview(displayId?: number): Promise<OverlayPreview> {
  return invoke("get_overlay_preview", { displayId });
}

export async function completeAreaCapture(
  displayId: number,
  region: Region,
): Promise<SavedCapture> {
  return invoke("complete_area_capture", { displayId, region });
}

export async function captureAreaInteractive(): Promise<SavedCapture> {
  return invoke("capture_area_interactive");
}

export async function peekPendingCapture(): Promise<SavedCapture | null> {
  return invoke("peek_pending_capture");
}

export async function takePendingCapture(): Promise<SavedCapture | null> {
  return invoke("take_pending_capture");
}

export async function clearPendingCapture(): Promise<void> {
  return invoke("clear_pending_capture");
}

export async function openPendingCaptureInEditor(): Promise<void> {
  return invoke("open_pending_capture_in_editor");
}

export async function openCaptureInEditor(captureId: string): Promise<void> {
  return invoke("open_capture_in_editor", { captureId });
}

export function captureImageSrc(capture: SavedCapture): string {
  if (capture.file_path) {
    return convertFileSrc(capture.file_path);
  }
  return capture.data_url;
}

export async function captureViaPortal(): Promise<SavedCapture> {
  return invoke("capture_via_portal");
}

export async function getHistory(
  limit = 500,
  options: { query?: string; favoritesOnly?: boolean } = {},
): Promise<CaptureRecord[]> {
  const rows = await invoke<
    Array<{
      id: string;
      file_path: string;
      width: number;
      height: number;
      created_at: string;
      tags: string;
      favorite: boolean;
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

export interface ImageSizeEstimate {
  pngBytes: number;
  jpegBytes: number;
}

export async function estimateImageSizes(
  pngBase64: string,
): Promise<ImageSizeEstimate> {
  return invoke("estimate_image_sizes", { pngBase64 });
}

export async function encodePngToJpeg(
  pngBase64: string,
  quality?: number,
): Promise<string> {
  return invoke("encode_png_to_jpeg", { pngBase64, quality: quality ?? null });
}

export async function copyImageToClipboard(pngBase64: string): Promise<void> {
  return invoke("copy_image_to_clipboard", { pngBase64 });
}

export async function saveImageToDisk(pngBase64: string): Promise<SavedCapture> {
  return invoke("save_image_to_disk", { pngBase64 });
}

export async function saveImageWithDialog(
  pngBase64: string,
): Promise<SavedCapture | null> {
  return invoke("save_image_with_dialog", { pngBase64 });
}

export async function pickDirectory(
  current?: string | null,
): Promise<string | null> {
  return invoke("pick_directory", { current: current ?? null });
}

export interface LicenseValidationResult {
  valid: boolean;
  tier: string;
  expiresAt: string | null;
  messageCode: string;
}

export async function validateLicenseKey(key: string): Promise<LicenseValidationResult> {
  return invoke("validate_license_key", { key });
}

export async function uploadForShare(filePath: string): Promise<{ url: string; expires_at: string }> {
  return invoke("upload_for_share", { filePath });
}

export async function setLaunchAtLogin(enabled: boolean): Promise<void> {
  return invoke("set_launch_at_login", { enabled });
}

export interface ExtractedText {
  text: string;
  blocks: number;
  supported: boolean;
}

export async function extractText(pngBase64: string): Promise<ExtractedText> {
  return invoke("extract_text", { pngBase64 });
}

export async function ocrSupported(): Promise<boolean> {
  return invoke("ocr_supported");
}

export async function desktopCleanupSupported(): Promise<boolean> {
  return invoke("desktop_cleanup_supported");
}

export async function copyTextToClipboard(text: string): Promise<void> {
  return invoke("copy_text_to_clipboard", { text });
}

export async function pinCaptureData(pngBase64: string): Promise<void> {
  return invoke("pin_capture_data", { pngBase64 });
}

export interface CaptureWindowEntry {
  id: number;
  title: string;
  app_name: string;
  width: number;
  height: number;
  on_current_space: boolean;
}

export async function listCaptureWindows(): Promise<CaptureWindowEntry[]> {
  return invoke("list_capture_windows");
}

export async function captureWindow(windowId: number): Promise<SavedCapture> {
  return invoke("capture_window", { windowId });
}

export async function startRegionTool(tool: "scroll" | "gif"): Promise<void> {
  return invoke("start_region_tool", { tool });
}

export async function pendingRegionTool(): Promise<string> {
  return invoke("pending_region_tool");
}

export async function requestOverlayPreview(): Promise<void> {
  return invoke("request_overlay_preview");
}

export async function closeRegionSelector(): Promise<void> {
  return invoke("close_region_selector");
}

export async function clearPendingRegionTool(): Promise<void> {
  return invoke("clear_pending_region_tool");
}

export async function completeRegionTool(
  displayId: number,
  region: Region,
): Promise<void> {
  return invoke("complete_region_tool", { displayId, region });
}

export interface RecordedGif {
  file_path: string;
  width: number;
  height: number;
  frames: number;
  created_at: string;
}

export async function captureGifRegion(
  displayId: number,
  region: Region,
  durationMs?: number,
): Promise<RecordedGif> {
  return invoke("capture_gif_region", {
    displayId,
    region,
    durationMs: durationMs ?? null,
  });
}

export async function pinCapture(filePath: string): Promise<void> {
  return invoke("pin_capture", { filePath });
}

export async function closePinWindow(label: string): Promise<void> {
  return invoke("close_pin_window", { label });
}
