import { captureFileSrc, readCaptureDataUrl, type SavedCapture } from "./tauri";

export interface LoadedCaptureImage {
  element: HTMLImageElement;
  src: string;
}

export function loadHtmlImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    // WKWebView/Safari marks the canvas as "tainted" without this and exporting it throws
    // "The operation is insecure".
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Error decoding image"));
    img.src = src;
  });
}

/** Loads a capture from its file, through the backend if the webview cannot reach it. */
export async function loadCaptureImage(capture: SavedCapture): Promise<LoadedCaptureImage> {
  if (!capture.file_path) {
    throw new Error("Capture has no image");
  }
  // The file may have been edited since the webview last cached it.
  const src = captureFileSrc(capture.file_path, Date.now());
  try {
    return { element: await loadHtmlImage(src), src };
  } catch {
    const fallback = await readCaptureDataUrl(capture.file_path);
    return { element: await loadHtmlImage(fallback), src: fallback };
  }
}
