import { ref, type Ref } from "vue";
import { useI18n } from "vue-i18n";
import { loadCaptureImage } from "../lib/load-capture-image";
import type { SavedCapture } from "../lib/tauri";

const IMAGE_LOAD_TIMEOUT_MS = 8000;

export interface UseEditorLifecycleReturn {
  konvaImage: Ref<HTMLImageElement | null>;
  imagePreviewSrc: Ref<string | null>;
  imageNatural: Ref<{ width: number; height: number }>;
  imageLoadError: Ref<string | null>;
  loadCapture: (capture: SavedCapture | null) => Promise<void>;
  cleanup: () => void;
}

/** Loads the image of the capture being edited. A newer capture wins over a slow one. */
export function useEditorLifecycle(): UseEditorLifecycleReturn {
  const { t } = useI18n();

  const konvaImage = ref<HTMLImageElement | null>(null);
  const imagePreviewSrc = ref<string | null>(null);
  const imageNatural = ref({ width: 0, height: 0 });
  const imageLoadError = ref<string | null>(null);

  // Plain number — NOT a ref. Internal cancellation token, not reactive state.
  let loadGeneration = 0;
  let loadTimeoutId: number | undefined;

  function clearLoadTimeout(): void {
    if (loadTimeoutId !== undefined) {
      clearTimeout(loadTimeoutId);
      loadTimeoutId = undefined;
    }
  }

  async function loadCapture(capture: SavedCapture | null): Promise<void> {
    const generation = ++loadGeneration;
    clearLoadTimeout();
    konvaImage.value = null;
    imagePreviewSrc.value = null;
    imageNatural.value = { width: 0, height: 0 };
    imageLoadError.value = null;
    if (!capture) return;

    loadTimeoutId = window.setTimeout(() => {
      if (generation === loadGeneration && !imagePreviewSrc.value) {
        imageLoadError.value = t("errors.imageLoadFailed");
      }
    }, IMAGE_LOAD_TIMEOUT_MS);

    try {
      const { element, src } = await loadCaptureImage(capture);
      if (generation !== loadGeneration) return;
      konvaImage.value = element;
      imagePreviewSrc.value = src;
      imageNatural.value = { width: element.naturalWidth, height: element.naturalHeight };
      imageLoadError.value = null;
    } catch {
      if (generation !== loadGeneration) return;
      imageLoadError.value = t("errors.imageLoadFailed");
    }
    clearLoadTimeout();
  }

  return {
    konvaImage,
    imagePreviewSrc,
    imageNatural,
    imageLoadError,
    loadCapture,
    cleanup: clearLoadTimeout,
  };
}
