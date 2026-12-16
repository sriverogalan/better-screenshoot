import { computed, ref, type ComputedRef, type Ref } from "vue";
import type { DisplayLayout, ImageRect } from "../lib/editor/types";
import { HEADER_HEIGHT } from "../lib/editor/types";
import type { KonvaStage } from "../lib/editor/konva";
import { computeDisplayLayout, getImagePointer } from "../lib/editor/utils";

export function useEditorLayout(
  canvasHost: Ref<HTMLElement | null>,
  imageNatural: Ref<{ width: number; height: number }>,
  fallbackWidth: Ref<number | undefined> | ComputedRef<number | undefined>,
  fallbackHeight: Ref<number | undefined> | ComputedRef<number | undefined>,
  crop: Ref<ImageRect | null>,
) {
  const hostSize = ref({ width: 0, height: 0 });

  const sourceRect = computed<ImageRect>(() => {
    const fullWidth = imageNatural.value.width || fallbackWidth.value || 1;
    const fullHeight = imageNatural.value.height || fallbackHeight.value || 1;
    const current = crop.value;
    if (!current || current.width <= 0 || current.height <= 0) {
      return { x: 0, y: 0, width: fullWidth, height: fullHeight };
    }
    return current;
  });

  const displayLayout = computed<DisplayLayout>(() => {
    const rect = sourceRect.value;
    return computeDisplayLayout(
      rect.width,
      rect.height,
      hostSize.value.width,
      hostSize.value.height,
      rect.x,
      rect.y,
    );
  });

  function measureHost() {
    const el = canvasHost.value;
    if (!el) return;

    const width = el.clientWidth;
    const height = el.clientHeight;
    if (width > 0 && height > 0) {
      hostSize.value = { width, height };
      return;
    }

    hostSize.value = {
      width: Math.max(window.innerWidth, 1),
      height: Math.max(window.innerHeight - HEADER_HEIGHT, 1),
    };
  }

  function pointerFromStage(stage: KonvaStage) {
    const pos = stage.getPointerPosition();
    if (!pos) return null;
    return getImagePointer(pos.x, pos.y, displayLayout.value);
  }

  return {
    hostSize,
    sourceRect,
    displayLayout,
    measureHost,
    pointerFromStage,
  };
}
